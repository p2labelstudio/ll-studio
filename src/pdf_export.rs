use crate::{
    model::{Calibration, Project},
    render,
};
use std::{io::Write, path::Path};

#[cfg(test)]
mod tests {
    #[test]
    fn exports_two_physical_pages() {
        let project = crate::model::Project::default();
        let font = crate::render::load_font().unwrap();
        let path = std::env::temp_dir().join("label-studio-export-test.pdf");
        super::export(&path, &project, Default::default(), &font, 1, 2).unwrap();
        let bytes = std::fs::read(path).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("/Count 2"));
        assert!(text.contains("startxref"));
    }
}

/// Raster PDF using physical page dimensions and JPEG images; no external PDF runtime.
pub fn export(
    path: &Path,
    project: &Project,
    calibration: Calibration,
    font: &crate::fonts::LabelFont,
    start: usize,
    end: usize,
) -> Result<(), String> {
    if start == 0 || end < start || end - start >= 100 {
        return Err("Export 1–100 pages at a time".into());
    }
    let pages = end - start + 1;
    // Every page carries the moment the export began, like a print.
    let _clock = crate::clock::stop_at(crate::clock::now());
    let mut pdf = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = vec![0usize; 3 + pages * 3];
    fn object(
        pdf: &mut Vec<u8>,
        offsets: &mut [usize],
        id: usize,
        data: &[u8],
    ) -> Result<(), String> {
        offsets[id] = pdf.len();
        writeln!(pdf, "{id} 0 obj").map_err(|e| e.to_string())?;
        pdf.extend_from_slice(data);
        pdf.extend_from_slice(b"\nendobj\n");
        Ok(())
    }
    object(
        &mut pdf,
        &mut offsets,
        1,
        b"<< /Type /Catalog /Pages 2 0 R >>",
    )?;
    let kids = (0..pages)
        .map(|i| format!("{} 0 R", 3 + i * 3))
        .collect::<Vec<_>>()
        .join(" ");
    object(
        &mut pdf,
        &mut offsets,
        2,
        format!("<< /Type /Pages /Kids [{kids}] /Count {pages} >>").as_bytes(),
    )?;
    let (w, h) = (project.width * 72. / 25.4, project.height * 72. / 25.4);
    for (index, row) in (start - 1..end).enumerate() {
        let image = render::render_row(project, calibration, 300., font, false, row)?;
        let rgb = image::DynamicImage::ImageRgba8(image).to_rgb8();
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 100)
            .encode(
                rgb.as_raw(),
                rgb.width(),
                rgb.height(),
                image::ExtendedColorType::Rgb8,
            )
            .map_err(|e| e.to_string())?;
        let id = 3 + index * 3;
        object(&mut pdf,&mut offsets,id,format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w:.5} {h:.5}] /Resources << /XObject << /Im {} 0 R >> >> /Contents {} 0 R >>",id+2,id+1).as_bytes())?;
        let commands = format!("q {w:.5} 0 0 {h:.5} 0 0 cm /Im Do Q\n");
        object(
            &mut pdf,
            &mut offsets,
            id + 1,
            format!(
                "<< /Length {} >>\nstream\n{commands}endstream",
                commands.len()
            )
            .as_bytes(),
        )?;
        let mut stream=format!("<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",rgb.width(),rgb.height(),jpeg.len()).into_bytes();
        stream.extend(jpeg);
        stream.extend_from_slice(b"\nendstream");
        object(&mut pdf, &mut offsets, id + 2, &stream)?;
        if pdf.len() > 128 * 1024 * 1024 {
            return Err("PDF exceeds 128 MB; export a smaller range".into());
        }
    }
    let xref = pdf.len();
    write!(pdf, "xref\n0 {}\n0000000000 65535 f \n", offsets.len()).map_err(|e| e.to_string())?;
    for offset in offsets.iter().skip(1) {
        writeln!(pdf, "{offset:010} 00000 n ").map_err(|e| e.to_string())?;
    }
    write!(
        pdf,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        offsets.len()
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(path, pdf).map_err(|e| e.to_string())
}
