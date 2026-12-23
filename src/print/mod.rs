//! Print engine. Labels are rendered once at the printer's resolution, then sent either
//! as a native printer-language job through the spooler (hardware darkness, speed and gap)
//! or through the Windows driver for any other printer.
#[cfg(feature = "desktop")]
pub mod ble;
pub mod brands;
pub mod direct;
pub mod gdi;
pub mod ipp;
pub mod lang;
pub mod spool;
pub mod status;

use image::RgbaImage;
pub use lang::{Finish, Language, MediaSettings, MediaType, Output, Sensing};
use serde::{Deserialize, Serialize};
pub use spool::{JobState, PrinterInfo};

/// Per-printer settings remembered between sessions.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Profile {
    #[serde(default)]
    pub language: Language,
    /// Print-head resolution; 0 asks the driver.
    #[serde(default)]
    pub dpi: u32,
    #[serde(default)]
    pub flip: bool,
    #[serde(default)]
    pub calibration: crate::model::Calibration,
    /// Cutter, peeler, label sensing and media type of this printer.
    #[serde(default)]
    pub output: lang::Output,
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            language: Language::Auto,
            dpi: 0,
            flip: false,
            calibration: Default::default(),
            output: Default::default(),
        }
    }
}

pub fn effective_language(profile: &Profile, printer: &PrinterInfo) -> Language {
    let direct = direct::is_direct(&printer.port);
    match profile.language {
        // A printer without a Windows driver cannot use it: label printers most often
        // speak TSPL.
        Language::Auto | Language::Gdi if direct => {
            match Language::detect(&printer.driver, &printer.name) {
                Language::Gdi => Language::Tspl,
                other => other,
            }
        }
        Language::Auto => Language::detect(&printer.driver, &printer.name),
        other => other,
    }
}

/// Resolution to render at. Raw languages need exact head dots; the driver path is capped
/// to keep the raster under 24 megapixels.
pub fn render_dpi(
    profile: &Profile,
    printer: &PrinterInfo,
    width: f32,
    height: f32,
    cap: f32,
) -> u32 {
    let language = effective_language(profile, printer);
    let native = if profile.dpi > 0 {
        profile.dpi
    } else if printer.port.starts_with("ipp://") {
        300
    } else if direct::is_direct(&printer.port) {
        203
    } else {
        gdi::inspect(&printer.name, width, height)
            .map(|d| d.dpi_x.max(72) as u32)
            .unwrap_or(203)
    };
    if language != Language::Gdi {
        return native.clamp(100, 600);
    }
    let native = (native as f32).clamp(72., 600.).min(cap);
    [
        native,
        native.min(300.),
        native.min(203.),
        native.min(150.),
        72.,
    ]
    .into_iter()
    .find(|dpi| width * height * (*dpi / 25.4).powi(2) <= 24_000_000.)
    .unwrap_or(72.) as u32
}

pub struct Submitted {
    pub job: u32,
    pub language: Language,
}

/// Whether the printer (or its driver) repeats a page by itself. For the other languages
/// `encode` writes every copy out.
pub fn repeats(language: Language, output: &Output, copies: u32) -> bool {
    match language {
        // A Zebra counts its cuts within one page's copies only: for a cut after every three
        // labels, two copies of each go out one by one.
        Language::Zpl => output.finish != Finish::Cut || copies.max(1) % u32::from(output.cut_every.max(1)) == 0,
        _ => matches!(language, Language::Tspl | Language::Gdi | Language::Auto),
    }
}

/// Bytes a native-language printer would receive (for `.prn` export and tests).
pub fn encode(
    language: Language,
    pages: &[RgbaImage],
    copies: u32,
    media: &MediaSettings,
) -> Option<Vec<u8>> {
    match language {
        Language::Tspl => Some(lang::tspl(pages, copies, media)),
        Language::Zpl => Some(lang::zpl(pages, copies, media)),
        Language::EscPos => Some(lang::escpos(pages, copies, media)),
        Language::Dothan => Some(lang::dothan(
            pages,
            copies,
            lang::DothanOptions {
                // The number Weida shows is one above what the printer takes.
                density: Some(media.darkness.saturating_sub(1).min(14)),
                ..Default::default()
            },
        )),
        Language::Niimbot => {
            Some(brands::niimbot(pages, copies, media.darkness.div_ceil(3)).concat())
        }
        Language::PhomemoMini => Some(brands::phomemo_mini(pages, copies, media.more)),
        Language::PhomemoLabel => Some(brands::phomemo_label(pages, copies, media.darkness)),
        Language::Cat => Some(brands::cat(pages, copies, media.darkness)),
        Language::Gdi | Language::Auto => None,
    }
}

/// Submits rendered pages as one spooler job.
pub fn submit(
    printer: &PrinterInfo,
    profile: &Profile,
    mut pages: Vec<RgbaImage>,
    copies: u32,
    media: &MediaSettings,
) -> Result<Submitted, String> {
    let language = effective_language(profile, printer);
    if direct::is_direct(&printer.port) {
        return submit_direct(printer, language, pages, copies, media);
    }
    let mut media = media.clone();
    if language == Language::Tspl {
        // Follow the vendor driver: SIZE is the printable width (label minus the liner
        // margin it reports) and the raster is cropped to match. Firmware rejects a SIZE
        // wider than the head and keeps its previous width, printing only part of the row.
        if let Ok(device) = gdi::inspect(&printer.name, media.width_mm, media.height_mm) {
            fit_printable(
                &mut pages,
                &mut media,
                device.margin_x_mm,
                device.printable_width_mm,
            );
        }
    }
    let media = &media;
    let job = match encode(language, &pages, copies, media) {
        Some(bytes) => spool::write_raw(&printer.name, "LL Studio", &bytes)?,
        None => {
            // Ordinary drivers have no darkness control; approximate it in the raster.
            for page in &mut pages {
                crate::density::adjust(page, media.darkness);
            }
            gdi::print(
                &printer.name,
                media.width_mm,
                media.height_mm,
                &pages,
                copies,
                None,
            )?
        }
    };
    Ok(Submitted { job, language })
}

/// Sends to a printer without a Windows queue (network, serial, USB, Bluetooth LE, IPP).
fn submit_direct(
    printer: &PrinterInfo,
    language: Language,
    mut pages: Vec<RgbaImage>,
    copies: u32,
    media: &MediaSettings,
) -> Result<Submitted, String> {
    let address = printer.port.as_str();
    if let Some(uri) = address.strip_prefix("ipp://") {
        let target = ipp::Target::parse(&format!("ipp://{uri}"))?;
        for page in &mut pages {
            crate::density::adjust(page, media.darkness);
        }
        ipp::print(&target, &pages, media.dpi, copies)?;
        return Ok(Submitted { job: 0, language });
    }
    let bytes = if language == Language::Dothan {
        // Dothantech printers report their head; wider labels are cropped like WePrint.
        #[cfg(feature = "desktop")]
        let head = address.strip_prefix("ble://").and_then(ble::head_info);
        #[cfg(not(feature = "desktop"))]
        let head: Option<(u32, u32, u8)> = None;
        lang::dothan(
            &pages,
            copies,
            lang::DothanOptions {
                head_dots: head.map(|h| h.0),
                density: Some(
                    media
                        .darkness
                        .saturating_sub(1)
                        .min(head.map_or(15, |h| h.2).saturating_sub(1)),
                ),
                ..Default::default()
            },
        )
    } else {
        encode(language, &pages, copies, media)
            .ok_or("Choose this printer's language in Printer setup")?
    };
    // Bluetooth label makers have small buffers: pace their writes.
    let paced = !matches!(language, Language::Tspl | Language::Zpl | Language::EscPos);
    direct::send(address, &bytes, paced)?;
    Ok(Submitted { job: 0, language })
}

/// Crops pages to the driver's printable band, `margin` mm in from the left edge.
fn fit_printable(pages: &mut [RgbaImage], media: &mut MediaSettings, margin: f32, printable: f32) {
    if margin < 0.1 || printable < 1. || printable >= media.width_mm {
        return;
    }
    let dots = |mm: f32| (mm * media.dpi as f32 / 25.4).round() as u32;
    for page in pages.iter_mut() {
        let x = dots(margin).min(page.width().saturating_sub(1));
        let w = dots(printable).min(page.width() - x).max(1);
        *page = image::imageops::crop_imm(page, x, 0, w, page.height()).to_image();
    }
    media.width_mm = printable;
}

/// Windows printers, then the direct printers the user added.
pub fn printers() -> Vec<PrinterInfo> {
    let mut list = spool::printers().unwrap_or_default();
    list.extend(direct::saved().into_iter().map(|p| PrinterInfo {
        driver: format!("Direct · {}", direct::kind(&p.address)),
        name: p.name,
        port: p.address,
        status: 0,
        jobs: 0,
        is_default: false,
    }));
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tspl_pages_are_cropped_to_the_printable_band() {
        let mut media = MediaSettings {
            width_mm: 110.,
            height_mm: 15.,
            gap_mm: 3.,
            darkness: 8,
            speed: 0,
            dpi: 203,
            flip: false,
            output: Default::default(),
            before: 0,
            more: false,
        };
        let mut page = RgbaImage::from_pixel(879, 120, image::Rgba([255; 4]));
        page.put_pixel(16, 0, image::Rgba([0, 0, 0, 255]));
        let mut pages = vec![page];
        fit_printable(&mut pages, &mut media, 2., 106.);
        assert_eq!(media.width_mm, 106.);
        assert_eq!(pages[0].width(), 847);
        assert_eq!(
            pages[0].get_pixel(0, 0)[0],
            0,
            "label x = 2 mm becomes the first dot"
        );
        let job = String::from_utf8_lossy(&encode(Language::Tspl, &pages, 1, &media).unwrap())
            .into_owned();
        assert!(job.starts_with("SIZE 4.173,"), "{job}");
    }
}
