//! The design surface: cached per-object rendering, direct manipulation with smart
//! snapping, zoom/pan and rulers.
use super::document::{bounds, expand_groups, transform, Document, Selection};
use super::theme::{self, Palette};
use super::Action;
use crate::fonts::LabelFont;
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, CursorIcon, FontId, PointerButton, Pos2, Rect,
    Sense, Shape, Stroke, StrokeKind, TextureHandle, Vec2,
};
use crate::{
    model::{Element, GridCell, Kind, Project},
    render,
};
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

const RULER: f32 = 20.;
const HANDLE: f32 = 8.;

enum Cached {
    Ready {
        texture: TextureHandle,
        /// Offset and size in mm relative to the element's top-left corner.
        offset: Vec2,
        size: Vec2,
    },
    Failed(String),
    /// A code whose value is typed when printing: nothing is wrong with it.
    Asked,
}

#[derive(Clone, Copy, PartialEq)]
enum Handle {
    Move,
    Resize {
        left: Option<bool>,
        top: Option<bool>,
    },
}

enum DragKind {
    Edit(Handle),
    Marquee,
    Pan,
}

struct Drag {
    kind: DragKind,
    start: Pos2,
    before: GridCell,
    originals: Vec<(usize, Element)>,
    additive: bool,
    started_selection: Selection,
}

pub struct Canvas {
    /// Screen points per millimetre.
    pub zoom: f32,
    pub pan: Vec2,
    pub fit_pending: bool,
    /// Zoom and pan right after the last fit; while unchanged the view refits itself
    /// when the canvas changes size (tabs, panels, window).
    fitted: Option<(f32, Vec2)>,
    pub snap: bool,
    pub rulers: bool,
    pub hover_mm: Option<Pos2>,
    drag: Option<Drag>,
    guides: (Vec<f32>, Vec<f32>),
    cache: HashMap<u64, Cached>,
    keys: Vec<Option<u64>>,
    keys_for: (u64, usize, u32, i64),
    marquee: Option<Rect>,
    last_rect: Rect,
}

pub struct Output {
    pub actions: Vec<Action>,
    pub edit_content: Option<usize>,
}

fn element_key(e: &Element, content: &str, dpi: u32) -> u64 {
    let mut probe = e.clone();
    probe.x = 0.;
    probe.y = 0.;
    probe.native = None;
    probe.name.clear();
    probe.locked = false;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    serde_json::to_string(&probe)
        .unwrap_or_default()
        .hash(&mut h);
    content.hash(&mut h);
    dpi.hash(&mut h);
    h.finish()
}

fn handles(r: Rect) -> [(Pos2, Handle); 8] {
    use Handle::Resize as R;
    [
        (
            r.left_top(),
            R {
                left: Some(true),
                top: Some(true),
            },
        ),
        (
            r.center_top(),
            R {
                left: None,
                top: Some(true),
            },
        ),
        (
            r.right_top(),
            R {
                left: Some(false),
                top: Some(true),
            },
        ),
        (
            r.right_center(),
            R {
                left: Some(false),
                top: None,
            },
        ),
        (
            r.right_bottom(),
            R {
                left: Some(false),
                top: Some(false),
            },
        ),
        (
            r.center_bottom(),
            R {
                left: None,
                top: Some(false),
            },
        ),
        (
            r.left_bottom(),
            R {
                left: Some(true),
                top: Some(false),
            },
        ),
        (
            r.left_center(),
            R {
                left: Some(true),
                top: None,
            },
        ),
    ]
}

fn cursor_for(handle: Handle) -> CursorIcon {
    match handle {
        Handle::Move => CursorIcon::Move,
        Handle::Resize { left, top } => match (left, top) {
            (Some(l), Some(t)) if l == t => CursorIcon::ResizeNwSe,
            (Some(_), Some(_)) => CursorIcon::ResizeNeSw,
            (Some(_), None) => CursorIcon::ResizeHorizontal,
            _ => CursorIcon::ResizeVertical,
        },
    }
}

/// Nearest snap of any `anchors` to any `targets` within `threshold`.
fn best_snap(anchors: &[f32], targets: &[f32], threshold: f32) -> Option<(f32, f32)> {
    let mut best: Option<(f32, f32)> = None;
    for a in anchors {
        for t in targets {
            let d = t - a;
            if d.abs() <= threshold && best.is_none_or(|(bd, _)| d.abs() < bd.abs()) {
                best = Some((d, *t));
            }
        }
    }
    best
}

impl Canvas {
    pub fn new() -> Self {
        Self {
            zoom: 8.,
            pan: Vec2::ZERO,
            fit_pending: true,
            fitted: None,
            snap: true,
            rulers: true,
            hover_mm: None,
            drag: None,
            guides: (Vec::new(), Vec::new()),
            cache: HashMap::new(),
            keys: Vec::new(),
            keys_for: (0, usize::MAX, 0, 0),
            marquee: None,
            last_rect: Rect::NOTHING,
        }
    }

    /// Screen position of a point on the label, as last laid out.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn screen_pos(&self, p: &Project, mm: Pos2) -> Pos2 {
        self.origin(self.last_rect, p) + mm.to_vec2() * self.zoom
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    fn origin(&self, rect: Rect, p: &Project) -> Pos2 {
        rect.center() + self.pan - vec2(p.width, p.height) * self.zoom / 2.
    }

    pub fn fit(&mut self, rect: Rect, p: &Project) {
        // Leave room beside and below the label for record arrows and the counter.
        let navigation = p.data.as_ref().is_some_and(|d| d.count() > p.grid.count());
        let margin = if navigation {
            vec2(200., 140.)
        } else {
            Vec2::splat(96.)
        };
        let avail = rect.size() - margin;
        self.zoom = (avail.x / p.width).min(avail.y / p.height).clamp(0.5, 120.);
        self.pan = Vec2::ZERO;
        self.fitted = Some((self.zoom, self.pan));
    }

    pub fn zoom_by(&mut self, factor: f32, around: Option<Pos2>, p: &Project) {
        let rect = self.last_rect;
        let old = self.zoom;
        self.zoom = (self.zoom * factor).clamp(0.5, 120.);
        if let Some(at) = around.filter(|_| rect.is_positive()) {
            // Keep the point under the cursor fixed.
            let origin = self.origin(rect, p);
            let mm = (at - origin) / old;
            let new_origin = at - mm * self.zoom;
            let centered = rect.center() - vec2(p.width, p.height) * self.zoom / 2.;
            self.pan = new_origin - centered;
        }
    }

    /// Brings the label back to the middle without changing the zoom.
    pub fn centre(&mut self) {
        self.pan = Vec2::ZERO;
    }

    /// Fits an area of the label (mm) to the view.
    pub fn zoom_to(&mut self, area: Rect, p: &Project) {
        let rect = self.last_rect;
        if !rect.is_positive() || area.width() <= 0. || area.height() <= 0. {
            return;
        }
        let avail = rect.size() - Vec2::splat(120.);
        self.zoom = (avail.x / area.width())
            .min(avail.y / area.height())
            .clamp(0.5, 120.);
        // Put the area's centre in the middle of the view.
        self.pan = vec2(p.width, p.height) * self.zoom / 2. - area.center().to_vec2() * self.zoom;
    }

    /// Sets the zoom percentage, keeping the middle of the view still.
    pub fn set_percent(&mut self, percent: f32, p: &Project) {
        let factor = percent / self.zoom_percent();
        self.zoom_by(factor, Some(self.last_rect.center()), p);
    }

    pub fn zoom_percent(&self) -> f32 {
        // 100 % shows a label at its physical size on a 96 dpi display.
        self.zoom / (96. / 25.4) * 100.
    }

    #[cfg(test)]
    pub fn cached_keys(&self) -> Vec<Option<u64>> {
        self.keys.clone()
    }

    /// Recomputes per-element cache keys when the document, record or zoom changes.
    fn refresh_keys(&mut self, doc: &Document, row: usize, dpi: u32) {
        let minute = chrono::Local::now().timestamp() / 60;
        let has_time = doc.project.elements.iter().any(|e| e.kind == Kind::Time);
        let stamp = (doc.generation, row, dpi, if has_time { minute } else { 0 });
        if self.keys_for == stamp && self.keys.len() == doc.project.elements.len() {
            return;
        }
        self.keys_for = stamp;
        self.keys = doc
            .project
            .elements
            .iter()
            .map(|e| match render::resolved_content(&doc.project, e, row) {
                Ok(Some(content)) => Some(element_key(e, &content, dpi)),
                Ok(None) => None,
                Err(err) => {
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    err.hash(&mut h);
                    Some(h.finish() ^ 0xdead_beef)
                }
            })
            .collect();
    }

    fn ensure_textures(
        &mut self,
        ctx: &egui::Context,
        doc: &Document,
        row: usize,
        dpi: u32,
        font: &LabelFont,
    ) {
        let mut budget = std::time::Duration::from_millis(40);
        let started = std::time::Instant::now();
        let mut used = HashSet::new();
        for (i, key) in self.keys.clone().into_iter().enumerate() {
            let Some(key) = key else { continue };
            used.insert(key);
            if self.cache.contains_key(&key) {
                continue;
            }
            if started.elapsed() > budget {
                // Spread heavy renders across frames to keep input responsive.
                ctx.request_repaint();
                budget = std::time::Duration::ZERO;
                continue;
            }
            let e = &doc.project.elements[i];
            let result = render::resolved_content(&doc.project, e, row).and_then(|content| {
                let content = content.unwrap_or_default();
                render::draw_element(e, &content, dpi as f32, font)
            });
            let entry = match result {
                Ok(bitmap) => {
                    let image = egui::ColorImage::from_rgba_unmultiplied(
                        [
                            bitmap.image.width() as usize,
                            bitmap.image.height() as usize,
                        ],
                        bitmap.image.as_raw(),
                    );
                    let mm = 25.4 / dpi as f32;
                    Cached::Ready {
                        texture: ctx.load_texture(
                            format!("el-{key}"),
                            image,
                            egui::TextureOptions::LINEAR,
                        ),
                        offset: vec2(bitmap.x as f32, bitmap.y as f32) * mm,
                        size: vec2(bitmap.image.width() as f32, bitmap.image.height() as f32) * mm,
                    }
                }
                Err(_) if e.content.contains("{{ask:") && crate::data::asks(&doc.project).iter().any(|(_, default)| default.is_empty()) => Cached::Asked,
                Err(err) => Cached::Failed(err),
            };
            self.cache.insert(key, entry);
        }
        if self.cache.len() > used.len() + 64 {
            self.cache.retain(|k, _| used.contains(k));
        }
    }

    /// The visible element a click at `mm` means.
    fn hit(&self, p: &Project, mm: Pos2) -> Option<usize> {
        crate::model::hit(&p.elements, mm.x, mm.y, 3. / self.zoom)
    }

    fn snap_targets(&self, p: &Project, exclude: &Selection) -> (Vec<f32>, Vec<f32>) {
        let mut xs = vec![0., p.width / 2., p.width];
        let mut ys = vec![0., p.height / 2., p.height];
        if p.grid.count() > 1 {
            for i in 0..p.grid.count() {
                let c = p.grid.cell(p.width, p.height, i);
                xs.extend([c.x, c.x + c.width / 2., c.x + c.width]);
                ys.extend([c.y, c.y + c.height / 2., c.y + c.height]);
            }
        }
        for (i, e) in p.elements.iter().enumerate() {
            if exclude.contains(&i) || !e.visible {
                continue;
            }
            xs.extend([e.x, e.x + e.width / 2., e.x + e.width]);
            ys.extend([e.y, e.y + e.height / 2., e.y + e.height]);
        }
        (xs, ys)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        doc: &mut Document,
        selection: &mut Selection,
        row: usize,
        font: &LabelFont,
        errors: &mut Vec<String>,
    ) -> Output {
        let mut out = Output {
            actions: Vec::new(),
            edit_content: None,
        };
        let pal = theme::palette(ui.ctx());
        let (full, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let rect = if self.rulers {
            Rect::from_min_max(full.min + vec2(RULER, RULER), full.max)
        } else {
            full
        };
        let untouched = self.fitted == Some((self.zoom, self.pan));
        let resized =
            self.last_rect.is_positive() && (rect.size() - self.last_rect.size()).length() > 0.5;
        if self.fit_pending || !self.last_rect.is_positive() || (untouched && resized) {
            self.fit(rect, &doc.project);
            self.fit_pending = false;
        }
        self.last_rect = rect;
        let painter = ui.painter_at(full);
        painter.rect_filled(full, 0., pal.canvas);
        self.paint_dots(&painter, rect, pal);

        let ctx = ui.ctx().clone();
        let ppp = ctx.pixels_per_point();
        // Render at screen resolution, quantised so small zoom changes reuse textures.
        let exact_dpi = self.zoom * ppp * 25.4;
        let dpi = (2f32.powf((exact_dpi.log2() * 3.).round() / 3.)).clamp(72., 600.) as u32;
        self.refresh_keys(doc, row, dpi);
        self.ensure_textures(&ctx, doc, row, dpi, font);

        let p = &doc.project;
        let origin = self.origin(rect, p);
        let to_screen = |mm: Pos2| origin + mm.to_vec2() * self.zoom;
        let page = Rect::from_min_size(origin, vec2(p.width, p.height) * self.zoom);
        let radius = (p.corner_radius_mm * self.zoom).min(page.width().min(page.height()) / 2.);

        // Sheet with a soft shadow.
        for (grow, alpha) in [(6., 10u8), (3., 18), (1., 28)] {
            painter.rect_filled(
                page.translate(vec2(0., 2.)).expand(grow),
                CornerRadius::same((radius + grow).min(255.) as u8),
                Color32::from_black_alpha(alpha),
            );
        }
        painter.rect_filled(
            page,
            CornerRadius::same(radius.min(255.) as u8),
            Color32::WHITE,
        );

        // Record navigation beside the label (as in Weida): arrows and "n / total" below.
        let pages = p
            .data
            .as_ref()
            .map_or(1, |d| d.count().div_ceil(p.grid.count()).max(1));
        let hover_now = response.hover_pos();
        let mut nav_hit = None;
        if pages > 1 {
            let previous =
                Rect::from_center_size(pos2(page.left() - 34., page.center().y), Vec2::splat(44.));
            let next =
                Rect::from_center_size(pos2(page.right() + 34., page.center().y), Vec2::splat(44.));
            for (r, icon, enabled, action) in [
                (previous, "chevron-left", row > 0, Action::PreviousRecord),
                (next, "chevron-right", row + 1 < pages, Action::NextRecord),
            ] {
                let hovered = enabled && hover_now.is_some_and(|h| r.contains(h));
                if hovered {
                    painter.circle_filled(r.center(), 22., pal.accent_soft);
                    nav_hit = Some(action);
                }
                let color = if !enabled {
                    pal.muted.gamma_multiply(0.4)
                } else if hovered {
                    pal.accent
                } else {
                    pal.text
                };
                theme::icon_image(ui, icon, 30., color)
                    .paint_at(ui, Rect::from_center_size(r.center(), Vec2::splat(30.)));
            }
            painter.text(
                pos2(page.center().x, page.bottom() + 28.),
                Align2::CENTER_CENTER,
                format!("{}  /  {pages}", row + 1),
                FontId::proportional(20.),
                pal.text,
            );
        }

        if p.grid.count() > 1 && p.grid.show_guides {
            for i in 0..p.grid.count() {
                let c = p.grid.cell(p.width, p.height, i);
                let r = Rect::from_min_size(
                    to_screen(pos2(c.x, c.y)),
                    vec2(c.width, c.height) * self.zoom,
                );
                dashed_rect(&painter, r, Stroke::new(1.0_f32, pal.section_guide));
            }
        }

        // Objects in stacking order.
        let hover = response.hover_pos();
        let mut hovered_error = None;
        for (i, e) in p.elements.iter().enumerate() {
            if !e.visible {
                continue;
            }
            let Some(Some(key)) = self.keys.get(i) else {
                continue;
            };
            let base = to_screen(pos2(e.x, e.y));
            let r = Rect::from_min_size(base, vec2(e.width, e.height) * self.zoom);
            match self.cache.get(key) {
                Some(Cached::Ready {
                    texture,
                    offset,
                    size,
                }) => {
                    let image = Rect::from_min_size(base + *offset * self.zoom, *size * self.zoom);
                    let tint = if e.printable {
                        Color32::WHITE
                    } else {
                        Color32::from_white_alpha(110)
                    };
                    painter.image(
                        texture.id(),
                        image,
                        Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                        tint,
                    );
                    if !e.printable {
                        dashed_rect(&painter, r, Stroke::new(1.0_f32, pal.muted));
                    }
                }
                Some(Cached::Asked) => {
                    painter.rect_filled(r, 2., pal.raised);
                    painter.rect_stroke(r, 2., Stroke::new(1.0_f32, pal.muted), StrokeKind::Inside);
                    if r.width() > 90. && r.height() > 14. {
                        painter.with_clip_rect(r.intersect(painter.clip_rect())).text(r.center(), Align2::CENTER_CENTER, "Typed when you print", FontId::proportional(12.), pal.muted);
                    }
                }
                Some(Cached::Failed(err)) => {
                    painter.rect_filled(r, 2., pal.danger.gamma_multiply(0.12));
                    painter.rect_stroke(
                        r,
                        2.,
                        Stroke::new(1.0_f32, pal.danger),
                        StrokeKind::Inside,
                    );
                    if r.width() > 18. && r.height() > 18. {
                        painter.text(
                            r.center(),
                            Align2::CENTER_CENTER,
                            "!",
                            FontId::proportional(14.),
                            pal.danger,
                        );
                    }
                    if hover.is_some_and(|h| r.contains(h)) {
                        hovered_error = Some(err.clone());
                    }
                    if !errors.contains(err) {
                        errors.push(err.clone());
                    }
                }
                None => {
                    painter.rect_filled(r, 2., pal.canvas_dot.gamma_multiply(0.4));
                }
            }
        }

        let pointer = ctx.input(|i| i.pointer.clone());
        let modifiers = ctx.input(|i| i.modifiers);
        let space = ctx.input(|i| i.key_down(egui::Key::Space)) && !ctx.wants_keyboard_input();
        let pos = pointer.hover_pos();
        self.hover_mm = pos
            .filter(|p| rect.contains(*p))
            .map(|s| ((s - origin) / self.zoom).to_pos2());

        // Selection overlay.
        let sel_bounds = bounds(p, selection).map(|b| {
            Rect::from_min_size(
                to_screen(pos2(b.x, b.y)),
                vec2(b.width, b.height) * self.zoom,
            )
        });
        let any_locked = selection
            .iter()
            .any(|i| p.elements.get(*i).is_some_and(|e| e.locked));

        // Hover outline.
        if self.drag.is_none() {
            if let Some(i) = self.hover_mm.and_then(|mm| self.hit(p, mm)) {
                if !selection.contains(&i) {
                    let e = &p.elements[i];
                    let r = Rect::from_min_size(
                        to_screen(pos2(e.x, e.y)),
                        vec2(e.width, e.height) * self.zoom,
                    );
                    painter.rect_stroke(
                        r,
                        1.,
                        Stroke::new(1.0_f32, pal.accent.gamma_multiply(0.7)),
                        StrokeKind::Outside,
                    );
                }
            }
        }
        for i in selection.iter() {
            if let Some(e) = p.elements.get(*i) {
                let r = Rect::from_min_size(
                    to_screen(pos2(e.x, e.y)),
                    vec2(e.width, e.height) * self.zoom,
                );
                painter.rect_stroke(
                    r,
                    0.,
                    Stroke::new(1.0_f32, pal.accent.gamma_multiply(0.55)),
                    StrokeKind::Outside,
                );
            }
        }
        let mut hovered_handle = None;
        if let Some(b) = sel_bounds {
            painter.rect_stroke(b, 0., Stroke::new(1.5_f32, pal.accent), StrokeKind::Outside);
            if any_locked {
                let at = b.right_top() + vec2(4., -4.);
                ui.put(
                    Rect::from_center_size(at + vec2(7., 0.), Vec2::splat(14.)),
                    theme::icon_image(ui, "lock", 12., pal.accent),
                );
            } else {
                for (at, h) in handles(b) {
                    let hr = Rect::from_center_size(at, Vec2::splat(HANDLE));
                    painter.rect_filled(hr, 2., Color32::WHITE);
                    painter.rect_stroke(
                        hr,
                        2.,
                        Stroke::new(1.5_f32, pal.accent),
                        StrokeKind::Inside,
                    );
                    if pos.is_some_and(|p| hr.expand(3.).contains(p)) {
                        hovered_handle = Some(h);
                    }
                }
            }
        }

        // ---- Interaction -------------------------------------------------------------
        let in_canvas = pos.is_some_and(|p| rect.contains(p)) && response.hovered();
        if in_canvas {
            let scroll = ctx.input(|i| i.smooth_scroll_delta);
            let pinch = ctx.input(|i| i.zoom_delta());
            if modifiers.ctrl && scroll.y != 0. {
                self.zoom_by((scroll.y / 400.).exp(), pos, p);
            } else if pinch != 1. {
                self.zoom_by(pinch, pos, p);
            } else if scroll != Vec2::ZERO {
                // egui already turns Shift+wheel into horizontal scrolling.
                self.pan += scroll;
            }
        }

        let press = in_canvas && pointer.any_pressed();
        if press
            && (pointer.button_pressed(PointerButton::Middle)
                || (space && pointer.primary_pressed()))
        {
            self.drag = Some(Drag {
                kind: DragKind::Pan,
                start: pos.unwrap(),
                before: GridCell {
                    x: 0.,
                    y: 0.,
                    width: 0.,
                    height: 0.,
                },
                originals: Vec::new(),
                additive: false,
                started_selection: Selection::new(),
            });
        } else if let (true, Some(action)) = (press && pointer.primary_pressed(), nav_hit.clone()) {
            out.actions.push(action);
        } else if press && pointer.primary_pressed() {
            let at = pos.unwrap();
            let mm = ((at - origin) / self.zoom).to_pos2();
            let additive = modifiers.shift || modifiers.ctrl || modifiers.command;
            let kind = if let (Some(h), false) = (hovered_handle, additive) {
                Some(DragKind::Edit(h))
            } else if let Some(i) = self.hit(p, mm) {
                let mut members = Selection::from([i]);
                if !modifiers.alt {
                    expand_groups(p, &mut members);
                }
                if additive {
                    if members.is_subset(selection) {
                        for m in &members {
                            selection.remove(m);
                        }
                    } else {
                        selection.extend(members);
                    }
                    None
                } else {
                    if !selection.contains(&i) {
                        *selection = members;
                    }
                    Some(DragKind::Edit(Handle::Move))
                }
            } else {
                if !additive {
                    selection.clear();
                }
                Some(DragKind::Marquee)
            };
            if let Some(kind) = kind {
                let before = bounds(p, selection).unwrap_or(GridCell {
                    x: mm.x,
                    y: mm.y,
                    width: 0.,
                    height: 0.,
                });
                self.drag = Some(Drag {
                    kind,
                    start: at,
                    before,
                    originals: selection
                        .iter()
                        .map(|i| (*i, p.elements[*i].clone()))
                        .collect(),
                    additive,
                    started_selection: selection.clone(),
                });
            }
        }

        if response.double_clicked() {
            if let Some(i) = self.hover_mm.and_then(|mm| self.hit(p, mm)) {
                *selection = Selection::from([i]);
                out.edit_content = Some(i);
            }
        }
        if response.secondary_clicked() {
            if let Some(i) = self.hover_mm.and_then(|mm| self.hit(&doc.project, mm)) {
                if !selection.contains(&i) {
                    let mut members = Selection::from([i]);
                    expand_groups(&doc.project, &mut members);
                    *selection = members;
                }
            }
        }

        self.guides = (Vec::new(), Vec::new());
        self.marquee = None;
        let mut released = false;
        if let (Some(drag), Some(at)) = (self.drag.as_ref(), pos) {
            let delta_screen = at - drag.start;
            let moved = delta_screen.length() > 2.;
            match drag.kind {
                DragKind::Pan => {
                    self.pan += pointer.delta();
                    ctx.set_cursor_icon(CursorIcon::Grabbing);
                }
                DragKind::Marquee => {
                    if moved {
                        let r = Rect::from_two_pos(drag.start, at);
                        self.marquee = Some(r);
                        let a = ((r.min - origin) / self.zoom).to_pos2();
                        let b = ((r.max - origin) / self.zoom).to_pos2();
                        let area = Rect::from_min_max(a, b);
                        let mut picked = if drag.additive {
                            drag.started_selection.clone()
                        } else {
                            Selection::new()
                        };
                        for (i, e) in doc.project.elements.iter().enumerate() {
                            let er = Rect::from_min_size(pos2(e.x, e.y), vec2(e.width, e.height));
                            if e.visible && area.intersects(er) {
                                picked.insert(i);
                            }
                        }
                        expand_groups(&doc.project, &mut picked);
                        *selection = picked;
                    }
                }
                DragKind::Edit(handle) if moved && !any_locked && !drag.originals.is_empty() => {
                    let mm_delta = delta_screen / self.zoom;
                    let threshold = 6. / self.zoom;
                    let snapping = self.snap && !modifiers.alt;
                    let (tx, ty) = self.snap_targets(&doc.project, selection);
                    let b = drag.before;
                    let mut after = b;
                    match handle {
                        Handle::Move => {
                            let mut d = mm_delta;
                            if modifiers.shift {
                                if d.x.abs() > d.y.abs() {
                                    d.y = 0.
                                } else {
                                    d.x = 0.
                                }
                            }
                            after.x = b.x + d.x;
                            after.y = b.y + d.y;
                            if snapping {
                                if let Some((dx, gx)) = best_snap(
                                    &[after.x, after.x + after.width / 2., after.x + after.width],
                                    &tx,
                                    threshold,
                                ) {
                                    after.x += dx;
                                    self.guides.0.push(gx);
                                }
                                if let Some((dy, gy)) = best_snap(
                                    &[after.y, after.y + after.height / 2., after.y + after.height],
                                    &ty,
                                    threshold,
                                ) {
                                    after.y += dy;
                                    self.guides.1.push(gy);
                                }
                            }
                            ctx.set_cursor_icon(CursorIcon::Grabbing);
                        }
                        Handle::Resize { left, top } => {
                            let (mut l, mut t, mut r, mut btm) =
                                (b.x, b.y, b.x + b.width, b.y + b.height);
                            match left {
                                Some(true) => l += mm_delta.x,
                                Some(false) => r += mm_delta.x,
                                None => {}
                            }
                            match top {
                                Some(true) => t += mm_delta.y,
                                Some(false) => btm += mm_delta.y,
                                None => {}
                            }
                            if snapping {
                                let edge_x = match left {
                                    Some(true) => Some(l),
                                    Some(false) => Some(r),
                                    None => None,
                                };
                                if let Some(x) = edge_x {
                                    if let Some((dx, gx)) = best_snap(&[x], &tx, threshold) {
                                        if left == Some(true) {
                                            l += dx
                                        } else {
                                            r += dx
                                        }
                                        self.guides.0.push(gx);
                                    }
                                }
                                let edge_y = match top {
                                    Some(true) => Some(t),
                                    Some(false) => Some(btm),
                                    None => None,
                                };
                                if let Some(y) = edge_y {
                                    if let Some((dy, gy)) = best_snap(&[y], &ty, threshold) {
                                        if top == Some(true) {
                                            t += dy
                                        } else {
                                            btm += dy
                                        }
                                        self.guides.1.push(gy);
                                    }
                                }
                            }
                            let min = 0.5;
                            if r - l < min {
                                if left == Some(true) {
                                    l = r - min
                                } else {
                                    r = l + min
                                }
                            }
                            if btm - t < min {
                                if top == Some(true) {
                                    t = btm - min
                                } else {
                                    btm = t + min
                                }
                            }
                            let square =
                                drag.originals.len() == 1 && drag.originals[0].1.kind == Kind::Qr;
                            if (modifiers.shift || square)
                                && left.is_some()
                                && top.is_some()
                                && b.width > 0.
                                && b.height > 0.
                            {
                                let ratio = b.width / b.height;
                                let (w, h) = (r - l, btm - t);
                                let (w, h) = if w / h > ratio {
                                    (h * ratio, h)
                                } else {
                                    (w, w / ratio)
                                };
                                if left == Some(true) {
                                    l = r - w
                                } else {
                                    r = l + w
                                }
                                if top == Some(true) {
                                    t = btm - h
                                } else {
                                    btm = t + h
                                }
                            }
                            after = GridCell {
                                x: l,
                                y: t,
                                width: r - l,
                                height: btm - t,
                            };
                            ctx.set_cursor_icon(cursor_for(handle));
                        }
                    }
                    let originals = drag.originals.clone();
                    transform(doc.edit(), &originals, b, after);
                }
                _ => {}
            }
            if !pointer.any_down() {
                released = true;
            }
        } else if self.drag.is_some() && !pointer.any_down() {
            released = true;
        }
        if released {
            self.drag = None;
            doc.end_session();
        }

        if self.drag.is_none() && in_canvas {
            if space {
                ctx.set_cursor_icon(CursorIcon::Grab);
            } else if let Some(h) = hovered_handle {
                ctx.set_cursor_icon(cursor_for(h));
            } else if let Some(i) = self.hover_mm.and_then(|mm| self.hit(&doc.project, mm)) {
                if !doc.project.elements[i].locked {
                    ctx.set_cursor_icon(CursorIcon::Move);
                }
            }
        }

        // Guides, marquee, rulers.
        let p = &doc.project;
        let origin = self.origin(rect, p);
        for gx in &self.guides.0 {
            let x = origin.x + gx * self.zoom;
            painter.line_segment(
                [pos2(x, rect.top()), pos2(x, rect.bottom())],
                Stroke::new(1.0_f32, pal.guide),
            );
        }
        for gy in &self.guides.1 {
            let y = origin.y + gy * self.zoom;
            painter.line_segment(
                [pos2(rect.left(), y), pos2(rect.right(), y)],
                Stroke::new(1.0_f32, pal.guide),
            );
        }
        if let Some(m) = self.marquee {
            painter.rect_filled(m, 0., pal.accent.gamma_multiply(0.08));
            painter.rect_stroke(m, 0., Stroke::new(1.0_f32, pal.accent), StrokeKind::Inside);
        }
        if self.rulers {
            self.paint_rulers(&painter, full, rect, origin, p, selection, pal);
        }
        self.navigator(ui, rect, origin, p, selection, pal);
        if let Some(err) = hovered_error {
            egui::show_tooltip_at_pointer(
                &ctx,
                egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("canvas-tip")),
                egui::Id::new("canvas-error"),
                |ui| {
                    ui.colored_label(pal.danger, err);
                },
            );
        }

        let actions = &mut out.actions;
        let has_sel = !selection.is_empty();
        let grouped = selection.iter().any(|i| doc.project.elements.get(*i).is_some_and(|e| e.group.is_some()));
        response.context_menu(|ui| {
            ui.set_min_width(240.);
            ui.spacing_mut().item_spacing.y = 2.;
            let mut item = |ui: &mut egui::Ui,
                            icon: &str,
                            text: &str,
                            keys: &str,
                            enabled: bool,
                            action: Action| {
                let r = theme::menu_item(ui, icon, text, keys, enabled);
                if r.clicked() {
                    actions.push(action);
                    ui.close_menu();
                }
            };
            item(ui, "copy", "Copy", "Ctrl+C", has_sel, Action::Copy);
            item(ui, "scissors", "Cut", "Ctrl+X", has_sel, Action::Cut);
            item(ui, "clipboard", "Paste", "Ctrl+V", true, Action::Paste);
            item(
                ui,
                "copy",
                "Duplicate",
                "Ctrl+D",
                has_sel,
                Action::Duplicate,
            );
            ui.separator();
            item(
                ui,
                "bring-front",
                "Bring to front",
                "Ctrl+Shift+]",
                has_sel,
                Action::Order(super::document::Order::Front),
            );
            item(
                ui,
                "bring-front",
                "Bring forward",
                "Ctrl+]",
                has_sel,
                Action::Order(super::document::Order::Forward),
            );
            item(
                ui,
                "send-back",
                "Send backward",
                "Ctrl+[",
                has_sel,
                Action::Order(super::document::Order::Backward),
            );
            item(
                ui,
                "send-back",
                "Send to back",
                "Ctrl+Shift+[",
                has_sel,
                Action::Order(super::document::Order::Back),
            );
            ui.separator();
            item(
                ui,
                "group",
                "Group",
                "Ctrl+G",
                selection.len() > 1,
                Action::Group,
            );
            item(
                ui,
                "ungroup",
                "Ungroup",
                "Ctrl+Shift+G",
                grouped,
                Action::Ungroup,
            );
            item(
                ui,
                "rotate-cw",
                "Rotate 90° right",
                "Ctrl+R",
                has_sel,
                Action::Rotate(true),
            );
            item(
                ui,
                "lock",
                if any_locked { "Unlock" } else { "Lock" },
                "Ctrl+L",
                has_sel,
                Action::ToggleLock,
            );
            ui.separator();
            item(ui, "trash", "Delete", "Del", has_sel, Action::Delete);
        });
        out
    }

    fn paint_dots(&self, painter: &egui::Painter, rect: Rect, pal: Palette) {
        let step = 24.;
        let mut y = rect.top() + (self.pan.y.rem_euclid(step));
        let mut shapes = Vec::new();
        while y < rect.bottom() {
            let mut x = rect.left() + (self.pan.x.rem_euclid(step));
            while x < rect.right() {
                shapes.push(Shape::circle_filled(pos2(x, y), 1., pal.canvas_dot));
                x += step;
            }
            y += step;
        }
        painter.extend(shapes);
    }

    #[allow(clippy::too_many_arguments)]
    /// View controls in the canvas corner, and a way back when the label is out of view.
    fn navigator(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        origin: Pos2,
        p: &Project,
        selection: &Selection,
        pal: Palette,
    ) {
        let label = Rect::from_min_size(origin, vec2(p.width, p.height) * self.zoom);
        let visible = label.intersect(rect);
        let lost = !visible.is_positive() || visible.area() < label.area().min(rect.area()) * 0.05;
        let (w, h) = (34., 34.);
        let tools = 6.;
        let bar = Rect::from_min_size(
            rect.right_bottom() - vec2(w + 12., h * tools + 12.),
            vec2(w, h * tools),
        );
        ui.painter()
            .rect_filled(bar.expand(3.), CornerRadius::same(10), pal.panel);
        ui.painter().rect_stroke(
            bar.expand(3.),
            CornerRadius::same(10),
            Stroke::new(1.0_f32, pal.border),
            StrokeKind::Inside,
        );
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(bar)
                .layout(egui::Layout::top_down(egui::Align::Center)),
        );
        child.spacing_mut().item_spacing.y = 0.;
        if theme::icon_button(&mut child, "zoom-in", "Zoom in").clicked() {
            self.zoom_by(1.25, Some(rect.center()), p);
        }
        if theme::icon_button(&mut child, "zoom-out", "Zoom out").clicked() {
            self.zoom_by(0.8, Some(rect.center()), p);
        }
        if theme::icon_button(&mut child, "fit", "Fit the whole label in view (Ctrl+0)").clicked() {
            self.fit(rect, p);
        }
        if theme::icon_button(&mut child, "locate", "Centre the label, keeping the zoom").clicked()
        {
            self.centre();
        }
        let selected = bounds(p, selection);
        let tip = if selected.is_some() {
            "Zoom to the selected objects"
        } else {
            "Zoom to selection (select objects first)"
        };
        let zoom_sel = child
            .add_enabled_ui(selected.is_some(), |ui| theme::icon_button(ui, "scan", tip))
            .inner;
        if zoom_sel.clicked() {
            if let Some(b) = selected {
                self.zoom_to(
                    Rect::from_min_size(pos2(b.x, b.y), vec2(b.width, b.height)),
                    p,
                );
            }
        }
        let hundred = child.add_sized(
            [w, h],
            egui::Button::new(egui::RichText::new("1:1").size(11.)).frame(false),
        );
        if hundred.on_hover_text("Actual size (100%)").clicked() {
            self.set_percent(100., p);
        }
        if lost {
            // The label scrolled or zoomed out of sight: offer the way back.
            let pill =
                Rect::from_center_size(pos2(rect.center().x, rect.bottom() - 34.), vec2(170., 34.));
            let mut back = ui.new_child(egui::UiBuilder::new().max_rect(pill));
            if theme::primary_button(&mut back, Some("locate"), "Back to label")
                .on_hover_text("The label is out of view: fit it back on screen")
                .clicked()
            {
                self.fit(rect, p);
            }
        }
    }

    fn paint_rulers(
        &self,
        painter: &egui::Painter,
        full: Rect,
        rect: Rect,
        origin: Pos2,
        p: &Project,
        selection: &Selection,
        pal: Palette,
    ) {
        let top = Rect::from_min_max(
            pos2(rect.left(), full.top()),
            pos2(full.right(), rect.top()),
        );
        let left = Rect::from_min_max(
            pos2(full.left(), rect.top()),
            pos2(rect.left(), full.bottom()),
        );
        painter.rect_filled(top, 0., pal.panel);
        painter.rect_filled(left, 0., pal.panel);
        painter.rect_filled(Rect::from_min_max(full.min, rect.min), 0., pal.panel);
        painter.line_segment(
            [top.left_bottom(), top.right_bottom()],
            Stroke::new(1.0_f32, pal.border),
        );
        painter.line_segment(
            [left.right_top(), left.right_bottom()],
            Stroke::new(1.0_f32, pal.border),
        );
        // Selection extent band.
        if let Some(b) = bounds(p, selection) {
            let x0 = origin.x + b.x * self.zoom;
            let x1 = origin.x + (b.x + b.width) * self.zoom;
            painter.rect_filled(
                Rect::from_min_max(
                    pos2(x0.max(top.left()), top.top()),
                    pos2(x1.min(top.right()), top.bottom()),
                ),
                0.,
                pal.accent_soft,
            );
            let y0 = origin.y + b.y * self.zoom;
            let y1 = origin.y + (b.y + b.height) * self.zoom;
            painter.rect_filled(
                Rect::from_min_max(
                    pos2(left.left(), y0.max(left.top())),
                    pos2(left.right(), y1.min(left.bottom())),
                ),
                0.,
                pal.accent_soft,
            );
        }
        // Numbers every `major` mm, ticks every `minor`; in inches at halves and eighths.
        let inch = crate::units::inches();
        let steps: &[f32] = if inch { &[3.175, 6.35, 12.7, 25.4, 50.8, 127., 254.] } else { &[1., 2., 5., 10., 20., 50., 100., 200.] };
        let major = steps.iter().copied().find(|m| m * self.zoom >= 48.).unwrap_or(if inch { 635. } else { 500. });
        let minor = if inch {
            major / if major > 25.4 { 10. } else { 4. }
        } else if major >= 10. {
            major / 10.
        } else {
            major / 5.
        };
        let font = FontId::proportional(10.);
        let start = ((top.left() - origin.x) / self.zoom / minor).floor() as i64;
        let end = ((top.right() - origin.x) / self.zoom / minor).ceil() as i64;
        for k in start..=end {
            let mm = k as f32 * minor;
            let x = origin.x + mm * self.zoom;
            let is_major =
                (mm / major).fract().abs() < 1e-4 || (mm / major).fract().abs() > 1. - 1e-4;
            let len = if is_major { 10. } else { 4. };
            painter.line_segment(
                [pos2(x, top.bottom() - len), pos2(x, top.bottom())],
                Stroke::new(1.0_f32, pal.muted.gamma_multiply(0.6)),
            );
            if is_major {
                painter.text(
                    pos2(x + 3., top.top() + 2.),
                    Align2::LEFT_TOP,
                    crate::units::number(mm),
                    font.clone(),
                    pal.muted,
                );
            }
        }
        let start = ((left.top() - origin.y) / self.zoom / minor).floor() as i64;
        let end = ((left.bottom() - origin.y) / self.zoom / minor).ceil() as i64;
        for k in start..=end {
            let mm = k as f32 * minor;
            let y = origin.y + mm * self.zoom;
            let is_major =
                (mm / major).fract().abs() < 1e-4 || (mm / major).fract().abs() > 1. - 1e-4;
            let len = if is_major { 10. } else { 4. };
            painter.line_segment(
                [pos2(left.right() - len, y), pos2(left.right(), y)],
                Stroke::new(1.0_f32, pal.muted.gamma_multiply(0.6)),
            );
            if is_major {
                let galley =
                    painter.layout_no_wrap(crate::units::number(mm), font.clone(), pal.muted);
                painter.add(
                    egui::epaint::TextShape::new(
                        pos2(left.left() + 2., y + 3. + galley.size().x),
                        galley,
                        pal.muted,
                    )
                    .with_angle(-std::f32::consts::FRAC_PI_2),
                );
            }
        }
        if let Some(h) = self.hover_mm {
            let x = origin.x + h.x * self.zoom;
            let y = origin.y + h.y * self.zoom;
            painter.line_segment(
                [pos2(x, top.top()), pos2(x, top.bottom())],
                Stroke::new(1.0_f32, pal.accent),
            );
            painter.line_segment(
                [pos2(left.left(), y), pos2(left.right(), y)],
                Stroke::new(1.0_f32, pal.accent),
            );
        }
    }
}

fn dashed_rect(painter: &egui::Painter, r: Rect, stroke: Stroke) {
    for (a, b) in [
        (r.left_top(), r.right_top()),
        (r.right_top(), r.right_bottom()),
        (r.right_bottom(), r.left_bottom()),
        (r.left_bottom(), r.left_top()),
    ] {
        painter.extend(Shape::dashed_line(&[a, b], stroke, 5., 4.));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snapping_prefers_the_nearest_target() {
        assert_eq!(
            best_snap(&[10.2, 15.], &[0., 10., 15.1], 0.5).map(|s| s.1),
            Some(15.1)
        );
        let (d, t) = best_snap(&[10.2], &[0., 10.], 0.5).unwrap();
        assert!((d + 0.2).abs() < 1e-5 && t == 10.);
        assert!(best_snap(&[10.2], &[0., 20.], 0.5).is_none());
    }
    #[test]
    fn cache_key_ignores_position_but_not_content() {
        let a = Element::new(Kind::Text, "A", 1., 1., 5., 5.);
        let mut b = a.clone();
        b.x = 30.;
        assert_eq!(element_key(&a, "A", 300), element_key(&b, "A", 300));
        assert_ne!(element_key(&a, "A", 300), element_key(&a, "B", 300));
        b.font_mm = 4.;
        assert_ne!(element_key(&a, "A", 300), element_key(&b, "A", 300));
    }
}
