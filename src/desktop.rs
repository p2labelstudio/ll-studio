//! The desktop program: command line and editor window (`main.rs` and editions call `run`).

use crate::{
    formats,
    model::Calibration,
    print::{self, Language, MediaSettings, Profile},
    render,
};
use std::path::{Path, PathBuf};

const USAGE: &str = "LL Studio

USAGE
  label-studio [FILE]                       open the editor (optionally with a file)
  label-studio inspect FILE                 summarise a .lsp/.wdfx/.btw document
  label-studio render FILE OUT.png [--page N] [--dpi D]
  label-studio convert FILE OUT.(lsp|wdfx|btw)
  label-studio printers                     list printers, drivers and languages
  label-studio prn FILE OUT.prn --lang tspl|zpl|escpos [--dpi D] [--copies N] [--pages A-B]
  label-studio print FILE --printer NAME [--copies N] [--pages A-B|all]
  label-studio driver-file FILE OUT.prn --printer NAME   capture the Windows driver's output
";

fn arg_value(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn page_range(args: &[String], total: usize) -> Result<Vec<usize>, String> {
    match arg_value(args, "--pages").as_deref() {
        None => Ok(vec![0]),
        Some("all") => Ok((0..total).collect()),
        Some(range) => {
            let (a, b) = range.split_once('-').unwrap_or((range, range));
            let a: usize = a.trim().parse().map_err(|_| "Bad --pages")?;
            let b: usize = b.trim().parse().map_err(|_| "Bad --pages")?;
            if a == 0 || b < a || b > total {
                return Err(format!("--pages must be within 1-{total}"));
            }
            Ok((a - 1..b).collect())
        }
    }
}

fn cli(args: &[String], ext: &dyn crate::app::ext::Extension) -> Result<(), String> {
    // An edition may require something first (a signed-in account, a licence).
    if !matches!(args[1].as_str(), "--help" | "-h" | "help") {
        ext.cli_allowed()?;
    }
    crate::numfmt::use_system_short_date();
    let font = render::load_font()?;
    let open = |p: &str| formats::open(Path::new(p), &font).map(|(project, _)| project);
    let need = |i: usize| args.get(i).cloned().ok_or_else(|| USAGE.to_string());
    match args[1].as_str() {
        "inspect" => {
            let project = open(&need(2)?)?;
            println!(
                "{}: {:.2} × {:.2} mm, {} objects, {} records",
                project.name,
                project.width,
                project.height,
                project.elements.len(),
                project.data.as_ref().map_or(0, |d| d.count())
            );
            for e in &project.elements {
                println!(
                    "  {:<9} {:<22} at {:>6.2},{:>6.2}  {:>6.2} × {:<6.2} {}",
                    e.kind.label(),
                    render::display_name(e),
                    e.x,
                    e.y,
                    e.width,
                    e.height,
                    e.content
                        .replace('\n', "⏎")
                        .chars()
                        .take(40)
                        .collect::<String>()
                );
            }
        }
        "render" => {
            let project = open(&need(2)?)?;
            let page = arg_value(args, "--page")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(1)
                .max(1)
                - 1;
            let dpi = arg_value(args, "--dpi")
                .and_then(|v| v.parse().ok())
                .unwrap_or(300.);
            render::render_row(&project, Calibration::default(), dpi, &font, false, page)?
                .save(need(3)?)
                .map_err(|e| e.to_string())?;
        }
        "convert" => {
            let input = PathBuf::from(need(2)?);
            let project = open(&need(2)?)?;
            let native =
                (formats::Format::of(&input) == formats::Format::Btw).then_some(input.as_path());
            println!(
                "{}",
                formats::save(Path::new(&need(3)?), &project, native, &font)?
            );
        }
        "printers" => {
            for p in print::printers() {
                println!(
                    "{}{}\n    driver: {}  port: {}  language: {}  status: {}",
                    p.name,
                    if p.is_default { " (default)" } else { "" },
                    p.driver,
                    p.port,
                    Language::detect(&p.driver, &p.name).short(),
                    print::spool::status_text(p.status).unwrap_or("ready")
                );
            }
        }
        "prn" => {
            let project = open(&need(2)?)?;
            let language = match arg_value(args, "--lang").as_deref() {
                Some("zpl") => Language::Zpl,
                Some("escpos") => Language::EscPos,
                _ => Language::Tspl,
            };
            let dpi = arg_value(args, "--dpi")
                .and_then(|v| v.parse().ok())
                .unwrap_or(203u32);
            let copies = arg_value(args, "--copies")
                .and_then(|v| v.parse().ok())
                .unwrap_or(1);
            let total = project
                .data
                .as_ref()
                .map_or(1, |d| d.count().div_ceil(project.grid.count()).max(1));
            let (project, pages) = crate::print_plan::expand(&project, &page_range(args, total)?)?;
            let images = pages
                .iter()
                .map(|p| {
                    render::render_row(
                        &project,
                        Calibration::default(),
                        dpi as f32,
                        &font,
                        false,
                        *p,
                    )
                })
                .collect::<Result<Vec<_>, _>>()?;
            let media = MediaSettings {
                width_mm: project.width,
                height_mm: project.height,
                gap_mm: project.gap_mm,
                darkness: project.print_darkness,
                speed: project.print_speed,
                dpi,
                flip: false,
                output: Default::default(),
                before: 0,
                more: false,
            };
            let bytes =
                print::encode(language, &images, copies, &media).ok_or("Unsupported language")?;
            std::fs::write(need(3)?, &bytes).map_err(|e| e.to_string())?;
            println!(
                "{} pages, {} bytes of {}",
                images.len(),
                bytes.len(),
                language.short()
            );
        }
        "print" => {
            let project = open(&need(2)?)?;
            let name = arg_value(args, "--printer").ok_or("--printer NAME is required")?;
            let info = print::printers()
                .into_iter()
                .find(|p| p.name.eq_ignore_ascii_case(&name))
                .ok_or_else(|| format!("No printer named {name}"))?;
            let profile = Profile::default();
            let copies = arg_value(args, "--copies")
                .and_then(|v| v.parse().ok())
                .unwrap_or(1);
            let total = project
                .data
                .as_ref()
                .map_or(1, |d| d.count().div_ceil(project.grid.count()).max(1));
            let (project, pages) = crate::print_plan::expand(&project, &page_range(args, total)?)?;
            let dpi = print::render_dpi(&profile, &info, project.width, project.height, 600.);
            let cal = Calibration {
                x: project.offset_x,
                y: project.offset_y,
                scale: 100.,
            };
            let images = pages
                .iter()
                .map(|p| render::render_row(&project, cal, dpi as f32, &font, false, *p))
                .collect::<Result<Vec<_>, _>>()?;
            let media = MediaSettings {
                width_mm: project.width,
                height_mm: project.height,
                gap_mm: project.gap_mm,
                darkness: project.print_darkness,
                speed: project.print_speed,
                dpi,
                flip: false,
                output: Default::default(),
                before: 0,
                more: false,
            };
            let submitted = print::submit(&info, &profile, images, copies, &media)?;
            let state = print::spool::wait_for_job(
                &info.name,
                submitted.job,
                std::time::Duration::from_secs(60),
            );
            println!(
                "Job {} via {}: {:?}",
                submitted.job,
                submitted.language.short(),
                state
            );
            if let print::JobState::Failed(why) = state {
                return Err(why.into());
            }
        }
        "driver-file" => {
            // What the printer's own Windows driver would send, written to a file.
            let project = open(&need(2)?)?;
            let name = arg_value(args, "--printer").ok_or("--printer NAME is required")?;
            if name.starts_with("\\\\") {
                // Windows ignores the output file for shared printers and prints for real.
                return Err("driver-file only works with printers installed on this computer, not shared network printers".into());
            }
            let dpi = print::gdi::inspect(&name, project.width, project.height)
                .map(|d| d.dpi_x as f32)
                .unwrap_or(203.);
            let page = render::render_row(&project, Calibration::default(), dpi, &font, false, 0)?;
            let out = PathBuf::from(need(3)?);
            let out = std::path::absolute(&out).map_err(|e| e.to_string())?;
            print::gdi::print(&name, project.width, project.height, &[page], 1, Some(&out))?;
            println!("Driver output written to {}", out.display());
        }
        "--help" | "-h" | "help" => print!("{USAGE}"),
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

/// The desktop app: the command line when given a command, else the editor window.
/// `ext` adds what an edition brings (see `app::ext`); the community edition passes none.
pub fn run(ext: Box<dyn crate::app::ext::Extension>) -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    let commands = [
        "inspect",
        "render",
        "convert",
        "printers",
        "prn",
        "print",
        "driver-file",
        "--help",
        "-h",
        "help",
    ];
    if args.len() > 1 && commands.contains(&args[1].as_str()) {
        #[cfg(windows)]
        attach_console();
        if let Err(e) = cli(&args, &*ext) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    crate::numfmt::use_system_short_date();
    // Started again by an update: let the old copy finish closing, then drop what it replaced.
    if args.iter().any(|a| a == "--after-update") {
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
    let open = args.get(1).map(PathBuf::from).filter(|p| p.exists());
    let background = args.iter().any(|a| a == "--background");
    let folder = crate::sync::desktop_folder();
    let running = match crate::instance::start(&folder, ext.edition(), open.as_deref(), background) {
        crate::instance::Start::First(running) => running,
        crate::instance::Start::HandedOver => return Ok(()),
        crate::instance::Start::Blocked(why) => {
            rfd::MessageDialog::new().set_title("LL Studio").set_level(rfd::MessageLevel::Info).set_description(why).show();
            return Ok(());
        }
    };
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/app-icon.png")).ok();
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("LL Studio")
        .with_inner_size([1280., 800.])
        .with_min_inner_size([960., 600.])
        .with_maximized(true)
        .with_drag_and_drop(true);
    if let Some(icon) = icon {
        viewport = viewport.with_icon(icon);
    }
    let made = open_window(viewport, move |cc| {
        let mut app = crate::app::App::new(cc, open, ext);
        app.listen(&cc.egui_ctx, running);
        crate::update::clean_up();
        #[cfg(windows)]
        crate::update::tell_windows();
        Box::new(app)
    });
    if let Err(e) = &made {
        // Nobody sees what a windowed program prints.
        let why = format!("LL Studio could not open its window: {e}. Updating the graphics driver usually helps.");
        rfd::MessageDialog::new().set_title("LL Studio").set_level(rfd::MessageLevel::Error).set_description(why).show();
    }
    made
}

/// Opens the window and runs the app until it is closed. It is drawn with OpenGL. A PC without a
/// graphics driver (a virtual machine, a fresh Windows, some remote desktops) has none that is
/// good enough; Windows can then still draw with DirectX, on the processor if need be.
fn open_window(
    viewport: eframe::egui::ViewportBuilder, make: impl FnOnce(&eframe::CreationContext<'_>) -> Box<dyn eframe::App>,
) -> eframe::Result {
    let make = std::cell::RefCell::new(Some(make));
    let run = |renderer: eframe::Renderer| {
        #[allow(unused_mut)] // changed on Windows only
        let mut options = eframe::NativeOptions {
            viewport: viewport.clone(),
            // See app/pace.rs: waiting for a screen that is off would stop the app.
            vsync: false,
            renderer,
            ..Default::default()
        };
        #[cfg(windows)]
        {
            options.wgpu_options.present_mode = wgpu::PresentMode::AutoNoVsync;
        }
        eframe::run_native(
            "Label Studio",
            options,
            Box::new(|cc| {
                let make = make.borrow_mut().take().ok_or("The window was made twice")?;
                Ok(make(cc))
            }),
        )
    };
    let opened = run(eframe::Renderer::Glow);
    #[cfg(windows)]
    if let Err(e) = &opened {
        // Not when the app was already running: it must not start over.
        if make.borrow().is_some() {
            eprintln!("OpenGL: {e}. Drawing with DirectX.");
            return run(eframe::Renderer::Wgpu);
        }
    }
    opened
}

/// Release builds use the GUI subsystem; reattach to the parent console for CLI output.
#[cfg(windows)]
fn attach_console() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(process: u32) -> i32;
    }
    unsafe {
        AttachConsole(u32::MAX);
    }
}
