//! Visual design: palette, typography, icons and small shared widgets.
use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, ImageSource, Margin, RichText, Stroke,
    TextStyle, Vec2,
};

#[derive(Clone, Copy)]
pub struct Palette {
    pub panel: Color32,
    pub raised: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    /// Behind white text: the main buttons.
    pub accent_fill: Color32,
    pub accent_soft: Color32,
    pub on_accent: Color32,
    pub canvas: Color32,
    pub canvas_dot: Color32,
    pub guide: Color32,
    pub danger: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub section_guide: Color32,
}

pub const LIGHT: Palette = Palette {
    panel: Color32::from_rgb(255, 255, 255),
    raised: Color32::from_rgb(247, 248, 250),
    border: Color32::from_rgb(226, 229, 234),
    text: Color32::from_rgb(28, 33, 41),
    muted: Color32::from_rgb(94, 102, 114),
    accent: Color32::from_rgb(37, 94, 219),
    accent_fill: Color32::from_rgb(37, 94, 219),
    accent_soft: Color32::from_rgb(228, 236, 253),
    on_accent: Color32::WHITE,
    canvas: Color32::from_rgb(232, 234, 238),
    canvas_dot: Color32::from_rgb(208, 212, 219),
    guide: Color32::from_rgb(232, 54, 143),
    danger: Color32::from_rgb(196, 38, 38),
    success: Color32::from_rgb(16, 115, 68),
    warning: Color32::from_rgb(148, 88, 0),
    section_guide: Color32::from_rgb(120, 170, 255),
};

pub const DARK: Palette = Palette {
    panel: Color32::from_rgb(33, 36, 41),
    raised: Color32::from_rgb(41, 45, 51),
    border: Color32::from_rgb(52, 57, 65),
    text: Color32::from_rgb(230, 233, 237),
    muted: Color32::from_rgb(156, 163, 173),
    accent: Color32::from_rgb(120, 162, 255),
    accent_fill: Color32::from_rgb(58, 104, 226),
    accent_soft: Color32::from_rgb(38, 52, 82),
    on_accent: Color32::WHITE,
    canvas: Color32::from_rgb(19, 21, 24),
    canvas_dot: Color32::from_rgb(44, 48, 55),
    guide: Color32::from_rgb(255, 92, 170),
    danger: Color32::from_rgb(255, 122, 122),
    success: Color32::from_rgb(76, 200, 132),
    warning: Color32::from_rgb(240, 172, 60),
    section_guide: Color32::from_rgb(90, 140, 230),
};

pub fn palette(ctx: &egui::Context) -> Palette {
    if ctx.style().visuals.dark_mode {
        DARK
    } else {
        LIGHT
    }
}

/// The interface fonts. `lent` have letters the usual ones lack (Hindi, Arabic, Chinese…): a
/// name or a value typed in them can then be read, although only the label joins them up.
pub fn install_fonts(ctx: &egui::Context, lent: &[crate::fonts::LabelFont]) {
    let mut fonts = egui::FontDefinitions::default();
    let windows = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
    let dir = std::path::PathBuf::from(windows).join("Fonts");
    for (name, file) in [("ui", "SegUIVar.ttf"), ("ui", "segoeui.ttf")] {
        if fonts.font_data.contains_key(name) {
            break;
        }
        if let Ok(bytes) = std::fs::read(dir.join(file)) {
            fonts
                .font_data
                .insert(name.into(), egui::FontData::from_owned(bytes).into());
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, name.into());
        }
    }
    for (i, font) in lent.iter().enumerate() {
        let (data, index) = font.file();
        let name = format!("lent-{i}");
        fonts.font_data.insert(name.clone(), egui::FontData { index, ..egui::FontData::from_static(data) }.into());
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts.families.entry(family).or_default().push(name.clone());
        }
    }
    if let Ok(bytes) = std::fs::read(dir.join("seguisb.ttf")) {
        fonts
            .font_data
            .insert("ui-strong".into(), egui::FontData::from_owned(bytes).into());
        let mut family = vec!["ui-strong".to_string()];
        family.extend(fonts.families[&FontFamily::Proportional].iter().cloned());
        fonts
            .families
            .insert(FontFamily::Name("strong".into()), family);
    } else {
        let family = fonts.families[&FontFamily::Proportional].clone();
        fonts
            .families
            .insert(FontFamily::Name("strong".into()), family);
    }
    ctx.set_fonts(fonts);
}

/// Which letters the interface has fonts for by now.
#[derive(Default)]
pub struct Letters {
    known: std::collections::HashSet<char>,
    lent: Vec<crate::fonts::LabelFont>,
}

impl Letters {
    /// Fetches a font for letters in `texts` seen for the first time.
    pub fn look<'a>(&mut self, ctx: &egui::Context, texts: impl Iterator<Item = &'a str>) {
        use ab_glyph::Font;
        let before = self.lent.len();
        // Latin, Greek and Cyrillic are in every interface font.
        for c in texts.flat_map(str::chars).filter(|c| *c as u32 >= 0x0530) {
            if !self.known.insert(c) || self.lent.len() >= 12 || self.lent.iter().any(|f| f.glyph_id(c).0 != 0) {
                continue;
            }
            self.lent.extend(crate::fonts::with_letter(c, false, false));
        }
        if self.lent.len() > before {
            install_fonts(ctx, &self.lent);
        }
    }
}

pub fn apply(ctx: &egui::Context, dark: bool) {
    let p = if dark { DARK } else { LIGHT };
    let mut v = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.panel_fill = p.panel;
    v.window_fill = p.panel;
    v.extreme_bg_color = p.raised;
    v.faint_bg_color = p.raised;
    v.window_stroke = Stroke::new(1.0_f32, p.border);
    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(10);
    v.window_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 110 } else { 38 }),
    };
    v.popup_shadow = egui::epaint::Shadow {
        offset: [0, 4],
        blur: 16,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 90 } else { 30 }),
    };
    // Selected words keep their own colour, so what lies behind them stays pale; the same
    // pair marks chosen rows and frames the field that has the keyboard.
    v.selection.bg_fill = p.panel.lerp_to_gamma(p.accent, 0.3);
    v.selection.stroke = Stroke::new(1.5_f32, p.accent.lerp_to_gamma(p.text, 0.4));
    v.hyperlink_color = p.accent;
    // No override colour: it would also paint hints, links and chosen rows as plain text.
    let radius = CornerRadius::same(7);
    for (w, fill, stroke) in [
        (&mut v.widgets.noninteractive, p.panel, p.border),
        (&mut v.widgets.inactive, p.raised, p.border),
        (&mut v.widgets.hovered, p.accent_soft, p.accent),
        (&mut v.widgets.active, p.accent_soft, p.accent),
        (&mut v.widgets.open, p.accent_soft, p.border),
    ] {
        w.corner_radius = radius;
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::new(1.0_f32, stroke);
        w.fg_stroke = Stroke::new(1.2_f32, p.text);
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    ctx.set_visuals(v);
    ctx.style_mut(|style| {
        style.spacing.item_spacing = Vec2::new(8., 6.);
        style.spacing.button_padding = Vec2::new(10., 5.);
        style.spacing.interact_size = Vec2::new(36., 28.);
        style.spacing.combo_height = 320.;
        style.spacing.window_margin = Margin::same(16);
        style.spacing.menu_margin = Margin::same(6);
        style
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(14.));
        style
            .text_styles
            .insert(TextStyle::Button, FontId::proportional(14.));
        style
            .text_styles
            .insert(TextStyle::Small, FontId::proportional(12.));
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(17., FontFamily::Name("strong".into())),
        );
        style
            .text_styles
            .insert(TextStyle::Monospace, FontId::monospace(13.));
        style.interaction.tooltip_delay = 0.35;
    });
}

macro_rules! icons {
    ($($name:literal),* $(,)?) => {
        /// SVG icon by file name (white strokes, tinted when drawn).
        pub fn icon(name: &str) -> ImageSource<'static> {
            match name {
                $($name => egui::include_image!(concat!("../../assets/icons/", $name, ".svg")),)*
                _ => egui::include_image!("../../assets/icons/more.svg"),
            }
        }
    };
}
icons!(
    "star",
    "move",
    "history",
    "list-ordered",
    "frame",
    "smile",
    "cloud",
    "cloud-off",
    "cloud-upload",
    "layout-grid",
    "log-out",
    "locate",
    "scan",
    "user", "users", "share-2",
    "align-bottom",
    "align-hcenter",
    "align-left",
    "align-right",
    "align-top",
    "align-vcenter",
    "alert",
    "barcode",
    "bold",
    "bring-front",
    "calendar-days",
    "case-upper",
    "check",
    "chevron-down",
    "chevron-left",
    "chevron-right",
    "chevrons-left",
    "chevrons-right",
    "circle-help",
    "truck",
    "hash",
    "clipboard",
    "scissors",
    "circle",
    "copy",
    "database",
    "distribute-h",
    "distribute-v",
    "eye",
    "eye-off",
    "file-down",
    "file-plus",
    "fit",
    "folder-open",
    "grid",
    "group",
    "image",
    "italic",
    "keyboard",
    "layers",
    "lock",
    "magnet",
    "minus",
    "moon",
    "more",
    "plus",
    "pointer",
    "printer",
    "qr-code",
    "redo",
    "refresh",
    "rotate-ccw",
    "rotate-cw",
    "save",
    "search",
    "send-back",
    "shapes",
    "sliders",
    "square",
    "sun",
    "table",
    "tag",
    "templates",
    "text-center",
    "text-left",
    "text-right",
    "trash",
    "type",
    "undo",
    "ungroup",
    "unlock",
    "wrap",
    "x",
    "zoom-in",
    "zoom-out",
);

pub fn icon_image(ui: &egui::Ui, name: &str, size: f32, color: Color32) -> egui::Image<'static> {
    let _ = ui;
    egui::Image::new(icon(name))
        .fit_to_exact_size(Vec2::splat(size))
        .tint(color)
}

/// A tick box whose box can be seen before it is ticked.
pub fn checkbox(ui: &mut egui::Ui, on: &mut bool, text: impl Into<egui::WidgetText>) -> egui::Response {
    let edge = palette(ui.ctx()).muted;
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        widgets.inactive.bg_stroke = Stroke::new(1.2_f32, edge);
        // A square with soft corners: at the size of a tick box the usual corners make a circle.
        for state in [&mut widgets.inactive, &mut widgets.hovered, &mut widgets.active] {
            state.corner_radius = CornerRadius::same(3);
        }
        ui.checkbox(on, text)
    })
    .inner
}

/// A length to drag or type, in the unit the person uses ("4 in", "10 cm" work in either).
pub fn length_value<'a>(mm: &'a mut f32, range: std::ops::RangeInclusive<f32>) -> egui::DragValue<'a> {
    egui::DragValue::new(mm)
        .range(range)
        .speed(0.1)
        .custom_formatter(|v, _| crate::units::length(v as f32))
        .custom_parser(|text| crate::units::parse(text).map(f64::from))
}

/// Millimetres or inches, for every length in the app.
pub fn unit_switch(ui: &mut egui::Ui) {
    for (inches, text, tip) in [(false, "mm", "Show lengths in millimetres"), (true, "in", "Show lengths in inches")] {
        if ui.selectable_label(crate::units::inches() == inches, text).on_hover_text(tip).clicked() {
            crate::units::use_inches(inches);
        }
    }
}

/// Square icon-only button with a tooltip.
pub fn icon_button(ui: &mut egui::Ui, name: &str, tip: &str) -> egui::Response {
    icon_toggle(ui, name, tip, false)
}

pub fn icon_toggle(ui: &mut egui::Ui, name: &str, tip: &str, on: bool) -> egui::Response {
    let p = palette(ui.ctx());
    let color = if on { p.accent } else { p.text };
    let button = egui::Button::image(icon_image(ui, name, 16., color))
        .min_size(Vec2::splat(30.))
        .frame(on)
        .fill(if on {
            p.accent_soft
        } else {
            Color32::TRANSPARENT
        })
        .stroke(Stroke::NONE);
    // Frameless buttons paint no hover state, so draw one behind the icon.
    let backdrop = ui.painter().add(egui::Shape::Noop);
    let response = ui.add(button);
    focus_ring(ui, &response);
    if (response.hovered() || response.has_focus()) && !on {
        ui.painter().set(
            backdrop,
            egui::Shape::rect_filled(
                response.rect,
                CornerRadius::same(6),
                ui.visuals().widgets.hovered.weak_bg_fill,
            ),
        );
    }
    // Name the button for screen readers (and UI tests) after its tooltip.
    let label = tip.lines().next().unwrap_or(tip).to_string();
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), &label)
    });
    response.on_hover_text(tip)
}

pub fn icon_toggle_enabled(
    ui: &mut egui::Ui,
    enabled: bool,
    name: &str,
    tip: &str,
    on: bool,
) -> egui::Response {
    let p = palette(ui.ctx());
    let color = if !enabled {
        p.muted
    } else if on {
        p.accent
    } else {
        p.text
    };
    let button = egui::Button::image(icon_image(ui, name, 16., color))
        .min_size(Vec2::splat(30.))
        .frame(on)
        .fill(if on {
            p.accent_soft
        } else {
            Color32::TRANSPARENT
        })
        .stroke(Stroke::NONE);
    let response = ui.add_enabled(enabled, button);
    focus_ring(ui, &response);
    response.on_hover_text(tip)
}

/// Icon buttons have no frame of their own that could show where the keyboard is.
pub fn focus_ring(ui: &egui::Ui, response: &egui::Response) {
    if response.has_focus() {
        let accent = palette(ui.ctx()).accent;
        ui.painter().rect_stroke(response.rect, CornerRadius::same(6), Stroke::new(2.0_f32, accent), egui::StrokeKind::Inside);
    }
}

/// A main button that cannot be used now: grey and flat, its words still easy to read (the
/// usual fading would leave pale text on a pale button).
fn resting_button(ui: &mut egui::Ui, icon_name: Option<&str>, text: &str, size: Vec2, font: f32) -> egui::Response {
    let p = palette(ui.ctx());
    let painter = ui.ctx().layer_painter(ui.layer_id()).with_clip_rect(ui.clip_rect());
    let galley = painter.layout_no_wrap(text.to_string(), FontId::new(font, FontFamily::Name("strong".into())), p.muted);
    let icon_width = if icon_name.is_some() { 24. } else { 0. };
    let size = size.max(Vec2::new(galley.size().x + icon_width + 20., 0.));
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, false, text));
    painter.rect(rect, CornerRadius::same(8), p.raised, Stroke::new(1.0_f32, p.border), egui::StrokeKind::Inside);
    let left = rect.center().x - (icon_width + galley.size().x) / 2.;
    if let Some(name) = icon_name {
        icon_image(ui, name, 16., p.muted).paint_at(ui, egui::Rect::from_min_size(egui::pos2(left, rect.center().y - 8.), Vec2::splat(16.)));
    }
    painter.galley(egui::pos2(left + icon_width, rect.center().y - galley.size().y / 2.), galley, p.muted);
    response
}

pub fn primary_button(ui: &mut egui::Ui, icon_name: Option<&str>, text: &str) -> egui::Response {
    if !ui.is_enabled() {
        return resting_button(ui, icon_name, text, Vec2::new(0., 32.), 14.);
    }
    let p = palette(ui.ctx());
    let label = RichText::new(text).color(p.on_accent).strong();
    let button = match icon_name {
        Some(name) => egui::Button::image_and_text(icon_image(ui, name, 16., p.on_accent), label),
        None => egui::Button::new(label),
    };
    ui.add(
        button
            .fill(p.accent_fill)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(0., 32.)),
    )
}

pub fn secondary_button(ui: &mut egui::Ui, icon_name: Option<&str>, text: &str) -> egui::Response {
    let p = palette(ui.ctx());
    let button = match icon_name {
        Some(name) => egui::Button::image_and_text(icon_image(ui, name, 16., p.text), text),
        None => egui::Button::new(text),
    };
    ui.add(
        button
            .fill(p.raised)
            .stroke(Stroke::new(1.0_f32, p.border))
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(0., 30.)),
    )
}

/// Small uppercase section title with a divider.
pub fn section(ui: &mut egui::Ui, title: &str) {
    let p = palette(ui.ctx());
    ui.add_space(10.);
    ui.label(
        RichText::new(title.to_uppercase())
            .size(11.)
            .color(p.muted)
            .family(FontFamily::Name("strong".into())),
    );
    ui.add_space(2.);
}

/// A labelled row: fixed-width caption, then the control.
pub fn row<R>(ui: &mut egui::Ui, caption: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.horizontal(|ui| {
        let p = palette(ui.ctx());
        ui.allocate_ui_with_layout(Vec2::new(72., 24.), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(72.);
            ui.add(egui::Label::new(RichText::new(caption).color(p.muted)).truncate());
        });
        add(ui)
    })
    .inner
}

/// The main action of a panel: full width, its icon and text together in the middle.
pub fn wide_button(ui: &mut egui::Ui, icon: &str, text: &str) -> egui::Response {
    let p = palette(ui.ctx());
    let size = Vec2::new(ui.available_width(), 42.);
    if !ui.is_enabled() {
        return resting_button(ui, Some(icon), text, size, 15.);
    }
    let response = ui.add_sized(size, egui::Button::new("").fill(p.accent_fill).stroke(Stroke::NONE).corner_radius(CornerRadius::same(10)));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), text));
    let color = p.on_accent;
    let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::new(15., FontFamily::Name("strong".into())), color);
    let (icon_size, gap) = (18., 8.);
    let left = response.rect.center().x - (icon_size + gap + galley.size().x) / 2.;
    let middle = response.rect.center().y;
    icon_image(ui, icon, icon_size, color).paint_at(ui, egui::Rect::from_min_size(egui::pos2(left, middle - icon_size / 2.), Vec2::splat(icon_size)));
    ui.painter().galley(egui::pos2(left + icon_size + gap, middle - galley.size().y / 2.), galley, color);
    response
}

/// Example text in an empty field: muted, so it never reads as a typed value.
pub fn hint(ui: &egui::Ui, text: impl Into<String>) -> RichText {
    RichText::new(text).color(palette(ui.ctx()).muted)
}

/// Coloured pill used for status and file-type badges.
pub fn chip(ui: &mut egui::Ui, text: &str, color: Color32) -> egui::Response {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), FontId::proportional(11.5), color);
    let size = galley.size() + Vec2::new(14., 6.);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, text));
    ui.painter()
        .rect_filled(rect, CornerRadius::same(255), color.gamma_multiply(0.1));
    ui.painter()
        .galley(rect.center() - galley.size() / 2., galley, color);
    response
}

pub fn panel_frame(ctx: &egui::Context) -> egui::Frame {
    let p = palette(ctx);
    egui::Frame::new()
        .fill(p.panel)
        .stroke(Stroke::new(1.0_f32, p.border))
        .inner_margin(Margin::symmetric(12, 8))
}

/// Context-menu row: full-width hover highlight, icon, label and shortcut.
pub fn menu_item(
    ui: &mut egui::Ui,
    icon_name: &str,
    text: &str,
    shortcut: &str,
    enabled: bool,
) -> egui::Response {
    let p = palette(ui.ctx());
    let width = ui.available_width().max(220.);
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 28.), sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, text));
    let hovered = enabled && (response.hovered() || response.has_focus());
    if hovered {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), p.accent_soft);
    }
    let color = if !enabled {
        p.muted.gamma_multiply(0.6)
    } else if hovered {
        p.accent
    } else {
        p.text
    };
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 16., rect.center().y),
        Vec2::splat(14.),
    );
    icon_image(ui, icon_name, 14., color).paint_at(ui, icon_rect);
    ui.painter().text(
        egui::pos2(rect.left() + 32., rect.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        FontId::proportional(13.5),
        color,
    );
    if !shortcut.is_empty() {
        ui.painter().text(
            egui::pos2(rect.right() - 8., rect.center().y),
            egui::Align2::RIGHT_CENTER,
            shortcut,
            FontId::proportional(12.),
            if enabled {
                p.muted
            } else {
                p.muted.gamma_multiply(0.6)
            },
        );
    }
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}
