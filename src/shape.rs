//! Lines of text as glyphs in their places. Plain Latin, Greek and Cyrillic text is set
//! letter by letter, as it always was. Writing whose letters join, stack or change places
//! (Hindi, Tamil, Arabic, Thai…) goes through a shaper, and text from right to left is put in
//! the order it is read. A letter the chosen font lacks comes from an installed font that has it.
use crate::fonts::{self, LabelFont};
use ab_glyph::{Font, GlyphId, PxScale, ScaleFont};
use unicode_bidi::{BidiInfo, Level};

/// One glyph, placed from the start of the line in pixels, at the line's own scale.
#[derive(Clone, Copy, Debug)]
pub struct Glyph {
    /// Its font, in `Line::fonts`.
    pub font: usize,
    pub id: GlyphId,
    pub x: f32,
    /// Above the baseline.
    pub y: f32,
    pub advance: f32,
    /// Glyphs of one letter (its marks included) share this.
    pub cluster: usize,
}

/// A line set in its fonts, from left to right.
#[derive(Clone)]
pub struct Line {
    /// The chosen font first, then those that lent a letter.
    pub fonts: Vec<LabelFont>,
    pub glyphs: Vec<Glyph>,
    pub width: f32,
    /// Its letters join up or lean on each other, so they keep their distances.
    pub joined: bool,
}

/// Pixel scale for an em size, so `font_mm` matches the point size in other software.
pub fn px_scale(font: &LabelFont, em_px: f32, stretch: f32) -> PxScale {
    let upem = font.units_per_em().unwrap_or(1000.);
    let y = em_px * font.height_unscaled() / upem;
    PxScale { x: y * stretch, y }
}

/// Never drawn itself: it only joins, parts or varies its neighbours.
pub fn unseen(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{e0100}'..='\u{e01ef}')
}

/// Marks that sit on the letter before them, and joiners: they stay in its font.
fn clings(c: char) -> bool {
    unseen(c)
        || matches!(c as u32,
            0x0300..=0x036f | 0x0483..=0x0489 | 0x0591..=0x05bd | 0x05bf | 0x05c1..=0x05c7 | 0x0610..=0x061a | 0x064b..=0x065f | 0x0670 | 0x06d6..=0x06ed
            | 0x0900..=0x0903 | 0x093a..=0x094f | 0x0951..=0x0957 | 0x0962..=0x0963
            | 0x0981..=0x0983 | 0x09bc..=0x09cd | 0x09d7 | 0x0a01..=0x0a03 | 0x0a3c..=0x0a51 | 0x0a70..=0x0a71 | 0x0a81..=0x0a83 | 0x0abc..=0x0acd
            | 0x0b01..=0x0b03 | 0x0b3c..=0x0b57 | 0x0b82 | 0x0bbe..=0x0bcd | 0x0bd7 | 0x0c00..=0x0c04 | 0x0c3c..=0x0c56 | 0x0c81..=0x0c83 | 0x0cbc..=0x0cd6
            | 0x0d00..=0x0d03 | 0x0d3b..=0x0d4d | 0x0d57 | 0x0d81..=0x0d83 | 0x0dca..=0x0ddf | 0x0df2..=0x0df3
            | 0x0e31 | 0x0e34..=0x0e3a | 0x0e47..=0x0e4e | 0x0eb1 | 0x0eb4..=0x0ebc | 0x0ec8..=0x0ece | 0x0f71..=0x0f84 | 0x0f90..=0x0fbc
            | 0x102b..=0x103e | 0x17b4..=0x17d3 | 0x1ab0..=0x1aff | 0x1dc0..=0x1dff | 0x20d0..=0x20ff | 0x302a..=0x302f | 0x3099..=0x309a | 0xa8e0..=0xa8f1 | 0xfe20..=0xfe2f | 0x1f3fb..=0x1f3ff)
}

/// Whether a line needs more than its letters side by side.
fn complex(text: &str) -> bool {
    text.chars().any(|c| {
        clings(c)
            || matches!(c as u32,
                0x0590..=0x109f | 0x1100..=0x11ff | 0x1700..=0x18af | 0x1900..=0x1aaf | 0x1b00..=0x1c4f | 0xa800..=0xa8df | 0xa900..=0xaaff | 0xabc0..=0xabff
                | 0xfb1d..=0xfdff | 0xfe70..=0xfeff | 0x10800..=0x10fff | 0x11000..=0x11fff | 0x1e800..=0x1efff | 0x1f1e6..=0x1f1ff)
    })
}

/// Tabs and other control characters print as spaces rather than missing-glyph boxes.
fn plain(c: char) -> char {
    if c.is_control() { ' ' } else { c }
}

/// The letters of `text` that no installed font has: they print as empty boxes.
pub fn missing(text: &str, font: &LabelFont, bold: bool, italic: bool) -> String {
    let mut out = String::new();
    for c in text.chars() {
        let known = c.is_control() || c.is_whitespace() || unseen(c) || font.glyph_id(c).0 != 0 || out.contains(c);
        if !known && fonts::with_letter(c, bold, italic).is_none() {
            out.push(c);
        }
    }
    out
}

/// Sets one line of text at `em_px`, `stretch` times as wide as the font is drawn.
pub fn line(text: &str, font: &LabelFont, bold: bool, italic: bool, em_px: f32, stretch: f32) -> Line {
    let mut line = Line { fonts: vec![font.clone()], glyphs: Vec::new(), width: 0., joined: complex(text) };
    if line.joined {
        line.shaped(text, bold, italic, em_px, stretch);
    } else {
        line.letter_by_letter(text, bold, italic, em_px, stretch);
    }
    line
}

impl Line {
    /// The font for `c`: the chosen one, or one that has the letter. `near`: the font of the
    /// letter before, for a mark that belongs to it.
    fn font_for(&mut self, c: char, near: usize, bold: bool, italic: bool) -> usize {
        if clings(c) && (unseen(c) || self.fonts[near].glyph_id(c).0 != 0) {
            return near;
        }
        if c.is_whitespace() || self.fonts[0].glyph_id(c).0 != 0 {
            return 0;
        }
        if let Some(i) = self.fonts.iter().position(|f| f.glyph_id(c).0 != 0) {
            return i;
        }
        match fonts::with_letter(c, bold, italic) {
            Some(found) => {
                self.fonts.push(found);
                self.fonts.len() - 1
            }
            None => 0,
        }
    }

    fn letter_by_letter(&mut self, text: &str, bold: bool, italic: bool, em_px: f32, stretch: f32) {
        let mut previous: Option<(usize, GlyphId)> = None;
        for (cluster, c) in text.chars().map(plain).enumerate() {
            let font = self.font_for(c, 0, bold, italic);
            let scaled = self.fonts[font].as_scaled(px_scale(&self.fonts[font], em_px, stretch));
            let id = scaled.glyph_id(c);
            if let Some((_, p)) = previous.filter(|(f, _)| *f == font) {
                self.width += scaled.kern(p, id);
            }
            let advance = scaled.h_advance(id);
            self.glyphs.push(Glyph { font, id, x: self.width, y: 0., advance, cluster });
            self.width += advance;
            previous = Some((font, id));
        }
    }

    fn shaped(&mut self, text: &str, bold: bool, italic: bool, em_px: f32, stretch: f32) {
        let text: String = text.chars().map(plain).collect();
        let info = BidiInfo::new(&text, None);
        for paragraph in &info.paragraphs {
            let (levels, runs) = info.visual_runs(paragraph, paragraph.range.clone());
            for run in runs {
                let level: Level = levels[run.start];
                // Pieces of the run in one font each, in the order they are written.
                let mut pieces: Vec<(usize, std::ops::Range<usize>)> = Vec::new();
                for (i, c) in text[run.clone()].char_indices() {
                    let at = run.start + i;
                    let near = pieces.last().map_or(0, |(f, _)| *f);
                    let font = self.font_for(c, near, bold, italic);
                    match pieces.last_mut() {
                        Some((f, range)) if *f == font => range.end = at + c.len_utf8(),
                        _ => pieces.push((font, at..at + c.len_utf8())),
                    }
                }
                if level.is_rtl() {
                    pieces.reverse();
                }
                for (font, range) in pieces {
                    self.piece(&text, range, font, level.is_rtl(), em_px, stretch);
                }
            }
        }
    }

    /// Shapes `range` of `text` in one font and one direction, and adds it at the end.
    fn piece(&mut self, text: &str, range: std::ops::Range<usize>, font: usize, rtl: bool, em_px: f32, stretch: f32) {
        let face = self.fonts[font].shaper();
        let mut buffer = rustybuzz::UnicodeBuffer::new();
        for (i, c) in text[range.clone()].char_indices() {
            buffer.add(c, (range.start + i) as u32);
        }
        buffer.set_direction(if rtl { rustybuzz::Direction::RightToLeft } else { rustybuzz::Direction::LeftToRight });
        buffer.guess_segment_properties();
        // `guess` keeps a direction that is set; digits in an Arabic line are left to right.
        let set = rustybuzz::shape(face, &[], buffer);
        let unit = em_px / face.units_per_em().max(1) as f32;
        for (info, pos) in set.glyph_infos().iter().zip(set.glyph_positions()) {
            let advance = pos.x_advance as f32 * unit * stretch;
            self.glyphs.push(Glyph {
                font,
                id: GlyphId(info.glyph_id as u16),
                x: self.width + pos.x_offset as f32 * unit * stretch,
                y: pos.y_offset as f32 * unit,
                advance,
                cluster: info.cluster as usize,
            });
            self.width += advance;
        }
    }
}

/// Where a word may be broken although it has no spaces: between Chinese or Japanese letters,
/// and between the letters of Thai, Lao, Khmer and Burmese, which are written without spaces.
/// Byte offsets into `word`; empty for everything else.
pub fn breaks(word: &str) -> Vec<usize> {
    let apart = |c: char| matches!(c as u32, 0x2e80..=0x30ff | 0x31f0..=0x31ff | 0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xf900..=0xfaff | 0xff01..=0xffef | 0x20000..=0x3ffff);
    let spaceless = |c: char| matches!(c as u32, 0x0e00..=0x0eff | 0x1000..=0x109f | 0x1780..=0x17ff);
    // Closing marks and small letters never begin a line, opening marks never end one.
    let closes = |c: char| "、。，．！？：；）］｝」』】〉》〕ー々ゝゞぁぃぅぇぉっゃゅょゎァィゥェォッャュョヮヵヶ…‥%％℃".contains(c);
    let opens = |c: char| "（［｛「『【〈《〔".contains(c);
    // A Thai vowel written before its letter stays with it.
    let leads = |c: char| matches!(c as u32, 0x0e40..=0x0e44 | 0x0ec0..=0x0ec4);
    // Khmer and Burmese stack the next letter under this sign.
    let stacks = |c: char| matches!(c as u32, 0x17d2 | 0x1039);
    let letters: Vec<(usize, char)> = word.char_indices().collect();
    letters
        .windows(2)
        .filter(|w| {
            let (a, b) = (w[0].1, w[1].1);
            let may = apart(a) && (apart(b) || b.is_alphanumeric()) || apart(b) && a.is_alphanumeric() || spaceless(a) && spaceless(b);
            // Thai follows sara am and similar vowels like marks.
            let follows = matches!(b as u32, 0x0e30..=0x0e33 | 0x0e45 | 0x0eb0..=0x0eb3);
            may && !clings(b) && !follows && !closes(b) && !opens(a) && !leads(a) && !stacks(a)
        })
        .map(|w| w[1].0)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(text: &str) -> Line {
        line(text, &crate::render::load_font().unwrap(), false, false, 100., 1.)
    }

    #[test]
    fn plain_text_is_set_letter_by_letter() {
        let set = set("AV fi é\tx");
        assert_eq!((set.glyphs.len(), set.fonts.len()), (9, 1));
        assert!(set.glyphs.iter().all(|g| g.y == 0.) && set.width > 100.);
        // Side by side, in order.
        assert!(set.glyphs.windows(2).all(|g| g[0].x < g[1].x));
    }

    #[test]
    #[cfg_attr(not(windows), ignore = "needs the fonts Windows installs (Nirmala UI, Segoe UI)")]
    fn indian_and_arabic_letters_join_and_find_their_place() {
        // The short i is typed after its letter and stands before it.
        let hindi = set("हिन्दी");
        let first: Vec<usize> = hindi.glyphs.iter().map(|g| g.cluster).collect();
        assert!(hindi.glyphs.len() < "हिन्दी".chars().count(), "the n and d are one: {first:?}");
        assert!(hindi.glyphs.iter().all(|g| g.id.0 != 0 && g.font == 1), "lent by a font that has them");
        // Arabic runs from right to left: the last letter typed stands first.
        let arabic = set("سلام");
        assert!(arabic.glyphs.windows(2).all(|g| g[0].cluster >= g[1].cluster) && arabic.glyphs.iter().all(|g| g.id.0 != 0));
        // Joined, a word is narrower than its letters on their own.
        let apart: f32 = "سلام".chars().map(|c| set(&c.to_string()).width).sum();
        assert!(arabic.width < apart * 0.95, "{} {apart}", arabic.width);
        // Numbers and Latin words inside stay left to right.
        let mixed = set("سعر 125 USD");
        let digits: Vec<usize> = mixed.glyphs.iter().filter(|g| (7..10).contains(&g.cluster)).map(|g| g.cluster).collect();
        assert_eq!(digits, [7, 8, 9]);
        assert!(missing("हिन्दी தமிழ் বাংলা العربية ไทย 中文 日本語 한국어 עברית", &crate::render::load_font().unwrap(), false, false).is_empty());
    }

    #[test]
    fn writing_without_spaces_can_be_broken() {
        let parts = |w: &str| {
            let mut at: Vec<usize> = breaks(w);
            at.push(w.len());
            at.iter().scan(0, |from, to| { let part = w[*from..*to].to_string(); *from = *to; Some(part) }).collect::<Vec<_>>()
        };
        assert_eq!(parts("純小麦粉、砂糖"), ["純", "小", "麦", "粉、", "砂", "糖"]);
        assert_eq!(parts("（中文）A5"), ["（中", "文）", "A5"]);
        assert_eq!(parts("น้ำตาล"), ["น้ำ", "ตา", "ล"]);
        assert_eq!(parts("Sourdough"), ["Sourdough"]);
        assert_eq!(parts("हिन्दी"), ["हिन्दी"]);
    }
}
