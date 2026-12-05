use image::RgbaImage;

/// Tonal fallback for ordinary Windows drivers without a standard darkness setting.
/// The untouched 7 setting preserves the source raster exactly.
pub fn adjust(image: &mut RgbaImage, darkness: u8) {
    if darkness == 7 {
        return;
    }
    let strength = if darkness < 7 {
        0.55 + 0.45 * (darkness.saturating_sub(1) as f32 / 6.)
    } else {
        1. + 0.45 * (darkness.saturating_sub(7) as f32 / 8.)
    };
    for pixel in image.pixels_mut() {
        for channel in &mut pixel.0[..3] {
            let ink = 255. - *channel as f32;
            *channel = (255. - ink * strength).clamp(0., 255.).round() as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;
    #[test]
    fn neutral_is_exact_and_extremes_change_tones() {
        let original = RgbaImage::from_pixel(1, 1, Rgba([100, 100, 100, 255]));
        let mut neutral = original.clone();
        adjust(&mut neutral, 7);
        assert_eq!(neutral, original);
        let mut light = original.clone();
        adjust(&mut light, 1);
        let mut dark = original.clone();
        adjust(&mut dark, 15);
        assert!(light[(0, 0)][0] > 100);
        assert!(dark[(0, 0)][0] < 100);
    }
}
