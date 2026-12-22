//! Compatibility and performance benchmark.
//!
//! For every BarTender sample with a reference render made by BarTender itself, renders the
//! document natively and scores ink overlap (F1 with a small positional tolerance).
//! Writes red/blue difference images to `bench/out/`.
//!
//! Usage: `cargo run --release --bin bench [-- --images]`
use image::{Rgba, RgbaImage};
use label_studio::{
    formats,
    model::Calibration,
    print::{self, Language, MediaSettings},
    render,
};
use std::{path::PathBuf, time::Instant};

fn ink(img: &RgbaImage, x: u32, y: u32) -> bool {
    let p = img.get_pixel(x, y);
    (p[0] as u32 + p[1] as u32 + p[2] as u32) < 384
}

/// Fraction of `a`'s ink that has ink in `b` within `tol` pixels.
fn covered(a: &RgbaImage, b: &RgbaImage, tol: i32, margin: u32) -> (u32, u32) {
    let (w, h) = (a.width().min(b.width()), a.height().min(b.height()));
    let (mut hit, mut total) = (0, 0);
    for y in margin..h.saturating_sub(margin) {
        for x in margin..w.saturating_sub(margin) {
            if !ink(a, x, y) {
                continue;
            }
            total += 1;
            let found = (-tol..=tol).any(|dy| {
                (-tol..=tol).any(|dx| {
                    let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                    nx >= 0
                        && ny >= 0
                        && (nx as u32) < w
                        && (ny as u32) < h
                        && ink(b, nx as u32, ny as u32)
                })
            });
            hit += found as u32;
        }
    }
    (hit, total)
}

fn main() {
    let images = std::env::args().any(|a| a == "--images");
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let out_dir = root.join("bench/out");
    let _ = std::fs::create_dir_all(&out_dir);
    let font = render::load_font().expect("font");
    let fixtures = label_studio::fixtures::dir().unwrap_or_else(|| root.join("tests/fixtures"));
    let mut samples: Vec<PathBuf> = std::fs::read_dir(fixtures.join("btw"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "btw"))
        .collect();
    samples.sort();
    println!(
        "{:<34} {:>7} {:>7} {:>7} {:>9} {:>9}",
        "BarTender sample", "recall", "precis", "F1", "open ms", "render ms"
    );
    let (mut sum_f1, mut n) = (0., 0);
    let (mut open_total, mut render_total) = (0u128, 0u128);
    for path in samples {
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let reference = fixtures
            .join("btw-reference")
            .join(&name)
            .join("native.png");
        let t0 = Instant::now();
        let project = match formats::open(&path, &font) {
            Ok((p, _)) => p,
            Err(e) => {
                println!("{name:<34} OPEN FAILED: {e}");
                continue;
            }
        };
        let open_ms = t0.elapsed().as_micros();
        let t1 = Instant::now();
        let ours = match render::render_row(&project, Calibration::default(), 300., &font, false, 0)
        {
            Ok(img) => img,
            Err(e) => {
                println!("{name:<34} RENDER FAILED: {e}");
                continue;
            }
        };
        let render_ms = t1.elapsed().as_micros();
        open_total += open_ms;
        render_total += render_ms;
        let Ok(native) = image::open(&reference).map(|i| i.to_rgba8()) else {
            println!(
                "{name:<34} {:>7} {:>7} {:>7} {:>9.1} {:>9.1}",
                "-",
                "-",
                "-",
                open_ms as f64 / 1000.,
                render_ms as f64 / 1000.
            );
            continue;
        };
        // The reference draws the die-cut outline; ignore a thin border.
        let margin = 8;
        let (hit_r, total_r) = covered(&native, &ours, 2, margin);
        let (hit_p, total_p) = covered(&ours, &native, 2, margin);
        let recall = hit_r as f64 / total_r.max(1) as f64;
        let precision = hit_p as f64 / total_p.max(1) as f64;
        let f1 = if recall + precision > 0. {
            2. * recall * precision / (recall + precision)
        } else {
            0.
        };
        sum_f1 += f1;
        n += 1;
        println!(
            "{name:<34} {:>6.1}% {:>6.1}% {:>6.1}% {:>9.1} {:>9.1}",
            recall * 100.,
            precision * 100.,
            f1 * 100.,
            open_ms as f64 / 1000.,
            render_ms as f64 / 1000.
        );
        if images {
            let (w, h) = (
                native.width().max(ours.width()),
                native.height().max(ours.height()),
            );
            let mut diff = RgbaImage::from_pixel(w, h, Rgba([255, 255, 255, 255]));
            for y in 0..h {
                for x in 0..w {
                    let a = x < native.width() && y < native.height() && ink(&native, x, y);
                    let b = x < ours.width() && y < ours.height() && ink(&ours, x, y);
                    let color = match (a, b) {
                        (true, true) => [0, 0, 0, 255],
                        (true, false) => [230, 40, 40, 255],
                        (false, true) => [40, 90, 230, 255],
                        _ => continue,
                    };
                    diff.put_pixel(x, y, Rgba(color));
                }
            }
            let _ = diff.save(out_dir.join(format!("{name}-diff.png")));
            let _ = ours.save(out_dir.join(format!("{name}-ours.png")));
        }
    }
    // Throughput: a 500-record Weida batch rendered at print resolution and encoded as TSPL.
    let wdfx = fixtures.join("wdfx/x2-50x15-batch.wdfx");
    if let Ok((project, _)) = formats::open(&wdfx, &font) {
        let pages = project.data.as_ref().map_or(1, |d| d.count());
        let t = Instant::now();
        let list: Vec<usize> = (0..pages).collect();
        let images = render::render_pages(
            &project,
            Calibration::default(),
            203.,
            &font,
            false,
            &list,
            &|_| {},
        )
        .unwrap();
        let render_ms = t.elapsed().as_secs_f64() * 1000.;
        let media = MediaSettings {
            width_mm: project.width,
            height_mm: project.height,
            gap_mm: project.gap_mm,
            darkness: project.print_darkness,
            speed: 0,
            dpi: 203,
            flip: false,
            output: Default::default(),
            before: 0,
            more: false,
        };
        let t = Instant::now();
        let bytes = print::encode(Language::Tspl, &images, 1, &media).unwrap();
        let encode_ms = t.elapsed().as_secs_f64() * 1000.;
        println!(
            "\nBatch: {pages} labels rendered at 203 dpi in {render_ms:.0} ms ({:.1} ms/label), TSPL encoded in {encode_ms:.0} ms, {:.1} KB job",
            render_ms / pages as f64,
            bytes.len() as f64 / 1024.
        );
    }
    println!(
        "\nMean F1 {:.1}% over {n} documents · mean open {:.1} ms · mean render (300 dpi) {:.1} ms",
        sum_f1 / n.max(1) as f64 * 100.,
        open_total as f64 / n.max(1) as f64 / 1000.,
        render_total as f64 / n.max(1) as f64 / 1000.
    );
}
