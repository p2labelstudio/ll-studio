//! Printing part of a PDF page on a label: where the printed blocks are (a marketplace
//! shipping label is the first one), and the crop as an image. The page itself is drawn by
//! each app (PDFium on the desktop, Android's renderer on the phone); this works on the
//! drawn page so both apps find the same blocks.
use image::{imageops, DynamicImage, GrayImage, Luma};

/// A part of the page as fractions of its width and height (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Area {
    pub const WHOLE: Area = Area {
        left: 0.,
        top: 0.,
        right: 1.,
        bottom: 1.,
    };

    pub fn width(&self) -> f32 {
        self.right - self.left
    }
    pub fn height(&self) -> f32 {
        self.bottom - self.top
    }
}

/// The page's ink, from a drawn page (white behind).
pub struct Ink {
    gray: GrayImage,
}

impl Ink {
    pub fn new(page: &DynamicImage) -> Self {
        Self {
            gray: page.to_luma8(),
        }
    }

    fn dark(&self, x: u32, y: u32) -> bool {
        // The phone's rule: (3R + 6G + B) / 10 below 230.
        let Luma([v]) = *self.gray.get_pixel(x, y);
        v < 230
    }

    fn row_ink(&self, y: u32) -> u32 {
        (0..self.gray.width()).filter(|&x| self.dark(x, y)).count() as u32
    }

    fn col_ink(&self, x: u32, y0: u32, y1: u32) -> u32 {
        (y0..y1).filter(|&y| self.dark(x, y)).count() as u32
    }

    /// The box around all ink between two rows.
    pub fn bounds(&self, y0: u32, y1: u32) -> Option<Area> {
        let (w, h) = (self.gray.width(), self.gray.height());
        let rows: Vec<u32> = (y0..y1.min(h)).filter(|&y| self.row_ink(y) > 0).collect();
        let (first, last) = (*rows.first()?, *rows.last()?);
        let cols: Vec<u32> = (0..w)
            .filter(|&x| self.col_ink(x, first, last + 1) > 0)
            .collect();
        let (cf, cl) = (*cols.first()?, *cols.last()?);
        let pad = 0.006;
        Some(Area {
            left: (cf as f32 / w as f32 - pad).max(0.),
            top: (first as f32 / h as f32 - pad).max(0.),
            right: ((cl + 1) as f32 / w as f32 + pad).min(1.),
            bottom: ((last + 1) as f32 / h as f32 + pad).min(1.),
        })
    }

    /// All ink on the page, or the whole page when it is blank.
    pub fn all(&self) -> Area {
        self.bounds(0, self.gray.height()).unwrap_or(Area::WHOLE)
    }

    /// The printed blocks from top to bottom, split at blank bands. Marketplace PDFs put
    /// the shipping label first and the invoice under a gap or a dashed cut line.
    pub fn blocks(&self) -> Vec<Area> {
        let (w, h) = (self.gray.width(), self.gray.height());
        let gap = ((h as f32 * 0.012) as u32).max(3);
        let ink: Vec<u32> = (0..h).map(|y| self.row_ink(y)).collect();
        // Bands of rows with ink, split at blank bands.
        let mut bands: Vec<(u32, u32)> = Vec::new();
        let mut start: Option<u32> = None;
        let mut blank = 0;
        for y in 0..h {
            let i = ink[y as usize];
            // A dashed "cut here" line is thin and sparse: count it as blank.
            let above = y < 2 || ink[(y - 2) as usize] == 0;
            let below = y + 2 >= h || ink[(y + 2) as usize] == 0;
            let empty = i == 0
                || ((i as f32) < w as f32 * 0.5 && (i as f32) > w as f32 * 0.15 && above && below);
            if !empty {
                start.get_or_insert(y);
                blank = 0;
            } else if let Some(s) = start {
                blank += 1;
                if blank >= gap {
                    bands.push((s, y + 1 - blank));
                    start = None;
                    blank = 0;
                }
            }
        }
        if let Some(s) = start {
            bands.push((s, h));
        }
        // Parts close together (an address over a barcode) are one block: closer than 2% of
        // the page (about 6 mm on A4). A label and its invoice sit much further apart.
        let near = (h as f32 * 0.02) as u32;
        let mut merged: Vec<(u32, u32)> = Vec::new();
        for band in bands {
            match merged.last_mut() {
                Some(last) if band.0.saturating_sub(last.1) <= near => last.1 = band.1,
                _ => merged.push(band),
            }
        }
        let mut out: Vec<Area> = merged
            .into_iter()
            .filter_map(|(a, b)| self.bounds(a, b))
            .collect();
        out.retain(|a| a.height() > 0.04 && a.width() > 0.1);
        out
    }
}

/// The area of a drawn page, turned clockwise by `turn` quarter turns.
pub fn crop(page: &DynamicImage, area: Area, turn: u8) -> DynamicImage {
    let (w, h) = (page.width() as f32, page.height() as f32);
    let x = (area.left * w).clamp(0., w - 2.) as u32;
    let y = (area.top * h).clamp(0., h - 2.) as u32;
    let cw = ((area.width() * w) as u32).clamp(1, page.width() - x);
    let ch = ((area.height() * h) as u32).clamp(1, page.height() - y);
    let part = page.crop_imm(x, y, cw, ch);
    match turn % 4 {
        1 => DynamicImage::ImageRgba8(imageops::rotate90(&part)),
        2 => DynamicImage::ImageRgba8(imageops::rotate180(&part)),
        3 => DynamicImage::ImageRgba8(imageops::rotate270(&part)),
        _ => part,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    /// A page with a label at the top, a dashed cut line, and an invoice below.
    fn marketplace_page() -> DynamicImage {
        let (w, h) = (400u32, 600u32);
        let mut img = RgbaImage::from_pixel(w, h, Rgba([255, 255, 255, 255]));
        let mut fill = |x0: u32, y0: u32, x1: u32, y1: u32| {
            for y in y0..y1 {
                for x in x0..x1 {
                    img.put_pixel(x, y, Rgba([0, 0, 0, 255]));
                }
            }
        };
        fill(40, 30, 360, 280); // the shipping label
        for x in (20..380).step_by(12) {
            fill(x, 310, x + 6, 311); // a dashed cut line
        }
        fill(30, 340, 370, 560); // the invoice
        DynamicImage::ImageRgba8(img)
    }

    #[test]
    fn the_shipping_label_is_the_first_block() {
        let ink = Ink::new(&marketplace_page());
        let blocks = ink.blocks();
        assert_eq!(
            blocks.len(),
            2,
            "label and invoice, the cut line ignored: {blocks:?}"
        );
        let label = blocks[0];
        assert!(
            (label.left - 0.1).abs() < 0.01 && (label.top - 0.05).abs() < 0.01,
            "{label:?}"
        );
        assert!((label.bottom - 280. / 600.).abs() < 0.01);
        let part = crop(&marketplace_page(), label, 1);
        assert!(
            part.width() < part.height() + 200 && part.width() > 200,
            "turned a quarter"
        );
    }

    #[test]
    fn a_blank_page_is_used_whole() {
        let blank =
            DynamicImage::ImageRgba8(RgbaImage::from_pixel(100, 100, Rgba([255, 255, 255, 255])));
        let ink = Ink::new(&blank);
        assert!(ink.blocks().is_empty());
        assert_eq!(ink.all(), Area::WHOLE);
    }
}
