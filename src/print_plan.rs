//! What a print makes, worked out once for the PC, the phone and jobs sent between devices:
//! which records print, how many of each (the copies column), and how they fill the sheets.
use crate::model::Project;
use std::sync::Arc;

/// Most labels one print makes before copies.
pub const MAX_LABELS: usize = 10_000;

/// How many pages of `width` × `height` mm go to the printer at a time, so a long run needs
/// no more than `megabytes` of memory for its pictures.
pub fn part_size(width: f32, height: f32, dpi: u32, megabytes: usize) -> usize {
    let dots = |mm: f32| (mm.max(1.) * dpi as f32 / 25.4).ceil() as usize;
    (megabytes * 1_000_000 / (dots(width) * dots(height) * 4).max(1)).clamp(1, 250)
}

/// A part ends where a group of labels is cut, so cutting every so many goes on evenly.
pub fn whole_groups(part: usize, output: &crate::print::Output, copies: u32) -> usize {
    if output.finish != crate::print::Finish::Cut {
        return part;
    }
    // Pages after which the labels come out as whole groups.
    let every = output.cut_every.max(1) as usize;
    let pages = (1..=every).find(|n| n * copies.max(1) as usize % every == 0).unwrap_or(every);
    if pages <= part { part / pages * pages } else { part }
}

/// A run cut into parts. A printer that repeats a page by itself gets each page once; for
/// the others every copy is sent, so copies count towards the size of a part as well.
pub struct Parts<'a> {
    pages: &'a [usize],
    copies: u32,
    repeats: bool,
    size: usize,
}

/// One part: its pages, how often the printer repeats each, the labels (with copies) sent
/// before it, and whether another part follows.
#[derive(Debug, PartialEq)]
pub struct Part {
    pub pages: Vec<usize>,
    pub copies: u32,
    pub before: u32,
    pub more: bool,
}

impl<'a> Parts<'a> {
    pub fn new(pages: &'a [usize], copies: u32, repeats: bool, size: usize, output: &crate::print::Output) -> Self {
        let copies = copies.max(1);
        Self { pages, copies, repeats, size: whole_groups(size, output, if repeats { copies } else { 1 }) }
    }

    /// Pages to send, each copy counted when it is sent on its own.
    pub fn total(&self) -> usize {
        if self.repeats { self.pages.len() } else { self.pages.len().saturating_mul(self.copies as usize) }
    }

    pub fn count(&self) -> usize {
        self.total().div_ceil(self.size)
    }

    pub fn get(&self, n: usize) -> Option<Part> {
        let from = n.checked_mul(self.size).filter(|from| *from < self.total())?;
        let to = (from + self.size).min(self.total());
        let more = to < self.total();
        let part = |pages, copies, before| Part { pages, copies, before, more };
        Some(if self.repeats {
            part(self.pages[from..to].to_vec(), self.copies, (from as u32).saturating_mul(self.copies))
        } else {
            part((from..to).map(|i| self.pages[i / self.copies as usize]).collect(), 1, from as u32)
        })
    }

    pub fn iter(&self) -> impl Iterator<Item = Part> + '_ {
        (0..self.count()).filter_map(|n| self.get(n))
    }
}

/// The records on `pages`, in order.
fn rows_on(project: &Project, pages: &[usize]) -> Vec<usize> {
    let per_page = project.grid.count().max(1);
    let count = project.data.as_ref().map_or(0, |d| d.count());
    pages
        .iter()
        .flat_map(|p| p * per_page..(p + 1) * per_page)
        .filter(|row| *row < count)
        .collect()
}

/// Whether records print their own number of times.
pub fn has_quantities(project: &Project) -> bool {
    project.data.as_ref().zip(project.copies_column.as_ref()).is_some_and(|(d, column)| {
        d.headers.iter().any(|h| h.eq_ignore_ascii_case(column))
    })
}

/// Sheets and labels of one run through `pages`, before copies. An empty place on the last
/// sheet is not a label.
pub fn totals(project: &Project, pages: &[usize]) -> (usize, usize) {
    let per_page = project.grid.count().max(1);
    if project.data.is_none() {
        let end = project.series_end().unwrap_or(usize::MAX);
        let labels = pages.iter().map(|p| end.saturating_sub(p * per_page).min(per_page)).sum();
        return (pages.len(), labels);
    }
    let rows = rows_on(project, pages);
    if !has_quantities(project) {
        return (pages.len(), rows.len());
    }
    let labels = rows.iter().fold(0usize, |sum, r| sum.saturating_add(project.copies_of(*r).unwrap_or(0) as usize));
    (labels.div_ceil(per_page), labels)
}

/// What stops these pages from printing: a quantity that is not a whole number, with the row
/// it is in, as the sheet counts them.
fn unreadable(project: &Project, pages: &[usize]) -> Option<String> {
    if !has_quantities(project) {
        return None;
    }
    let column = project.copies_column.as_deref().unwrap_or_default();
    rows_on(project, pages)
        .into_iter()
        .find_map(|row| project.copies_of(row).err().map(|cell| (row, cell)))
        .map(|(row, cell)| {
            // Ticked rows are a sheet of their own: name the record as the person sees it.
            let record = project.data.as_ref().and_then(|d| d.source_rows.get(row)).copied().unwrap_or(row) + 1;
            // A sheet can show 2.5 as 3: say so, or nobody finds it there.
            let shown = project.data.as_ref().and_then(|d| {
                let c = d.headers.iter().position(|h| h == column).or_else(|| d.headers.iter().position(|h| h.eq_ignore_ascii_case(column)))?;
                d.number_behind(row, c).map(|_| format!(" (the sheet shows “{}”)", d.rows[row][c]))
            }).unwrap_or_default();
            format!("Record {record} has “{cell}” under {column}{shown}. Use a whole number there, or leave it blank to skip the record")
        })
}

/// What stops these pages from printing: an unreadable quantity, or more labels than one
/// print takes.
pub fn problem(project: &Project, pages: &[usize]) -> Option<String> {
    unreadable(project, pages).or_else(|| {
        let (_, labels) = totals(project, pages);
        (labels > MAX_LABELS.max(pages.len() * project.grid.count().max(1)))
            .then(|| format!("This makes {labels} labels. Print up to {MAX_LABELS} at a time"))
    })
}

/// The label and pages to export. A document holds every copy, like the print; pictures are
/// one file per different label, so copies would only be the same file again.
pub fn export(project: &Project, pages: &[usize], pictures: bool) -> Result<(Project, Vec<usize>), String> {
    if pictures && project.grid.count() <= 1 && has_quantities(project) {
        if let Some(problem) = unreadable(project, pages) {
            return Err(problem);
        }
        let wanted: Vec<usize> = pages.iter().copied().filter(|p| project.copies_of(*p).is_ok_and(|n| n > 0)).collect();
        return if wanted.is_empty() { Err(NOTHING.into()) } else { Ok((project.clone(), wanted)) };
    }
    expand(project, pages)
}

const NOTHING: &str = "The copies column is 0 or blank for every selected label";

/// The label and pages to render: with a copies column every record is repeated its own
/// number of times (0 or blank skips it) and the sheets are filled again. Record numbers
/// and counters stay those of the record.
pub fn expand(project: &Project, pages: &[usize]) -> Result<(Project, Vec<usize>), String> {
    if let Some(problem) = problem(project, pages) {
        return Err(problem);
    }
    let (_, labels) = totals(project, pages);
    let (Some(data), true) = (&project.data, has_quantities(project)) else {
        return Ok((project.clone(), pages.to_vec()));
    };
    if labels == 0 {
        return Err(NOTHING.into());
    }
    let mut filled = (**data).clone();
    (filled.rows, filled.source_rows) = rows_on(project, pages)
        .into_iter()
        .flat_map(|row| std::iter::repeat_n(row, project.copies_of(row).unwrap_or(0) as usize))
        .map(|row| (data.rows[row].clone(), data.source_rows.get(row).copied().unwrap_or(row)))
        .unzip();
    let mut p = project.clone();
    p.data = Some(Arc::new(filled));
    // Done: never applied twice.
    p.copies_column = None;
    let sheets = labels.div_ceil(p.grid.count().max(1));
    Ok((p, (0..sheets).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{data::DataSource, model::LabelGrid};

    fn stock(columns: u8) -> Project {
        let mut p = Project::default();
        p.grid = LabelGrid { columns, rows: 1, gap_x: 0., gap_y: 0., show_guides: true };
        p.copies_column = Some("qty".into());
        p.data = Some(Arc::new(DataSource {
            source_rows: vec![],
            exact: Vec::new(),
            name: "s".into(),
            sheet: String::new(),
            headers: vec!["Name".into(), "Qty".into()],
            rows: [("A", "0"), ("B", "2"), ("C", "3"), ("D", "")].map(|(a, b)| vec![a.into(), b.into()]).to_vec(),
        }));
        p
    }

    fn printed(p: &Project, pages: &[usize]) -> Vec<String> {
        let d = p.data.as_ref().unwrap();
        rows_on(p, pages).iter().map(|r| d.resolve("{{#}}{{Name}}", *r).unwrap()).collect()
    }

    #[test]
    fn every_record_prints_its_own_number_of_times() {
        let p = stock(1);
        assert_eq!(totals(&p, &[0, 1, 2, 3]), (5, 5));
        let (e, pages) = expand(&p, &[0, 1, 2, 3]).unwrap();
        assert_eq!(printed(&e, &pages), ["2B", "2B", "3C", "3C", "3C"]);
        // Again changes nothing.
        assert_eq!(expand(&e, &pages).unwrap().1, pages);
        let (e, pages) = expand(&p, &[2]).unwrap();
        assert_eq!(printed(&e, &pages), ["3C"; 3]);
        assert!(expand(&p, &[0, 3]).unwrap_err().contains("0 or blank"));
    }

    #[test]
    fn labels_side_by_side_fill_the_sheets_again() {
        let p = stock(2);
        assert_eq!(totals(&p, &[0, 1]), (3, 5));
        let (e, pages) = expand(&p, &[0, 1]).unwrap();
        assert_eq!((pages, e.data.as_ref().unwrap().count()), (vec![0, 1, 2], 5));
    }

    #[test]
    fn long_runs_go_out_in_parts_that_fit_the_memory() {
        // 4 × 6 inches at 203 dpi is 4 MB a page; a small tag is limited by the count.
        assert_eq!(part_size(101.6, 152.4, 203, 256), 64);
        assert_eq!(part_size(50., 25., 203, 256), 250);
        assert_eq!(part_size(300., 1000., 600, 64), 1);
        // Cut every 7: a part holds whole groups of 7 labels.
        let cut = |cut_every| crate::print::Output { finish: crate::print::Finish::Cut, cut_every, ..Default::default() };
        assert_eq!((whole_groups(100, &cut(7), 1), whole_groups(100, &cut(6), 4), whole_groups(20, &cut(50), 1)), (98, 99, 20));
        assert_eq!(whole_groups(100, &Default::default(), 1), 100);
    }

    #[test]
    fn parts_hold_every_copy_in_order() {
        let plain = crate::print::Output::default();
        // The printer repeats: 5 pages in parts of 2, three copies each.
        let parts = Parts::new(&[4, 5, 6, 7, 8], 3, true, 2, &plain);
        assert_eq!((parts.total(), parts.count()), (5, 3));
        assert_eq!(parts.get(1), Some(Part { pages: vec![6, 7], copies: 3, before: 6, more: true }));
        assert_eq!(parts.get(2), Some(Part { pages: vec![8], copies: 3, before: 12, more: false }));
        assert_eq!(parts.get(3), None);
        // It does not: two pages, 999 copies of each, never more than 100 in one part.
        let parts = Parts::new(&[1, 2], 999, false, 100, &plain);
        let all: Vec<usize> = parts.iter().flat_map(|p| { assert!(p.pages.len() <= 100 && p.copies == 1); p.pages }).collect();
        assert_eq!((all.len(), all[998], all[999], parts.count()), (1998, 1, 2, 20));
        assert_eq!(Parts::new(&[], 1, true, 10, &plain).count(), 0);
    }

    #[test]
    fn a_zebra_cuts_every_so_many_labels_also_with_copies() {
        use crate::print::{encode, repeats, Finish, Language, MediaSettings, Output};
        let output = Output { finish: Finish::Cut, cut_every: 3, ..Default::default() };
        assert!(repeats(Language::Zpl, &output, 6) && !repeats(Language::Zpl, &output, 2));
        // Three records, two copies each: six labels, cut after the third and the sixth.
        let parts = Parts::new(&[0, 1, 2], 2, repeats(Language::Zpl, &output, 2), 4, &output);
        let mut modes = String::new();
        for part in parts.iter() {
            let media = MediaSettings { width_mm: 10., height_mm: 5., gap_mm: 2., darkness: 7, speed: 0, dpi: 203, flip: false, output, before: part.before, more: part.more };
            let images = vec![image::RgbaImage::from_pixel(8, 4, image::Rgba([0, 0, 0, 255])); part.pages.len()];
            let job = String::from_utf8(encode(Language::Zpl, &images, part.copies, &media).unwrap()).unwrap();
            modes.extend(job.lines().filter_map(|l| l.strip_prefix("^MM")));
        }
        assert_eq!(modes, "TTCTTC");
    }

    #[test]
    fn an_empty_place_is_not_a_label() {
        let mut p = stock(3);
        p.copies_column = None;
        assert_eq!(totals(&p, &[0, 1]), (2, 4));
        assert_eq!(totals(&p, &[1]), (1, 1));
        p.data = None;
        assert_eq!(totals(&p, &[0]), (1, 3));
    }

    #[test]
    fn quantities_read_as_people_write_them() {
        use crate::model::quantity;
        for (text, n) in [("12", 12), (" 3 ", 3), ("1,200", 1200), ("1 200", 1200), ("1\u{a0}200", 1200), ("1,200,000", 1_000_000 + 200_000), ("3.00", 3), ("2,0", 2), ("5 pcs", 5), ("7 Stk.", 7), ("", 0), ("0", 0), ("-", 0), ("1,200.00", 1200)] {
            let expected = (n <= 1_000_000).then_some(n);
            assert_eq!(quantity(text), expected, "{text}");
        }
        for text in ["10k", "2dozen", "12a", "two", "2.5", "-3", "1,20,0", "3-4", "1.200", "3.000", "0,125", "0,500", "1,000 000", "1 2", "1  2", "1  200", "12 34", "1234 567", "x3", "#N/A"] {
            assert_eq!(quantity(text), None, "{text}");
        }
        // Said out loud, never skipped.
        let mut p = stock(1);
        Arc::make_mut(p.data.as_mut().unwrap()).rows[1][1] = "two".into();
        let said = expand(&p, &[0, 1, 2]).unwrap_err();
        assert!(said.contains("Record 2") && said.contains("two"), "{said}");
        assert!(expand(&p, &[2]).is_ok(), "other records still print");
        // Ticked rows keep the number the person sees.
        Arc::make_mut(p.data.as_mut().unwrap()).source_rows = vec![7, 19, 30, 31];
        assert!(problem(&p, &[1]).unwrap().contains("Record 20"));
        // More than one print takes is said before printing, however large.
        Arc::make_mut(p.data.as_mut().unwrap()).rows[1][1] = "1,000,000".into();
        assert!(problem(&p, &[1]).unwrap().contains("up to 10000"));
    }

    #[test]
    fn the_chosen_column_counts_not_one_with_a_similar_name() {
        let mut p = stock(1);
        let d = Arc::make_mut(p.data.as_mut().unwrap());
        d.headers = vec!["Qty".into(), "qty".into()];
        d.rows = vec![vec!["0".into(), "5".into()], vec!["1".into(), "0".into()]];
        assert_eq!((p.copies_of(0), p.copies_of(1)), (Ok(5), Ok(0)));
        p.copies_column = Some("QTY".into());
        assert_eq!(p.copies_of(1), Ok(1), "an older label that wrote it in other capitals");
    }

    #[test]
    fn exports_follow_the_quantities() {
        let p = stock(1);
        let (e, pages) = export(&p, &[0, 1, 2, 3], false).unwrap();
        assert_eq!(printed(&e, &pages), ["2B", "2B", "3C", "3C", "3C"]);
        assert_eq!(export(&p, &[0, 1, 2, 3], true).unwrap().1, [1, 2], "one picture of each, none of the skipped");
        assert!(export(&p, &[0, 3], true).is_err());
        let two_up = stock(2);
        assert_eq!(export(&two_up, &[0, 1], true).unwrap().1, [0, 1, 2]);
    }

    #[test]
    fn a_slip_in_the_sheet_does_not_print_a_mountain() {
        let mut p = stock(1);
        Arc::make_mut(p.data.as_mut().unwrap()).rows = vec![vec!["A".into(), "9999".into()]; 3];
        assert!(expand(&p, &[0, 1, 2]).unwrap_err().contains("29997"));
    }
}
