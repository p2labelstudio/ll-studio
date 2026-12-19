//! The open document: project, file identity and undo history, plus the editing
//! operations that act on a selection.
use crate::{
    formats::Format,
    model::{Element, GridCell, Kind, Project, MAX_ELEMENTS},
};
use std::{collections::BTreeSet, path::PathBuf};

pub type Selection = BTreeSet<usize>;

pub struct Document {
    pub project: Project,
    pub path: Option<PathBuf>,
    /// Original BarTender file that native saving patches.
    pub native_source: Option<PathBuf>,
    /// Entry in the template library this document is stored as.
    pub library_id: Option<String>,
    /// Increments on every change; caches and the dirty flag compare against it.
    pub generation: u64,
    saved_generation: u64,
    undo: Vec<Project>,
    redo: Vec<Project>,
    session_open: bool,
}

const HISTORY: usize = 100;

/// Generations are unique across all documents, so caches keyed on them never mistake
/// a newly opened label for the previous one (same size and object count).
fn next_generation() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

impl Document {
    pub fn new(project: Project) -> Self {
        let generation = next_generation();
        Self {
            project,
            path: None,
            native_source: None,
            library_id: None,
            generation,
            saved_generation: generation,
            undo: Vec::new(),
            redo: Vec::new(),
            session_open: false,
        }
    }
    pub fn opened(project: Project, path: PathBuf) -> Self {
        let mut doc = Self::new(project);
        if Format::of(&path) == Format::Btw {
            doc.native_source = Some(path.clone());
        }
        doc.path = Some(path);
        doc
    }
    /// Mutable access for an edit. The first call in a session records one undo step,
    /// so a whole drag or typing burst undoes at once.
    pub fn edit(&mut self) -> &mut Project {
        if !self.session_open {
            self.undo.push(self.project.clone());
            if self.undo.len() > HISTORY {
                self.undo.remove(0);
            }
            self.redo.clear();
            self.session_open = true;
        }
        self.generation = next_generation();
        &mut self.project
    }
    /// Ends the current edit session (called when no pointer or text input is active).
    pub fn end_session(&mut self) {
        self.session_open = false;
    }
    /// A one-shot edit that is always its own undo step.
    pub fn apply(&mut self, f: impl FnOnce(&mut Project)) {
        self.end_session();
        f(self.edit());
        self.end_session();
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn undo(&mut self) -> bool {
        self.end_session();
        let Some(previous) = self.undo.pop() else {
            return false;
        };
        self.redo
            .push(std::mem::replace(&mut self.project, previous));
        self.generation = next_generation();
        true
    }
    pub fn redo(&mut self) -> bool {
        self.end_session();
        let Some(next) = self.redo.pop() else {
            return false;
        };
        self.undo.push(std::mem::replace(&mut self.project, next));
        self.generation = next_generation();
        true
    }
    pub fn is_dirty(&self) -> bool {
        self.generation != self.saved_generation
    }
    pub fn mark_saved(&mut self, path: PathBuf) {
        if Format::of(&path) == Format::Btw {
            self.native_source = Some(path.clone());
        }
        self.path = Some(path);
        self.saved_generation = self.generation;
    }
    /// Treats the current state as saved (after the user chose not to save).
    pub(super) fn restore_dirty(&mut self) {
        self.saved_generation = 0;
    }

    pub fn mark_clean(&mut self) {
        self.saved_generation = self.generation;
    }
    pub fn format(&self) -> Format {
        self.path.as_deref().map_or(Format::Project, Format::of)
    }
    pub fn display_name(&self) -> String {
        if !self.project.name.trim().is_empty() {
            return self.project.name.clone();
        }
        self.path
            .as_deref()
            .map(crate::formats::file_stem)
            .unwrap_or_else(|| "Untitled label".into())
    }
}

/// Adds every member of any group touched by `selection`.
pub fn expand_groups(project: &Project, selection: &mut Selection) {
    selection.retain(|i| *i < project.elements.len());
    let groups: BTreeSet<&String> = selection
        .iter()
        .filter_map(|i| project.elements[*i].group.as_ref())
        .collect();
    if groups.is_empty() {
        return;
    }
    let members: Vec<usize> = project
        .elements
        .iter()
        .enumerate()
        .filter(|(_, e)| e.group.as_ref().is_some_and(|g| groups.contains(g)))
        .map(|(i, _)| i)
        .collect();
    selection.extend(members);
}

pub fn bounds(project: &Project, selection: &Selection) -> Option<GridCell> {
    let mut it = selection.iter().filter_map(|i| project.elements.get(*i));
    let first = it.next()?;
    let (mut l, mut t, mut r, mut b) = (
        first.x,
        first.y,
        first.x + first.width,
        first.y + first.height,
    );
    for e in it {
        l = l.min(e.x);
        t = t.min(e.y);
        r = r.max(e.x + e.width);
        b = b.max(e.y + e.height);
    }
    Some(GridCell {
        x: l,
        y: t,
        width: r - l,
        height: b - t,
    })
}

/// Maps the selection from `before` to `after` bounds, scaling members proportionally.
pub fn transform(
    project: &mut Project,
    originals: &[(usize, Element)],
    before: GridCell,
    after: GridCell,
) {
    let sx = if before.width > 0. {
        after.width / before.width
    } else {
        1.
    };
    let sy = if before.height > 0. {
        after.height / before.height
    } else {
        1.
    };
    for (i, original) in originals {
        if let Some(e) = project.elements.get_mut(*i) {
            e.x = after.x + (original.x - before.x) * sx;
            e.y = after.y + (original.y - before.y) * sy;
            e.width = (original.width * sx).max(0.2);
            e.height = (original.height * sy).max(0.2);
        }
    }
}

pub fn new_id() -> String {
    format!(
        "{:x}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    )
}

#[derive(Clone, Copy)]
pub enum AlignTo {
    Left,
    HCenter,
    Right,
    Top,
    VCenter,
    Bottom,
}

/// Aligns to the selection bounds, or to the label (section) when one object is selected.
pub fn align(project: &mut Project, selection: &Selection, how: AlignTo) {
    let Some(mut frame) = bounds(project, selection) else {
        return;
    };
    if selection.len() == 1
        || selection.iter().all(|i| {
            project.elements[*i].group.is_some()
                && project.elements[*i].group == project.elements[*selection.first().unwrap()].group
        })
    {
        frame = GridCell {
            x: 0.,
            y: 0.,
            width: project.width,
            height: project.height,
        };
        if project.grid.count() > 1 {
            let e = &project.elements[*selection.first().unwrap()];
            let cell = project.grid.cell_at(
                project.width,
                project.height,
                e.x + e.width / 2.,
                e.y + e.height / 2.,
            );
            frame = project.grid.cell(project.width, project.height, cell);
        }
        // Move a single object or whole group as a block.
        let Some(b) = bounds(project, selection) else {
            return;
        };
        let (dx, dy) = match how {
            AlignTo::Left => (frame.x - b.x, 0.),
            AlignTo::HCenter => (frame.x + (frame.width - b.width) / 2. - b.x, 0.),
            AlignTo::Right => (frame.x + frame.width - b.width - b.x, 0.),
            AlignTo::Top => (0., frame.y - b.y),
            AlignTo::VCenter => (0., frame.y + (frame.height - b.height) / 2. - b.y),
            AlignTo::Bottom => (0., frame.y + frame.height - b.height - b.y),
        };
        for i in selection {
            let e = &mut project.elements[*i];
            if !e.locked {
                e.x += dx;
                e.y += dy;
            }
        }
        return;
    }
    for i in selection {
        let e = &mut project.elements[*i];
        if e.locked {
            continue;
        }
        match how {
            AlignTo::Left => e.x = frame.x,
            AlignTo::HCenter => e.x = frame.x + (frame.width - e.width) / 2.,
            AlignTo::Right => e.x = frame.x + frame.width - e.width,
            AlignTo::Top => e.y = frame.y,
            AlignTo::VCenter => e.y = frame.y + (frame.height - e.height) / 2.,
            AlignTo::Bottom => e.y = frame.y + frame.height - e.height,
        }
    }
}

/// Equal gaps between three or more objects.
pub fn distribute(project: &mut Project, selection: &Selection, horizontal: bool) {
    if selection.len() < 3 {
        return;
    }
    let Some(frame) = bounds(project, selection) else {
        return;
    };
    let mut order: Vec<usize> = selection.iter().copied().collect();
    let key = |e: &Element| if horizontal { e.x } else { e.y };
    order.sort_by(|a, b| key(&project.elements[*a]).total_cmp(&key(&project.elements[*b])));
    let size = |e: &Element| if horizontal { e.width } else { e.height };
    let occupied: f32 = order.iter().map(|i| size(&project.elements[*i])).sum();
    let extent = if horizontal {
        frame.width
    } else {
        frame.height
    };
    let gap = (extent - occupied) / (order.len() - 1) as f32;
    let mut cursor = if horizontal { frame.x } else { frame.y };
    for i in order {
        let e = &mut project.elements[i];
        if horizontal {
            e.x = cursor;
        } else {
            e.y = cursor;
        }
        cursor += size(e) + gap;
    }
}

/// Quarter-turn rotation of the selection about its centre.
pub fn rotate(project: &mut Project, selection: &Selection, clockwise: bool) {
    let Some(b) = bounds(project, selection) else {
        return;
    };
    let (cx, cy) = (b.x + b.width / 2., b.y + b.height / 2.);
    for i in selection {
        let e = &mut project.elements[*i];
        if e.locked {
            continue;
        }
        let (ex, ey) = (e.x + e.width / 2., e.y + e.height / 2.);
        let (nx, ny) = if clockwise {
            (cx - (ey - cy), cy + (ex - cx))
        } else {
            (cx + (ey - cy), cy - (ex - cx))
        };
        std::mem::swap(&mut e.width, &mut e.height);
        e.x = nx - e.width / 2.;
        e.y = ny - e.height / 2.;
        e.rotation = (e.rotation + if clockwise { 90 } else { 270 }) % 360;
    }
}

pub fn group(project: &mut Project, selection: &Selection) {
    let id = new_id();
    for i in selection {
        project.elements[*i].group = Some(id.clone());
    }
}

pub fn ungroup(project: &mut Project, selection: &Selection) {
    for i in selection {
        project.elements[*i].group = None;
    }
}

/// Removes the selection; returns how many objects went.
pub fn delete(project: &mut Project, selection: &Selection) -> usize {
    let mut removed = 0;
    for i in selection.iter().rev() {
        if *i < project.elements.len() {
            project.elements.remove(*i);
            removed += 1;
        }
    }
    removed
}

/// Copies elements with fresh group ids, offset by `offset` mm; returns the new indices.
pub fn insert_copies(project: &mut Project, elements: &[Element], offset: f32) -> Selection {
    let room = MAX_ELEMENTS.saturating_sub(project.elements.len());
    let suffix = new_id();
    let start = project.elements.len();
    for e in elements.iter().take(room) {
        let mut copy = e.clone();
        copy.x += offset;
        copy.y += offset;
        copy.native = None;
        copy.locked = false;
        if let Some(g) = &copy.group {
            copy.group = Some(format!("{g}-{suffix}"));
        }
        project.elements.push(copy);
    }
    (start..project.elements.len()).collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Order {
    Front,
    Forward,
    Backward,
    Back,
}

/// Restacks the selection; returns its new indices.
pub fn reorder(project: &mut Project, selection: &Selection, how: Order) -> Selection {
    let n = project.elements.len();
    let picked: Vec<usize> = selection.iter().copied().filter(|i| *i < n).collect();
    if picked.is_empty() {
        return Selection::new();
    }
    let mut tagged: Vec<(bool, Element)> = project
        .elements
        .drain(..)
        .enumerate()
        .map(|(i, e)| (picked.contains(&i), e))
        .collect();
    match how {
        Order::Front => tagged.sort_by_key(|(sel, _)| *sel),
        Order::Back => tagged.sort_by_key(|(sel, _)| !*sel),
        Order::Forward => {
            for i in (0..tagged.len().saturating_sub(1)).rev() {
                if tagged[i].0 && !tagged[i + 1].0 {
                    tagged.swap(i, i + 1);
                }
            }
        }
        Order::Backward => {
            for i in 1..tagged.len() {
                if tagged[i].0 && !tagged[i - 1].0 {
                    tagged.swap(i, i - 1);
                }
            }
        }
    }
    let mut out = Selection::new();
    for (i, (sel, e)) in tagged.into_iter().enumerate() {
        if sel {
            out.insert(i);
        }
        project.elements.push(e);
    }
    out
}

/// Moves one element to a new stacking position (layers panel drag).
pub fn move_to(project: &mut Project, from: usize, to: usize) {
    if from < project.elements.len() && to < project.elements.len() && from != to {
        let e = project.elements.remove(from);
        project.elements.insert(to, e);
    }
}

/// Default object for a tool, centred in the first label section.
pub fn new_element(project: &Project, kind: Kind, content: Option<String>) -> Element {
    let cell = project.grid.cell(project.width, project.height, 0);
    let (w, h, text): (f32, f32, &str) = match kind {
        Kind::Text => (cell.width * 0.6, 5., "Text"),
        Kind::Qr => (12., 12., "https://example.com"),
        Kind::Barcode => (cell.width * 0.6, 10., "123456789012"),
        Kind::Image | Kind::Logo => (14., 10., ""),
        Kind::Rectangle => (14., 8., ""),
        Kind::Line => (cell.width * 0.6, 0.6, ""),
        Kind::Table => (cell.width * 0.8, 12., "Item\tValue\nSize\tM"),
        Kind::Time => (cell.width * 0.5, 5., "%d.%m.%Y"),
        Kind::ArcText => (24., 12., "CURVED TEXT"),
    };
    let w = w.clamp(2., (cell.width - 2.).max(2.));
    let h = h.clamp(0.4, (cell.height - 1.).max(0.4));
    let mut e = Element::new(
        kind.clone(),
        content.unwrap_or_else(|| text.to_string()),
        cell.x + (cell.width - w) / 2.,
        cell.y + (cell.height - h) / 2.,
        w,
        h,
    );
    if kind == Kind::Barcode {
        e.human_readable = true;
        e.font_mm = 2.5;
    }
    if kind == Kind::Text || kind == Kind::Time {
        e.font_mm = (h * 0.62).clamp(1.5, 6.);
    }
    if kind == Kind::Line {
        e.stroke_mm = 0.4;
    }
    e
}

#[cfg(test)]
mod tests {
    use super::*;
    fn project(n: usize) -> Project {
        let mut p = Project::default();
        p.elements = (0..n)
            .map(|i| Element::new(Kind::Rectangle, "", i as f32 * 5., 0., 4., 4.))
            .collect();
        p
    }
    #[test]
    fn undo_groups_a_session_and_redo_restores() {
        let mut doc = Document::new(project(1));
        doc.edit().elements[0].x = 1.;
        doc.edit().elements[0].x = 2.;
        doc.end_session();
        doc.edit().elements[0].x = 3.;
        doc.end_session();
        assert!(doc.is_dirty());
        assert!(doc.undo());
        assert_eq!(doc.project.elements[0].x, 2.);
        assert!(doc.undo());
        assert_eq!(doc.project.elements[0].x, 0.);
        assert!(!doc.undo());
        assert!(doc.redo());
        assert_eq!(doc.project.elements[0].x, 2.);
    }
    #[test]
    fn reorder_moves_selection_and_reports_indices() {
        let mut p = project(4);
        let sel = reorder(&mut p, &Selection::from([0]), Order::Front);
        assert_eq!(sel, Selection::from([3]));
        assert_eq!(p.elements[3].x, 0.);
        let sel = reorder(&mut p, &Selection::from([3]), Order::Backward);
        assert_eq!(sel, Selection::from([2]));
        let sel = reorder(&mut p, &sel, Order::Back);
        assert_eq!(sel, Selection::from([0]));
    }
    #[test]
    fn groups_expand_and_rotation_turns_the_block() {
        let mut p = project(3);
        group(&mut p, &Selection::from([0, 1]));
        let mut sel = Selection::from([1]);
        expand_groups(&p, &mut sel);
        assert_eq!(sel, Selection::from([0, 1]));
        rotate(&mut p, &sel, true);
        assert_eq!(p.elements[0].rotation, 90);
        assert!((p.elements[0].x - p.elements[1].x).abs() < 0.01);
    }
    #[test]
    fn align_single_object_to_label_and_distribute() {
        let mut p = project(3);
        align(&mut p, &Selection::from([0]), AlignTo::Right);
        assert!((p.elements[0].x + 4. - p.width).abs() < 0.01);
        p.elements[2].x = 40.;
        distribute(&mut p, &Selection::from([0, 1, 2]), true);
        let gaps: Vec<f32> = {
            let mut xs: Vec<&Element> = p.elements.iter().collect();
            xs.sort_by(|a, b| a.x.total_cmp(&b.x));
            xs.windows(2)
                .map(|w| w[1].x - (w[0].x + w[0].width))
                .collect()
        };
        assert!((gaps[0] - gaps[1]).abs() < 0.01);
    }
}
