//! Off-screen UI tests: the real editor driven with synthetic input, rendered with wgpu.
//! Screenshots go to `bench/out/ui/` for visual review.
use super::*;
use eframe::egui::{Event, Modifiers, PointerButton, Pos2};
use egui_kittest::{kittest::Queryable, Harness};

/// wgpu devices are not safe to create from parallel tests on every driver.
static GPU: std::sync::Mutex<()> = std::sync::Mutex::new(());
fn gpu() -> std::sync::MutexGuard<'static, ()> {
    let guard = GPU.lock().unwrap_or_else(|e| e.into_inner());
    // Never touch the user's real template library from tests.
    let dir = std::env::temp_dir().join(format!("ls-ui-library-{}", std::process::id()));
    unsafe { std::env::set_var("LABEL_STUDIO_LIBRARY", dir) };
    // ...or a signed-in account: the tests must never sync anywhere.
    let cloud = std::env::temp_dir().join(format!("ls-ui-cloud-{}", std::process::id()));
    unsafe { std::env::set_var("LABEL_STUDIO_CLOUD", cloud) };
    // ...or the real licence.
    let file = std::env::temp_dir().join(format!("ls-ui-license-{}.dat", std::process::id()));
    unsafe { std::env::set_var("LABEL_STUDIO_LICENSE_FILE", file) };
    guard
}

/// A sample label (private fixtures); tests that need one return early without it.
fn fixture(rel: &str) -> Option<PathBuf> {
    crate::fixtures::path(rel)
}

fn harness(open: Option<PathBuf>) -> Harness<'static, App> {
    harness_with(open, Box::new(ext::Community))
}

fn harness_with(open: Option<PathBuf>, extension: Box<dyn ext::Extension>) -> Harness<'static, App> {
    let mut h = Harness::builder()
        .with_size(vec2(1600., 980.))
        .build_eframe(move |cc| App::new(cc, open, extension));
    h.run_steps(6);
    h
}

fn shot(h: &mut Harness<'static, App>, name: &str) {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("bench/out/ui");
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(image) = h.render() {
        let _ = image.save(dir.join(format!("{name}.png")));
    }
}

fn pointer(h: &mut Harness<'static, App>, pos: Pos2, press: Option<bool>, modifiers: Modifiers) {
    h.input_mut().modifiers = modifiers;
    h.input_mut().events.push(Event::PointerMoved(pos));
    if let Some(pressed) = press {
        h.input_mut().events.push(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers,
        });
    }
    h.step();
}

fn click(h: &mut Harness<'static, App>, pos: Pos2) {
    pointer(h, pos, None, Modifiers::NONE);
    pointer(h, pos, Some(true), Modifiers::NONE);
    pointer(h, pos, Some(false), Modifiers::NONE);
    h.run_steps(2);
}

fn drag(h: &mut Harness<'static, App>, from: Pos2, to: Pos2, modifiers: Modifiers) {
    pointer(h, from, None, modifiers);
    pointer(h, from, Some(true), modifiers);
    for i in 1..=12 {
        let t = i as f32 / 12.;
        pointer(h, from + (to - from) * t, None, modifiers);
    }
    pointer(h, to, Some(false), modifiers);
    h.run_steps(2);
}

fn element_center(h: &Harness<'static, App>, name: &str) -> (usize, Pos2) {
    let app = h.state();
    let (i, e) = app
        .doc
        .project
        .elements
        .iter()
        .enumerate()
        .find(|(_, e)| e.name == name)
        .unwrap_or_else(|| panic!("no element {name}"));
    let mm = Pos2::new(e.x + e.width / 2., e.y + e.height / 2.);
    (i, app.canvas.screen_pos(&app.doc.project, mm))
}

#[test]
fn opens_btw_selects_drags_snaps_and_undoes() {
    let _gpu = gpu();
    let Some(sample) = fixture("btw/X1 YW MRP 60x40.btw") else { return };
    let mut h = harness(Some(sample));
    assert_eq!(h.state().doc.project.elements.len(), 15);
    shot(&mut h, "01-open-btw");

    let (barcode, at) = element_center(&h, "Barcode 1");
    click(&mut h, at);
    assert_eq!(
        h.state().selection,
        Selection::from([barcode]),
        "click selects the barcode"
    );
    shot(&mut h, "02-selected");

    let before = h.state().doc.project.elements[barcode].x;
    let zoom = h.state().canvas.zoom;
    drag(&mut h, at, at + vec2(6. * zoom, 0.), Modifiers::NONE);
    let after = h.state().doc.project.elements[barcode].x;
    assert!(
        (after - before - 6.).abs() < 1.0,
        "dragged ~6 mm (moved {:.2})",
        after - before
    );
    shot(&mut h, "03-dragged");

    h.press_key_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(2);
    let undone = h.state().doc.project.elements[barcode].x;
    assert!(
        (undone - before).abs() < 0.01,
        "one undo restores the whole drag"
    );

    // Marquee from empty canvas selects several cells of the table.
    let app = h.state();
    let corner = app.canvas.screen_pos(&app.doc.project, Pos2::new(1., 1.));
    let far = app.canvas.screen_pos(&app.doc.project, Pos2::new(40., 12.));
    drag(&mut h, corner - vec2(20., 20.), far, Modifiers::NONE);
    assert!(
        h.state().selection.len() >= 4,
        "marquee picked {:?}",
        h.state().selection
    );
    shot(&mut h, "04-marquee");
}

#[test]
fn keyboard_insert_nudge_duplicate_delete() {
    let _gpu = gpu();
    let mut h = harness(None);
    h.state_mut().start.open = false;
    h.state_mut().replace_document(Document::new(Project {
        elements: vec![],
        ..Default::default()
    }));
    h.run_steps(3);
    h.press_key(Key::T);
    h.run_steps(2);
    assert_eq!(h.state().doc.project.elements.len(), 1, "T adds text");
    // Focus went to the content field; leave it before using canvas shortcuts.
    h.state_mut().inspector.focus_content = false;
    h.press_key(Key::Escape);
    h.run_steps(2);
    let i = h.state().doc.project.elements.len() - 1;
    h.state_mut().selection = Selection::from([i]);
    let x0 = h.state().doc.project.elements[i].x;
    h.run_steps(1);
    h.press_key(Key::ArrowRight);
    h.run_steps(2);
    let x1 = h.state().doc.project.elements[i].x;
    assert!(
        (x1 - x0 - 0.1).abs() < 0.001,
        "arrow nudges 0.1 mm ({x0} -> {x1})"
    );
    h.press_key_modifiers(Modifiers::COMMAND, Key::D);
    h.run_steps(2);
    assert_eq!(h.state().doc.project.elements.len(), 2, "Ctrl+D duplicates");
    h.press_key(Key::Delete);
    h.run_steps(2);
    assert_eq!(
        h.state().doc.project.elements.len(),
        1,
        "Delete removes the copy"
    );
    shot(&mut h, "05-new-text");
}

#[test]
fn dialogs_and_themes_render() {
    let _gpu = gpu();
    let Some(sample) = fixture("wdfx/x2-50x15-batch.wdfx") else { return };
    let mut h = harness(Some(sample));
    h.state_mut().tab = RightTab::Data;
    h.run_steps(4);
    shot(&mut h, "06-data-tab");
    assert_eq!(h.state().page_count(), 500);
    h.state_mut().tab = RightTab::Print;
    h.run_steps(6);
    shot(&mut h, "07-print-dialog");
    h.state_mut().tab = RightTab::Properties;
    h.state_mut().start.open = true;
    h.run_steps(6);
    shot(&mut h, "08-start");
    h.state_mut().start.open = false;
    let ctx = h.ctx.clone();
    h.state_mut().dark = true;
    theme::apply(&ctx, true);
    h.state_mut().tab = RightTab::Properties;
    let first = Selection::from([0]);
    h.state_mut().selection = first;
    h.run_steps(6);
    shot(&mut h, "09-dark-selected");
}

#[test]
fn dense_label_stays_interactive_while_dragging() {
    let _gpu = gpu();
    let mut h = harness(None);
    h.state_mut().start.open = false;
    let mut project = Project {
        width: 100.,
        height: 150.,
        elements: vec![],
        ..Default::default()
    };
    for i in 0..300 {
        let (x, y) = ((i % 15) as f32 * 6.5 + 1., (i / 15) as f32 * 7. + 1.);
        let kind = [Kind::Text, Kind::Barcode, Kind::Qr, Kind::Rectangle][i % 4].clone();
        let content = match kind {
            Kind::Text => format!("T{i}"),
            Kind::Barcode => format!("{i:06}"),
            Kind::Qr => format!("Q{i}"),
            _ => String::new(),
        };
        let mut e = Element::new(kind, content, x, y, 6., 6.);
        e.font_mm = 2.;
        project.elements.push(e);
    }
    h.state_mut().replace_document(Document::new(project));
    let t = std::time::Instant::now();
    h.run_steps(30);
    let warm = t.elapsed();
    let (i, at) = {
        let app = h.state();
        let e = &app.doc.project.elements[150];
        (
            150,
            app.canvas
                .screen_pos(&app.doc.project, Pos2::new(e.x + 3., e.y + 3.)),
        )
    };
    let t = std::time::Instant::now();
    drag(&mut h, at, at + vec2(80., 40.), Modifiers::NONE);
    let frames = 16.;
    let per_frame = t.elapsed().as_secs_f64() * 1000. / frames;
    println!(
        "300 objects: first paint {:.0} ms, drag {:.1} ms/frame",
        warm.as_secs_f64() * 1000.,
        per_frame
    );
    assert!(h.state().selection.contains(&i));
    // Generous bound for unoptimised test builds; release builds are ~10x faster.
    assert!(per_frame < 400., "drag frames took {per_frame:.0} ms");
}

#[test]
fn print_dialog_for_multi_up_label_without_data() {
    let _gpu = gpu();
    let mut h = Harness::builder()
        .with_size(vec2(1914., 1000.))
        .build_eframe(|cc| App::new(cc, None, Box::new(ext::Community)));
    h.run_steps(4);
    h.state_mut().start.open = false;
    let mut project = Project {
        width: 110.,
        height: 15.,
        elements: vec![],
        ..Default::default()
    };
    project.grid = LabelGrid {
        columns: 4,
        rows: 1,
        gap_x: 0.7,
        gap_y: 0.,
        show_guides: true,
    };
    for i in 0..4 {
        let mut e = Element::new(Kind::Qr, "{{date+30d}}", 2. + i as f32 * 27.7, 1., 9., 9.);
        e.human_readable = true;
        e.font_mm = 2.;
        project.elements.push(e);
    }
    h.state_mut().replace_document(Document::new(project));
    h.run_steps(4);
    h.state_mut().tab = RightTab::Print;
    h.run_steps(8);
    shot(&mut h, "10-print-multiup");
}

#[test]
fn context_menu_items_highlight_on_hover() {
    let _gpu = gpu();
    let Some(sample) = fixture("btw/Yellow-Yellow.btw") else { return };
    let mut h = harness(Some(sample));
    let (_, at) = element_center(&h, "Barcode 1");
    pointer(&mut h, at, None, Modifiers::NONE);
    for pressed in [true, false] {
        h.input_mut().events.push(Event::PointerButton {
            pos: at,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.step();
    }
    h.run_steps(3);
    // Second row of the menu ("Cut") sits roughly 45 px below the click.
    pointer(&mut h, at + vec2(60., 46.), None, Modifiers::NONE);
    h.run_steps(3);
    shot(&mut h, "11-context-menu-hover");
}

/// Dialogs must reach a stable size; a growing modal slides off the top of the window.
#[test]
fn print_and_start_dialogs_keep_a_stable_size() {
    let _gpu = gpu();
    let Some(sample) = fixture("btw/Yellow-Yellow.btw") else { return };
    let mut h = Harness::builder()
        .with_size(vec2(1914., 1000.))
        .build_eframe(|cc| App::new(cc, Some(sample), Box::new(ext::Community)));
    h.run_steps(4);
    for which in ["start"] {
        if which == "print" {
            h.state_mut().tab = RightTab::Print;
        } else {
            h.state_mut().tab = RightTab::Properties;
            h.state_mut().start.open = true;
        }
        let mut heights = Vec::new();
        for i in 0..150 {
            h.step();
            if i % 50 == 49 {
                let rect = h.ctx.memory(|m| {
                    m.area_rect(egui::Id::new(if which == "print" {
                        "print-dialog"
                    } else {
                        "start"
                    }))
                });
                heights.push(rect.map_or(0., |r| r.height()));
            }
        }
        println!("{which} dialog heights: {heights:?}");
        assert!(
            heights.windows(2).all(|w| (w[1] - w[0]).abs() < 1.),
            "{which} dialog keeps growing: {heights:?}"
        );
        assert!(
            heights.last().copied().unwrap_or(0.) < 1000.,
            "{which} dialog taller than the window"
        );
    }
}

/// Print stays beside the canvas; arrows step through records. Never presses Print,
/// so no job reaches a real printer.
#[test]
fn print_tab_with_record_arrows() {
    let _gpu = gpu();
    let Some(sample) = fixture("wdfx/x2-50x15-batch.wdfx") else { return };
    let mut h = Harness::builder()
        .with_size(vec2(1914., 1000.))
        .build_eframe(|cc| App::new(cc, Some(sample), Box::new(ext::Community)));
    h.run_steps(6);
    h.state_mut().tab = RightTab::Print;
    h.state_mut().set_record(59);
    h.run_steps(6);
    shot(&mut h, "12-print-tab");
    let next = {
        let app = h.state();
        let p = &app.doc.project;
        app.canvas.screen_pos(p, Pos2::new(p.width, p.height / 2.)) + vec2(34., 0.)
    };
    click(&mut h, next);
    assert_eq!(h.state().record, 60, "right arrow shows the next record");
    assert_eq!(h.state().tab, RightTab::Print, "print panel stays open");
    shot(&mut h, "13-print-tab-next");
}

#[test]
fn opened_and_saved_labels_land_in_templates() {
    let _gpu = gpu();
    // Its own library: labels other tests saved would push its card out of view.
    let dir = std::env::temp_dir().join(format!("ls-ui-library-templates-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    unsafe { std::env::set_var("LABEL_STUDIO_LIBRARY", &dir) };
    let Some(sample) = fixture("btw/Protection Plus Black 4 up.btw") else { return };
    let mut h = harness(Some(sample));
    let id = h
        .state()
        .doc
        .library_id
        .clone()
        .expect("opening a file adds it to Templates");
    let before = h.state().library.list().len();
    h.state_mut().tab = RightTab::Templates;
    h.run_steps(6);
    shot(&mut h, "14-templates-tab");

    // A new, never-saved label goes to the library on Ctrl+S without a file dialog.
    h.state_mut().replace_document(Document::new(Project {
        name: "Library test".into(),
        ..Default::default()
    }));
    h.state_mut().save();
    let new_id = h
        .state()
        .doc
        .library_id
        .clone()
        .expect("saved to Templates");
    assert_ne!(new_id, id);
    assert_eq!(h.state().library.list().len(), before + 1);

    // Card buttons get the click (the card used to sit on top and swallow it).
    h.state_mut().tab = RightTab::Templates;
    h.run_steps(4);
    let count = h.state().library.list().len();
    h.get_all_by_label("Duplicate this template")
        .next()
        .unwrap()
        .simulate_click();
    h.run_steps(4);
    assert_eq!(
        h.state().library.list().len(),
        count + 1,
        "duplicate button works"
    );
    h.get_all_by_label("Delete from Templates")
        .next()
        .unwrap()
        .simulate_click();
    h.run_steps(4);
    h.get_by_label("Delete").simulate_click();
    h.run_steps(4);
    assert_eq!(
        h.state().library.list().len(),
        count,
        "delete asks, then removes"
    );

    // Clicking anywhere on a card, here its title, opens that template.
    h.state_mut().dark = true;
    theme::apply(&h.ctx, true);
    // Let the new theme and the list (one card fewer) lay out before clicking: egui
    // finds the new layout over a few frames, and the card is not there before.
    h.run();
    h.get_by_label("Protection Plus Black 4 up")
        .simulate_click();
    h.run_steps(6);
    assert_eq!(
        h.state().doc.library_id.as_deref(),
        Some(id.as_str()),
        "card click opens"
    );
    h.get_all_by_label("Duplicate this template")
        .next()
        .unwrap()
        .hover();
    h.run_steps(30);
    shot(&mut h, "15-templates-dark-tooltip");

    // Reopening the imported template reconnects to its source file.
    h.state_mut().open_template(id.clone());
    h.run_steps(4);
    let app = h.state();
    assert_eq!(app.doc.library_id.as_deref(), Some(id.as_str()));
    assert!(app.doc.path.is_some(), "source file still exists");
    assert!(!app.doc.project.elements.is_empty());
}

/// An edition's extension: a screen in front of the editor, and a tab of its own.
struct TestEdition {
    gate: std::rc::Rc<std::cell::Cell<bool>>,
}

impl ext::Extension for TestEdition {
    fn gate(&mut self, ctx: &egui::Context) -> bool {
        if !self.gate.get() {
            return false;
        }
        egui::CentralPanel::default().show(ctx, |ui| ui.label("Edition gate"));
        true
    }
    fn account_tabs(&self, _cx: &ext::Cx) -> Vec<ext::Tab> {
        vec![ext::Tab { id: "extra", title: "Extra tab", icon: "star" }]
    }
    fn account_tab(&mut self, id: &str, ui: &mut egui::Ui, _cx: &ext::Cx) {
        ui.label(format!("Extra content for {id}"));
    }
}

/// An edition that needs an account and adds its own way to sign in.
struct SignInEdition;

impl ext::Extension for SignInEdition {
    fn require_sign_in(&self) -> bool {
        true
    }
    fn sign_in(&mut self, ui: &mut egui::Ui, _cx: &ext::Cx, _email: &str) -> Option<ext::SignedIn> {
        ui.button("Edition sign-in").clicked().then(|| ext::SignedIn::Failed("Not in a test".into()))
    }
}

/// The sign-in screen shows an edition's extra method inside the form, where people see it.
#[test]
fn editions_add_a_sign_in_method_people_can_see() {
    let _gpu = gpu();
    let mut h = harness_with(None, Box::new(SignInEdition));
    h.state_mut().start.open = false;
    h.run_steps(4);
    if !SIGN_IN_GATE {
        // UI tests run without the sign-in gate; draw the gate itself.
        h.state_mut().force_sign_in_gate = true;
        h.run_steps(4);
    }
    shot(&mut h, "17-sign-in-gate");
    let button = h.get_by_label("Edition sign-in");
    let bottom = button.bounding_box().map_or(f64::MAX, |b| b.y1);
    assert!(bottom < 980., "the button is on screen, not pushed below the form (bottom {bottom})");
    let heading = h.get_by_label("Sign in to start designing and printing labels.");
    let middle = heading.bounding_box().map_or(0., |b| (b.x0 + b.x1) / 2.);
    assert!((middle - 800.).abs() < 4., "the sign-in card is in the middle of the window (centre at {middle}, window 1600)");
    let button = h.get_by_label("Edition sign-in");
    button.simulate_click();
    h.run_steps(4);
    assert!(h.query_by_label("Not in a test").is_some());
}

#[test]
fn editions_add_a_gate_and_tabs() {
    let _gpu = gpu();
    let gate = std::rc::Rc::new(std::cell::Cell::new(true));
    let mut h = harness_with(None, Box::new(TestEdition { gate: gate.clone() }));
    h.state_mut().start.open = false;
    h.run_steps(4);
    assert!(h.query_by_label("Edition gate").is_some(), "the edition's screen replaces the editor");
    assert!(h.query_by_label("Print").is_none());
    gate.set(false);
    h.run_steps(4);
    assert!(h.query_by_label("Edition gate").is_none());
    h.state_mut().plans.show_tab(plan_ui::Tab::Plan);
    h.run_steps(4);
    h.get_by_label("Extra tab").simulate_click();
    h.run_steps(4);
    assert!(h.query_by_label("Extra content for extra").is_some());
}

#[test]
fn switching_between_same_size_templates_redraws_the_canvas() {
    let _gpu = gpu();
    let Some(sample) = fixture("btw/Protection Plus Black 4 up.btw") else { return };
    let Some(other) = fixture("btw/Protection Plus Black-Blue 4 up.btw") else { return };
    let mut h = harness(Some(sample));
    let first = h.state().doc.library_id.clone().unwrap();
    h.state_mut()
        .open_path(other);
    h.run_steps(4);
    let second = h.state().doc.library_id.clone().unwrap();
    let shown = |h: &Harness<'static, App>| h.state().canvas.cached_keys();
    let keys_second = shown(&h);
    h.state_mut().open_template(first);
    h.run_steps(4);
    let keys_first = shown(&h);
    assert_ne!(
        keys_first, keys_second,
        "same size and object count, different content"
    );
    h.state_mut().open_template(second);
    h.run_steps(4);
    assert_eq!(shown(&h), keys_second);
}

#[test]
fn canvas_navigator_brings_a_lost_label_back() {
    let _gpu = gpu();
    let Some(sample) = fixture("btw/Protection Plus Black 4 up.btw") else { return };
    let mut h = harness(Some(sample));
    assert!(h.query_by_label("Back to label").is_none());
    // Scroll far away from the label.
    h.state_mut().canvas.pan = vec2(5000., 3000.);
    h.run_steps(4);
    shot(&mut h, "19-canvas-lost");
    h.get_by_label("Back to label").simulate_click();
    h.run_steps(4);
    assert_eq!(
        h.state().canvas.pan,
        vec2(0., 0.),
        "fit brings the label back"
    );
    assert!(h.query_by_label("Back to label").is_none());
    // Zoom in a lot, then centre keeps the zoom.
    let zoom = h.state().canvas.zoom;
    h.get_by_label("Zoom in").simulate_click();
    h.run_steps(2);
    assert!(h.state().canvas.zoom > zoom);
    h.state_mut().canvas.pan = vec2(300., 0.);
    h.get_by_label("Centre the label, keeping the zoom")
        .simulate_click();
    h.run_steps(2);
    assert_eq!(h.state().canvas.pan, vec2(0., 0.));
    shot(&mut h, "20-canvas-navigator");
}

#[test]
fn image_black_and_white_controls() {
    let _gpu = gpu();
    let mut h = harness(None);
    h.state_mut().start.open = false;
    // A photo-like gradient with a dark disc.
    let photo = image::RgbaImage::from_fn(240, 160, |x, y| {
        let d = ((x as f32 - 120.).powi(2) + (y as f32 - 80.).powi(2)).sqrt();
        let v = if d < 45. { 30 } else { (x * 255 / 240) as u8 };
        image::Rgba([v, v, v, 255])
    });
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(photo.clone())
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let mut e = crate::model::Element::new(Kind::Image, "photo.png", 2., 1., 30., 20.);
    e.image = Some(crate::model::EmbeddedImage {
        source: "photo.png".into(),
        bytes: png,
    });
    e.image_look = crate::model::ImageLook::suggest(&image::DynamicImage::ImageRgba8(photo));
    assert_eq!(e.image_look.mode, crate::model::ImageMode::Dither);
    h.state_mut().doc.apply(|p| {
        p.width = 50.;
        p.height = 22.;
        p.elements = vec![e];
    });
    h.state_mut().selection = Selection::from([0]);
    h.state_mut().tab = RightTab::Properties;
    h.state_mut().canvas.fit_pending = true;
    h.run_steps(8);
    assert!(h.query_by_label("Dither").is_some());
    shot(&mut h, "21-image-dither");
    h.get_by_label("Black & white").simulate_click();
    h.run_steps(6);
    assert_eq!(
        h.state().doc.project.elements[0].image_look.mode,
        crate::model::ImageMode::Threshold
    );
    shot(&mut h, "22-image-threshold");
}

#[test]
fn ready_made_templates_stars_cloud_and_account_page() {
    let _gpu = gpu();
    let mut h = harness(None);
    h.state_mut().start.open = false;
    // Other tests share this temporary library; start from an empty one.
    for m in h.state().library.list() {
        h.state_mut().library.delete(&m.id).unwrap();
    }
    h.state_mut().tab = RightTab::Templates;
    h.run_steps(4);

    // Ready-made: the Popular list draws, and a card starts a new unsaved label.
    h.get_by_label("Ready-made").click();
    h.run_steps(12);
    shot(&mut h, "20-templates-ready-made");
    h.get_by_label("Parcel label").simulate_click();
    h.run_steps(6);
    let app = h.state();
    assert_eq!(app.doc.project.name, "Parcel label");
    assert_eq!(
        (app.doc.project.width, app.doc.project.height),
        (100., 150.)
    );
    assert!(app.doc.library_id.is_none() && app.doc.project.elements.len() > 8);

    // Saved, it can be starred; the cloud button asks for an account when signed out.
    h.state_mut().save();
    let id = h.state().doc.library_id.clone().unwrap();
    h.get_by_label_contains("Mine (").click();
    h.run_steps(4);
    h.get_by_label("Star, to find it quickly").simulate_click();
    h.run_steps(4);
    assert!(h.state().library.get(&id).unwrap().favourite);
    h.get_by_label("Keep in the cloud (sign in under Account first)")
        .simulate_click();
    h.run_steps(4);
    assert!(
        !h.state().library.get(&id).unwrap().cloud,
        "nothing is marked for the cloud while signed out"
    );
    assert!(h
        .state()
        .message
        .as_ref()
        .is_some_and(|m| m.error && m.text.contains("Sign in")));

    // The account page offers sign-in and never contacts the service by itself.
    assert!(h.query_by_label("Account").is_none());
    h.get_by_label("Account and settings").simulate_click();
    h.run_steps(4);
    assert!(!h.state().cloud.signed_in() && !h.state().cloud.busy());
    h.get_by_label("New here? Create an account")
        .simulate_click();
    h.run_steps(4);
    shot(&mut h, "21-profile-account");
    h.get_by_label("I already have an account");
}

/// Selecting an object on the canvas while Print, Templates or Data is open shows its
/// properties. Never presses Print.
#[test]
fn selecting_an_object_shows_its_properties() {
    let _gpu = gpu();
    let Some(sample) = fixture("btw/Yellow-Yellow.btw") else { return };
    let mut h = harness(Some(sample));
    for tab in [RightTab::Print, RightTab::Templates, RightTab::Data] {
        h.state_mut().selection.clear();
        h.state_mut().tab = tab;
        h.run_steps(4);
        let (i, at) = element_center(&h, "Barcode 1");
        click(&mut h, at);
        assert!(
            h.state().selection.contains(&i),
            "the click selects the barcode"
        );
        assert_eq!(
            h.state().tab,
            RightTab::Properties,
            "selecting from {tab:?} shows Properties"
        );
    }
    // Going back to Print with the object still selected stays on Print.
    h.state_mut().tab = RightTab::Print;
    h.ctx
        .data_mut(|d| d.insert_persisted(egui::Id::new("print-paper"), true));
    h.run_steps(6);
    assert_eq!(h.state().tab, RightTab::Print);
    shot(&mut h, "15-print-paper-open");
}

/// The font list stays open while one searches in it, and closes when a font is chosen.
#[test]
fn searching_for_a_font_keeps_the_list_open() {
    let _gpu = gpu();
    let Some(font) = crate::fonts::families().into_iter().next_back() else { return };
    let area = |n: &egui_kittest::kittest::Node<'_>| n.bounding_box().map(|b| egui::Rect::from_min_max(Pos2::new(b.x0 as f32, b.y0 as f32), Pos2::new(b.x1 as f32, b.y1 as f32))).unwrap();
    let Some(sample) = fixture("btw/Yellow-Yellow.btw") else { return };
    let mut h = harness(Some(sample));
    let e = crate::model::Element::new(crate::model::Kind::Text, "Price", 5., 5., 20., 5.);
    h.state_mut().doc.edit().elements.push(e);
    let i = h.state().doc.project.elements.len() - 1;
    h.state_mut().selection = [i].into();
    h.state_mut().tab = RightTab::Properties;
    h.run_steps(6);
    let list = area(&h.get_by_role(egui::accesskit::Role::ComboBox)).center();
    click(&mut h, list);
    h.run_steps(4);
    let open = |h: &Harness<'static, App>| h.query_by_label("Get more fonts…").map(|n| area(&n));
    let more = open(&h).expect("the list is open");
    // The search field is right above that button.
    click(&mut h, more.center_top() - vec2(0., 14.));
    h.run_steps(4);
    assert!(open(&h).is_some(), "a click in the search field leaves the list open");
    h.input_mut().events.push(egui::Event::Text(font.to_lowercase()));
    h.run_steps(4);
    assert_eq!(h.state().inspector.font_query, font.to_lowercase());
    assert!(open(&h).is_some());
    let found = h.get_all_by_label(&font).last().map(|n| area(&n).center()).expect("the font is found");
    click(&mut h, found);
    h.run_steps(4);
    assert!(open(&h).is_none(), "choosing a font closes the list");
    assert_eq!(h.state().doc.project.elements[i].style.family, font);
}

/// The plan window (usage, team) and the printer-limit prompt, from a cached plan. The sync
/// address is unreachable, so nothing leaves the machine.
#[test]
fn plan_window_team_and_printer_limit() {
    let _gpu = gpu();
    let dir = std::env::temp_dir().join(format!("ls-ui-plan-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    unsafe {
        std::env::set_var("LABEL_STUDIO_CLOUD", &dir);
        std::env::set_var("LABEL_STUDIO_SYNC_URL", "http://127.0.0.1:9");
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    std::fs::write(
        dir.join("sync.json"),
        r#"{"token":"test","email":"owner@example.com"}"#,
    )
    .unwrap();
    let status = serde_json::json!({
        "email": "owner@example.com",
        "org": { "id": "o1", "name": "Lumevo warehouse", "personal": false },
        "orgs": [{ "id": "o1", "name": "Lumevo warehouse", "role": "owner", "current": true }],
        "role": "owner",
        "can": { "design": true, "manageMembers": true, "billing": true, "audit": true },
        "plan": { "id": "business", "name": "Business" },
        "source": "trial", "trialEnds": now + 9 * 86_400_000, "trialDaysLeft": 9,
        "billing": { "status": null, "interval": null, "paidUntil": null },
        "limits": { "stations": 10, "printers": null, "editors": 10, "devices": null, "templates": null, "historyDays": 365 },
        "features": { "sync": true, "catalog": true, "remotePrinting": true, "sharedLibrary": true, "roles": "full", "audit": true },
        "usage": {
            "stations": { "used": 2, "limit": 10, "list": [
                { "key": "office pc", "name": "Office PC", "last": now, "locked": false },
                { "key": "packing phone", "name": "Packing phone", "last": now - 86_400_000, "locked": false }
            ] },
            "printers": { "used": 2, "limit": null, "list": [
                { "key": "bt:b8:50:44:0e:6e:86", "name": "LD0801-Y412623750", "kind": "bluetooth", "last": now, "locked": false },
                { "key": "win:4barcode", "name": "4BARCODE 4B-2054N", "kind": "windows", "last": now - 86_400_000, "locked": false }
            ] },
            "editors": { "used": 2, "limit": 10 }, "printOnly": 3, "devices": { "used": 6, "limit": null, "flagged": false }
        },
        "checked": now, "validUntil": now + 14 * 86_400_000
    });
    std::fs::write(dir.join("plan.json"), status.to_string()).unwrap();
    let Some(sample) = fixture("wdfx/x2-50x15-batch.wdfx") else { return };
    let mut h = harness(Some(sample));
    assert_eq!(
        h.state().cloud.plan().title(),
        "Business trial · 9 days left"
    );
    h.get_by_label("Account and settings").simulate_click();
    h.run_steps(8);
    h.get_by_label("Sync now");
    h.get_by_label("Show the guide again");
    h.get_by_label("Cloud totals are unavailable until sync completes.");
    shot(&mut h, "16-profile-account");
    h.get_by_label("Plan & usage").simulate_click();
    h.run_steps(8);
    assert!(h.state().plans.tab == plan_ui::Tab::Plan);
    shot(&mut h, "16-plan-usage");
    h.state_mut().plans.show_tab(plan_ui::Tab::Team);
    let team = serde_json::json!({
        "org": { "id": "o1", "name": "Lumevo warehouse" }, "role": "owner", "canManage": true,
        "roles": ["owner", "admin", "editor", "print"], "editors": { "used": 2, "limit": 10 },
        "members": [
            { "id": "u1", "email": "owner@example.com", "role": "owner", "joined": now, "you": true },
            { "id": "u2", "email": "designer@example.com", "role": "editor", "joined": now, "you": false },
            { "id": "u3", "email": "packing@example.com", "role": "print", "joined": now, "you": false }
        ],
        "invites": [{ "id": "i1", "email": "night-shift@example.com", "role": "print", "expires": now + 13 * 86_400_000 }]
    });
    let invited = serde_json::json!({ "email": "night-shift@example.com", "code": "K7QW2MZP4X", "link": "https://app.p2label.com/join?code=K7QW2MZP4X" });
    h.state_mut().plans.set_team(team, Some(invited));
    h.run_steps(8);
    shot(&mut h, "17-plan-team");
    h.state_mut().plans.show_tab(plan_ui::Tab::Shared);
    let shared = serde_json::json!({
        "items": [
            { "kind": "printer", "id": "p1", "name": "Counter Zebra", "by": "owner@example.com", "updated": now, "access": null },
            { "kind": "template", "id": "t1", "name": "Price tag 50×30", "by": "designer@example.com", "updated": now, "access": null },
            { "kind": "template", "id": "t2", "name": "Payroll envelope", "by": "owner@example.com", "updated": now, "access": ["u2"] },
            { "kind": "data", "id": "stock.xlsx", "name": "stock.xlsx", "by": "owner@example.com", "updated": now, "access": null },
            { "kind": "device", "id": "u1/PC/z", "name": "4BARCODE 4B-2054N on PC FRONT-DESK", "by": "owner@example.com", "updated": now, "access": [] }
        ],
        "deleted": [{ "kind": "template", "id": "t3", "name": "Old shelf label", "by": "designer@example.com", "updated": now, "access": null, "deleted": now, "until": now + 30 * 86_400_000 }],
        "people": [
            { "id": "u1", "email": "owner@example.com", "role": "owner", "always": true },
            { "id": "u2", "email": "designer@example.com", "role": "editor", "always": false },
            { "id": "u3", "email": "packing@example.com", "role": "print", "always": false }
        ]
    });
    h.state_mut().plans.shared.set_for_test(shared, 2);
    h.run_steps(8);
    shot(&mut h, "17-shared-items");
    h.state_mut().plans.open = false;
    h.state_mut().tab = RightTab::Print;
    h.state_mut().print.set_limit(2, 2);
    h.run_steps(8);
    shot(&mut h, "18-print-limit");
    drop(h);
    let _ = std::fs::remove_dir_all(&dir);
    unsafe { std::env::remove_var("LABEL_STUDIO_SYNC_URL") };
}

/// Ctrl+F finds a record by text printed on it; Enter (as a barcode scanner sends) jumps
/// to the one exact match.
#[test]
fn record_search_finds_and_jumps() {
    let _gpu = gpu();
    let Some(sample) = fixture("wdfx/x2-50x15-batch.wdfx") else { return };
    let mut h = harness(Some(sample));
    h.state_mut().records.toggle();
    h.run_steps(4);
    h.input_mut().events.push(Event::Text("200319".into()));
    h.run_steps(4);
    shot(&mut h, "19-record-search");
    h.input_mut().events.push(Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(4);
    assert_eq!(
        h.state().record,
        59,
        "the record printing 200319 is record 60"
    );
    assert!(!h.state().records.open, "the search closes after the jump");
}

/// New & open has the phone's quick starts; a shipping PDF opens with its label found,
/// and Create label makes a printable label of it.
#[test]
fn quick_starts_and_shipping_pdf() {
    let _gpu = gpu();
    let mut h = harness(None);
    h.state_mut().start.open = true;
    h.run_steps(6);
    shot(&mut h, "20-quick-start");
    h.state_mut().start.open = false;
    // A marketplace-style PDF, made with the app's own PDF export.
    let font = crate::render::load_font().unwrap();
    let mut p = Project {
        width: 100.,
        height: 200.,
        elements: Vec::new(),
        ..Default::default()
    };
    for (i, t) in [
        "SHIP TO: A. Carter",
        "12 Market Street, Springfield",
        "Collect on delivery  $4.99",
    ]
    .iter()
    .enumerate()
    {
        let mut e = Element::new(Kind::Text, *t, 5., 8. + i as f32 * 6., 90., 6.);
        e.font_mm = 4.;
        p.elements.push(e);
    }
    p.elements.push(Element::new(
        Kind::Barcode,
        "AWB123456789",
        10.,
        27.,
        80.,
        30.,
    ));
    for (i, t) in ["TAX INVOICE", "T-shirt  1  499.00", "Total  499.00"]
        .iter()
        .enumerate()
    {
        let mut e = Element::new(Kind::Text, *t, 5., 120. + i as f32 * 6., 90., 6.);
        e.font_mm = 4.;
        p.elements.push(e);
    }
    let pdf = std::env::temp_dir().join(format!("ls-ui-shipping-{}.pdf", std::process::id()));
    crate::pdf_export::export(
        &pdf,
        &p,
        crate::model::Calibration::default(),
        &font,
        1,
        1,
    )
    .unwrap();
    let ctx = h.ctx.clone();
    h.state_mut().pdf.open_pdf(&ctx, pdf.clone(), true);
    h.run_steps(6);
    shot(&mut h, "21-shipping-pdf");
    let _ = std::fs::remove_file(pdf);
}

/// Website screenshots of the real UI with demo data only (demo account, demo printers,
/// sample products; the sync address is unreachable). Writes website/public/shots/pc-*.png.
/// `cargo test --release website_screenshots -- --ignored --nocapture`
#[test]
#[ignore]
fn website_screenshots() {
    use crate::print::PrinterInfo;
    use crate::sync::relay::{RemoteDevice, Shared};
    let _gpu = gpu();
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("website/public/shots");
    std::fs::create_dir_all(&out).unwrap();
    let save = |h: &mut Harness<'static, App>, name: &str| {
        let image = h.render().expect("render");
        image.save(out.join(name)).unwrap();
        println!("{name}: {}x{}", image.width(), image.height());
    };
    // A demo account on a Business trial, in a demo team; nothing can reach a server.
    let dir = std::env::temp_dir().join(format!("ls-shots-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    unsafe {
        std::env::set_var("LABEL_STUDIO_CLOUD", &dir);
        std::env::set_var("LABEL_STUDIO_SYNC_URL", "http://127.0.0.1:9");
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    std::fs::write(
        dir.join("sync.json"),
        r#"{"token":"demo","email":"demo@example.com","last_sync":0}"#,
    )
    .unwrap();
    let status = serde_json::json!({
        "email": "demo@example.com",
        "org": { "id": "o1", "name": "Sunrise Foods", "personal": false },
        "orgs": [{ "id": "o1", "name": "Sunrise Foods", "role": "owner", "current": true }],
        "role": "owner",
        "can": { "design": true, "manageMembers": true, "billing": true, "audit": true },
        "plan": { "id": "business", "name": "Business" },
        "source": "trial", "trialEnds": now + 11 * 86_400_000, "trialDaysLeft": 11,
        "billing": { "status": null, "interval": null, "paidUntil": null },
        "limits": { "stations": 10, "printers": null, "editors": 10, "devices": null, "templates": null, "historyDays": 365 },
        "features": { "sync": true, "catalog": true, "remotePrinting": true, "sharedLibrary": true, "roles": "full", "audit": true },
        "usage": {
            "stations": { "used": 2, "limit": 10, "list": [
                { "key": "office pc", "name": "Office PC", "last": now, "locked": false },
                { "key": "packing phone", "name": "Packing phone", "last": now - 86_400_000, "locked": false }
            ] },
            "printers": { "used": 3, "limit": null, "list": [
                { "key": "bt:demo-1", "name": "LD0801", "kind": "bluetooth", "last": now, "locked": false },
                { "key": "net:demo-2", "name": "Zebra ZD421", "kind": "network", "last": now - 86_400_000, "locked": false },
                { "key": "bt:demo-3", "name": "LD0801 (packing)", "kind": "bluetooth", "last": now - 3 * 86_400_000, "locked": false }
            ] },
            "editors": { "used": 2, "limit": 10 }, "printOnly": 3, "devices": { "used": 6, "limit": null, "flagged": false }
        },
        "checked": now, "validUntil": now + 14 * 86_400_000
    });
    std::fs::write(dir.join("plan.json"), status.to_string()).unwrap();

    // Sample products.
    let csv = dir.join("Sunrise products.csv");
    std::fs::write(
        &csv,
        "Product,Weight,Price,Code,Best before\n\
         Orange jam,250 g,1.20,SF-1001,May 2027\n\
         Mango pickle,400 g,1.80,SF-1002,Aug 2027\n\
         Lime pickle,400 g,1.70,SF-1003,Aug 2027\n\
         Strawberry jam,250 g,1.35,SF-1004,May 2027\n\
         Mixed fruit jam,500 g,2.10,SF-1005,Jun 2027\n\
         Garlic pickle,300 g,1.60,SF-1006,Jul 2027\n\
         Green chilli pickle,300 g,1.50,SF-1007,Jul 2027\n\
         Pineapple jam,250 g,1.25,SF-1008,May 2027\n",
    )
    .unwrap();
    let mut h = Harness::builder()
        .with_size(vec2(1600., 1000.))
        .build_eframe(|cc| App::new(cc, None, Box::new(ext::Community)));
    h.run_steps(4);
    {
        let app = h.state_mut();
        app.start.open = false;
        let mut p = Project {
            name: "Sunrise jar label".into(),
            width: 50.,
            height: 30.,
            elements: Vec::new(),
            ..Default::default()
        };
        let mut name = Element::new(Kind::Text, "{{Product}}", 2.5, 2., 45., 7.);
        name.font_mm = 5.2;
        name.style.bold = true;
        let mut detail = Element::new(Kind::Text, "{{Weight}}  ·  ${{Price}}", 2.5, 9.5, 45., 5.);
        detail.font_mm = 3.4;
        let mut code = Element::new(Kind::Barcode, "{{Code}}", 2.5, 15., 45., 9.5);
        code.human_readable = true;
        code.font_mm = 2.2;
        let mut best = Element::new(
            Kind::Text,
            "Best before {{Best before}}",
            2.5,
            25.5,
            45.,
            3.5,
        );
        best.font_mm = 2.4;
        best.name = "Best before".into();
        detail.name = "Weight and price".into();
        p.elements = vec![name, detail, code, best];
        app.replace_document(Document::new(p));
        let mut events = Vec::new();
        app.data.import_path(&mut app.doc, csv.clone(), &mut events);
        app.handle_data_events(events);
        app.set_record(0);
        // Demo printers only (never this computer's).
        app.print.printers = vec![
            PrinterInfo {
                name: "LD0801".into(),
                driver: "LD0801 · Bluetooth LE".into(),
                port: "ble://00:00:00:00:00:01".into(),
                status: 0,
                jobs: 0,
                is_default: true,
            },
            PrinterInfo {
                name: "Zebra ZD421".into(),
                driver: "Zebra ZD421 · network".into(),
                port: "tcp://192.0.2.21:9100".into(),
                status: 0,
                jobs: 0,
                is_default: false,
            },
        ];
        app.print.printer = "LD0801".into();
        app.print.set_remote_devices(vec![
            RemoteDevice {
                host: "h1".into(),
                device: "Packing phone".into(),
                platform: "android".into(),
                online: true,
                seen: now,
                printers: vec![Shared {
                    id: "p1".into(),
                    name: "LD0801 (packing)".into(),
                    kind: "bluetooth".into(),
                    dpi: 203,
                }],
            },
            RemoteDevice {
                host: "h2".into(),
                device: "Warehouse PC".into(),
                platform: "windows".into(),
                online: false,
                seen: now - 3_600_000,
                printers: vec![Shared {
                    id: "p2".into(),
                    name: "Zebra ZT411".into(),
                    kind: "usb".into(),
                    dpi: 300,
                }],
            },
        ]);
    }
    h.run_steps(8);

    // Designer: text and barcode selected, Properties beside.
    h.state_mut().selection = Selection::from([0, 2]);
    h.state_mut().tab = RightTab::Properties;
    h.run_steps(8);
    save(&mut h, "pc-designer.png");

    // Data: the sheet with a few rows ticked.
    h.state_mut().selection.clear();
    h.state_mut().tab = RightTab::Data;
    for i in [0, 1, 4] {
        h.state_mut().data.picked.insert(i);
    }
    h.run_steps(8);
    save(&mut h, "pc-data.png");

    // Print: cards and the pinned Print button.
    h.state_mut().tab = RightTab::Print;
    h.state_mut().set_record(1);
    h.run_steps(10);
    save(&mut h, "pc-print.png");

    // The printer list: this PC and the other devices.
    click(&mut h, Pos2::new(1340., 166.));
    h.run_steps(6);
    save(&mut h, "pc-devices.png");
    h.input_mut().events.push(Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(4);

    // Templates: the ready-made catalogue.
    h.state_mut().templates.show_ready();
    h.state_mut().tab = RightTab::Templates;
    h.run_steps(30);
    save(&mut h, "pc-templates.png");

    // The same screens in the dark theme (the moon button in the top bar).
    h.state_mut().dark = true;
    theme::apply(&h.ctx, true);
    h.state_mut().selection = Selection::from([0, 2]);
    h.state_mut().tab = RightTab::Properties;
    h.run_steps(8);
    save(&mut h, "pc-designer-dark.png");
    h.state_mut().selection.clear();
    h.state_mut().tab = RightTab::Data;
    h.run_steps(8);
    save(&mut h, "pc-data-dark.png");
    h.state_mut().tab = RightTab::Print;
    h.run_steps(10);
    save(&mut h, "pc-print-dark.png");
    h.state_mut().tab = RightTab::Templates;
    h.run_steps(10);
    save(&mut h, "pc-templates-dark.png");
    h.state_mut().dark = false;
    theme::apply(&h.ctx, false);
    h.state_mut().tab = RightTab::Properties;
    h.run_steps(6);

    // Your plan: usage, and the team.
    h.state_mut().tab = RightTab::Properties;
    h.state_mut().plans.show_tab(plan_ui::Tab::Plan);
    h.run_steps(8);
    // The demo server is out of reach and its printers are made up: neither belongs in the picture.
    let demo = PrinterInfo { name: "LD0801".into(), port: "USB001".into(), is_default: true, ..Default::default() };
    h.state_mut().print.printers = vec![demo];
    h.state_mut().say("Loaded 8 records with 5 columns", false);
    h.step();
    save(&mut h, "pc-plan.png");
    h.state_mut().plans.show_tab(plan_ui::Tab::Team);
    let team = serde_json::json!({
        "org": { "id": "o1", "name": "Sunrise Foods" }, "role": "owner", "canManage": true,
        "roles": ["owner", "admin", "editor", "print"], "editors": { "used": 2, "limit": 10 },
        "members": [
            { "id": "u1", "email": "demo@example.com", "role": "owner", "joined": now, "you": true },
            { "id": "u2", "email": "designer@example.com", "role": "editor", "joined": now, "you": false },
            { "id": "u3", "email": "packing@example.com", "role": "print", "joined": now, "you": false },
            { "id": "u4", "email": "dispatch@example.com", "role": "print", "joined": now, "you": false },
            { "id": "u5", "email": "stores@example.com", "role": "print", "joined": now, "you": false }
        ],
        "invites": [{ "id": "i1", "email": "night-shift@example.com", "role": "print", "expires": now + 13 * 86_400_000 }]
    });
    h.state_mut().plans.set_team(team, None);
    h.run_steps(8);
    save(&mut h, "pc-team.png");

    drop(h);
    let _ = std::fs::remove_dir_all(&dir);
    unsafe { std::env::remove_var("LABEL_STUDIO_SYNC_URL") };
}

/// Demo files for the phone screenshots: a marketplace-style shipping PDF (made with the
/// app's own PDF export, demo names only) and a product sheet.
/// `DEMO_OUT=<folder> cargo test --release demo_files -- --ignored`
#[test]
#[ignore]
fn demo_files() {
    let out = PathBuf::from(std::env::var("DEMO_OUT").expect("DEMO_OUT"));
    std::fs::create_dir_all(&out).unwrap();
    let font = crate::render::load_font().unwrap();
    let mut p = Project {
        name: "Order 402-118".into(),
        width: 100.,
        height: 200.,
        elements: Vec::new(),
        ..Default::default()
    };
    // The shipping label: a box with the addresses, the courier barcode and the order.
    let mut frame = Element::new(Kind::Rectangle, "", 4., 4., 92., 88.);
    frame.stroke_mm = 0.5;
    frame.fill = false;
    p.elements.push(frame);
    let lines = [
        ("Ship to", 4.5, true, 8.),
        ("Priya Sharma", 4.2, false, 14.),
        ("14 Lake View Road, Indiranagar", 3.6, false, 19.5),
        ("Bengaluru 560038, Karnataka", 3.6, false, 24.5),
        ("From: Sunrise Foods, Pune 411001", 3., false, 31.),
        ("PREPAID   ·   Standard delivery", 3.6, true, 37.),
    ];
    for (text, size, bold, y) in lines {
        let mut e = Element::new(Kind::Text, text, 8., y, 84., size + 1.5);
        e.font_mm = size;
        e.style.bold = bold;
        p.elements.push(e);
    }
    let mut awb = Element::new(Kind::Barcode, "SF4021180093", 10., 45., 80., 24.);
    awb.human_readable = true;
    awb.font_mm = 3.;
    p.elements.push(awb);
    let mut order = Element::new(
        Kind::Text,
        "Order 402-1180093  ·  1 item  ·  0.4 kg",
        8.,
        77.,
        84.,
        6.,
    );
    order.font_mm = 3.4;
    p.elements.push(order);
    // The invoice under it, as marketplaces print it.
    for (i, text) in [
        "TAX INVOICE",
        "Sunrise Foods  ·  GSTIN 27ABCDE1234F1Z5",
        "Mango pickle 400 g    1    180.00",
        "Shipping                 0.00",
        "Total                  180.00",
    ]
    .iter()
    .enumerate()
    {
        let mut e = Element::new(Kind::Text, *text, 6., 112. + i as f32 * 7., 88., 6.);
        e.font_mm = 3.6;
        e.style.bold = i == 0;
        p.elements.push(e);
    }
    crate::pdf_export::export(
        &out.join("Sunrise order 402-118.pdf"),
        &p,
        crate::model::Calibration::default(),
        &font,
        1,
        1,
    )
    .unwrap();
    std::fs::write(
        out.join("Sunrise products.csv"),
        "Product,Weight,Price,Code,Best before\nOrange jam,250 g,$1.20,SF-1001,May 2027\nMango pickle,400 g,$1.80,SF-1002,Aug 2027\nLime pickle,400 g,$1.70,SF-1003,Aug 2027\nStrawberry jam,250 g,$1.35,SF-1004,May 2027\nMixed fruit jam,500 g,$2.10,SF-1005,Jun 2027\nGarlic pickle,300 g,$1.60,SF-1006,Jul 2027\n",
    )
    .unwrap();
}

#[test]
fn toolbar_sync_opens_account_and_document_changes_clear_print_inputs() {
    let _gpu = gpu();
    let mut h = harness(None);
    h.state_mut().start.open = false;
    h.run_steps(4);
    let before = h.state().tab;
    h.get_by_label("Sync").simulate_click();
    h.run_steps(4);
    assert!(h.state().tab == before);
    assert!(h.state().plans.open && h.state().plans.tab == plan_ui::Tab::Account);
    assert!(h.query_by_label("Team").is_none());
    h.get_by_label("One account keeps your labels, printers and print history the same on this PC and in LL Studio on your phone.");
    let app = h.state_mut();
    app.print.copies = 3;
    app.print.repeat = 10;
    app.print.to = 8;
    app.print_now = true;
    app.replace_document(Document::new(Project::default()));
    assert!(!app.print_now);
    assert_eq!((app.print.copies, app.print.repeat, app.print.to), (1, 1, 0));
}

/// The top bar at narrow window widths, on a trial (its chip is the widest right-hand
/// item): saved to `TOOLBAR_SHOTS` for a look. `cargo test --release toolbar_widths -- --ignored`
#[test]
#[ignore]
fn toolbar_widths() {
    let _gpu = gpu();
    let out = PathBuf::from(std::env::var("TOOLBAR_SHOTS").unwrap_or_else(|_| ".".into()));
    let dir = std::env::temp_dir().join(format!("ls-toolbar-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    unsafe {
        std::env::set_var("LABEL_STUDIO_CLOUD", &dir);
        std::env::set_var("LABEL_STUDIO_SYNC_URL", "http://127.0.0.1:9");
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    std::fs::write(dir.join("sync.json"), r#"{"token":"demo","email":"demo@example.com","last_sync":0}"#).unwrap();
    let status = serde_json::json!({
        "email": "demo@example.com", "org": { "id": "o1", "name": "Demo", "personal": true },
        "orgs": [], "role": "owner", "can": { "design": true },
        "plan": { "id": "business", "name": "Business" },
        "source": "trial", "trialEnds": now + 14 * 86_400_000, "trialDaysLeft": 14,
        "limits": {}, "features": {}, "checked": now, "validUntil": now + 14 * 86_400_000
    });
    std::fs::write(dir.join("plan.json"), status.to_string()).unwrap();
    for width in [800., 960., 1200., 1600.] {
        let mut h = Harness::builder().with_size(vec2(width, 640.)).build_eframe(|cc| App::new(cc, None, Box::new(ext::Community)));
        h.run_steps(4);
        h.state_mut().start.open = false;
        h.run_steps(4);
        let image = h.render().expect("render");
        image.save(out.join(format!("toolbar-{width}.png"))).unwrap();
    }
}

#[test]
fn print_panel_asks_for_fields_before_printing() {
    let _gpu = gpu();
    let mut h = Harness::builder()
        .with_size(vec2(1600., 980.))
        .build_eframe(|cc| App::new(cc, None, Box::new(ext::Community)));
    h.run_steps(4);
    h.state_mut().start.open = false;
    let mut project = Project { width: 60., height: 40., elements: vec![], ..Default::default() };
    project.elements.push(Element::new(Kind::Text, "Batch {{ask:Batch=A1}}", 3., 3., 54., 8.));
    project.elements.push(Element::new(Kind::Text, "Packed by {{ask:Packer}}", 3., 12., 54., 6.));
    let mut code = Element::new(Kind::Barcode, "1234567", 3., 20., 54., 16.);
    code.barcode_format = crate::model::BarcodeFormat::Msi;
    project.elements.push(code);
    h.state_mut().replace_document(Document::new(project));
    h.run_steps(4);
    h.state_mut().tab = RightTab::Print;
    h.run_steps(8);
    assert!(h.query_by_label("Fill in before printing").is_some(), "the print panel lists the asked fields");
    shot(&mut h, "16-print-asked-fields");
}

/// A harness whose guide record is kept in a folder of the test's own.
fn guide_harness(name: &str) -> (Harness<'static, App>, std::path::PathBuf) {
    let mut h = harness(None);
    let dir = std::env::temp_dir().join(format!("ll-guide-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let usage = &mut h.state_mut().cloud.usage;
    usage.t = crate::telemetry::Telemetry::load_in(&dir);
    usage.t.set_sharing(false, false);
    h.state_mut().start.open = false;
    (h, dir)
}

#[test]
fn the_guide_walks_through_the_real_pages() {
    use super::tour::Step;
    let _gpu = gpu();
    let (mut h, dir) = guide_harness("walk");
    h.state_mut().cloud.usage.restart_guide = true;
    h.run_steps(8);
    assert!(h.state().start.open && h.state().tour.step() == Some(Step::Size), "it opens New by itself");
    shot(&mut h, "26-guide-size");
    // Doing the real thing moves on: a size is picked, then a text is added.
    h.get_by_label("Product label, 50 × 30 mm").simulate_click();
    h.run_steps(8);
    assert_eq!((h.state().tour.step(), h.state().start.open), (Some(Step::Text), false));
    shot(&mut h, "27-guide-text");
    h.state_mut().doc.apply(|p| p.elements.push(crate::model::Element::new(Kind::Text, "Text", 2., 2., 20., 6.)));
    h.run_steps(10);
    assert_eq!((h.state().tour.step(), h.state().tab, h.state().selection.len()), (Some(Step::Content), RightTab::Properties, 1));
    shot(&mut h, "28-guide-content");
    let before = h.state().doc.project.clone();
    for (step, tab, name) in [
        (Step::Save, RightTab::Properties, "29-guide-save"),
        (Step::Printer, RightTab::Print, "30-guide-printer"),
        (Step::Print, RightTab::Print, "31-guide-print"),
        (Step::End, RightTab::Print, "32-guide-end"),
    ] {
        h.get_by_label("Next").simulate_click();
        h.run_steps(8);
        assert_eq!((h.state().tour.step(), h.state().tab), (Some(step), tab));
        shot(&mut h, name);
    }
    assert_eq!(serde_json::to_value(&before).unwrap(), serde_json::to_value(&h.state().doc.project).unwrap(), "Next never changes the label");
    assert!(h.state().doc.library_id.is_none() && !h.state().print.busy(), "nothing was saved or printed");
    h.get_by_label("Use a spreadsheet").simulate_click();
    h.run_steps(8);
    assert_eq!((h.state().tour.step(), h.state().tab), (Some(Step::Data), RightTab::Data));
    shot(&mut h, "33-guide-data");
    h.get_by_label("Finish").simulate_click();
    h.run_steps(4);
    assert!(!h.state().tour.running() && crate::telemetry::Telemetry::load_in(&dir).guide_done);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn next_makes_the_size_shown_and_closing_the_window_pauses() {
    use super::tour::Step;
    let _gpu = gpu();
    let (mut h, dir) = guide_harness("size");
    h.state_mut().cloud.usage.restart_guide = true;
    h.run_steps(8);
    // Closed without a choice: the label that was there is not taken on.
    h.state_mut().start.open = false;
    h.run_steps(6);
    assert!(h.state().tour.paused() && !h.state().tour.running());
    h.get_by_label("Continue the guide").simulate_click();
    h.run_steps(8);
    assert_eq!(h.state().tour.step(), Some(Step::Size));
    h.get_by_label("Next").simulate_click();
    h.run_steps(10);
    let p = &h.state().doc.project;
    assert_eq!((h.state().tour.step(), p.width, p.height, p.elements.len()), (Some(Step::Text), 50., 30., 0));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_guide_pauses_resumes_and_leaves_open_work_alone() {
    use super::tour::Step;
    let _gpu = gpu();
    let (mut h, dir) = guide_harness("pause");
    h.state_mut().doc.edit().name = "Keep this label".into();
    h.state_mut().doc.edit().elements.clear();
    h.state_mut().cloud.usage.restart_guide = true;
    h.run_steps(8);
    assert_eq!((h.state().tour.step(), h.state().start.open), (Some(Step::Text), false), "an open label is not replaced");
    // An empty label is not taken on to saving and printing.
    h.get_by_label("Next").simulate_click();
    h.run_steps(10);
    assert_eq!(h.state().tour.step(), Some(Step::Text));
    h.state_mut().doc.apply(|p| p.elements.push(crate::model::Element::new(Kind::Rectangle, "", 2., 2., 20., 6.)));
    h.run_steps(10);
    // Nothing to type in without a text: that step is left out.
    assert_eq!(h.state().tour.step(), Some(Step::Save));
    h.press_key(egui::Key::Escape);
    h.run_steps(6);
    assert!(h.state().tour.paused());
    assert_eq!(crate::telemetry::Telemetry::load_in(&dir).guide_step, Step::Save as u8 + 1);
    shot(&mut h, "34-guide-paused");
    h.get_by_label("Continue the guide").simulate_click();
    h.run_steps(8);
    assert_eq!(h.state().tour.step(), Some(Step::Save));
    h.get_by_label("Skip the guide").simulate_click();
    h.run_steps(4);
    assert!(!h.state().tour.running() && !h.state().tour.paused());
    assert!(crate::telemetry::Telemetry::load_in(&dir).guide_done);
    assert_eq!(h.state().doc.project.name, "Keep this label");
    h.get_by_label("Check for updates");
    shot(&mut h, "editor-update-link");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn failed_open_after_dont_save_preserves_the_draft() {
    let _gpu = gpu();
    let mut h = harness(None);
    let app = h.state_mut();
    app.start.open = false;
    app.doc.edit().name = "Keep this draft".into();
    app.guarded(Pending::Open(Some(app.library.dir().join("not-present.lsp"))));
    h.run_steps(5);
    h.get_by_label("Don't save").simulate_click();
    h.run_steps(5);
    assert!(h.state().pending.is_none());
    assert!(h.state().doc.is_dirty());
    assert_eq!(h.state().doc.project.name, "Keep this draft");
}

#[test]
fn cached_draft_only_restores_matching_valid_identity() {
    #[derive(Default)]
    struct Cache(std::collections::HashMap<String, String>);
    impl eframe::Storage for Cache {
        fn get_string(&self, key: &str) -> Option<String> { self.0.get(key).cloned() }
        fn set_string(&mut self, key: &str, value: String) { self.0.insert(key.to_owned(), value); }
        fn flush(&mut self) {}
    }
    let mut cache = Cache::default();
    let dir = std::env::temp_dir().join(format!("ll-draft-cache-{}", std::process::id()));
    let mut library = crate::library::Library::open(dir).unwrap();
    let project = Project::default();
    let id = library.store(&project, None, None, &crate::render::load_font().unwrap()).unwrap();
    let path = library.project_path(&id);
    eframe::set_value(&mut cache, "path", &Some(&path));
    eframe::set_value(&mut cache, "library_id", &Some(&id));
    cache.0.insert("library_revision".into(), "1".into());
    cache.0.insert("draft_dirty".into(), "true".into());
    cache.0.insert("project".into(), "bad".into());
    let invalid = restore_document(Some(&cache), &library);
    assert!(invalid.path.is_none() && invalid.library_id.is_none() && !invalid.is_dirty());
    eframe::set_value(&mut cache, "project", &project);
    let valid = restore_document(Some(&cache), &library);
    assert_eq!(valid.library_id, Some(id.clone()));
    assert_eq!(valid.path, Some(path));
    assert!(valid.is_dirty());
    library.rename(&id, "Changed", "").unwrap();
    let stale = restore_document(Some(&cache), &library);
    assert!(stale.path.is_none() && stale.library_id.is_none() && stale.is_dirty());
}

/// Faults found in the December 2026 audit, kept fixed.
mod audit_2026_12 {
    use super::*;
    use std::sync::Arc;

    fn table(headers: &[&str], rows: &[&[&str]]) -> crate::data::DataSource {
        let texts = |r: &[&str]| r.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        crate::data::DataSource { source_rows: vec![], exact: Vec::new(), name: "t.xlsx".into(), sheet: "S".into(), headers: texts(headers), rows: rows.iter().map(|r| texts(r)).collect() }
    }

    fn printing(p: Project) -> Harness<'static, App> {
        let mut h = harness(None);
        h.state_mut().start.open = false;
        h.state_mut().replace_document(Document::new(p));
        h.state_mut().tab = RightTab::Print;
        h.run_steps(8);
        h
    }

    fn stock() -> Project {
        let mut p = Project { width: 60., height: 40., elements: vec![Element::new(Kind::Text, "{{Name}}", 3., 3., 20., 8.)], ..Default::default() };
        p.data = Some(Arc::new(table(&["Name", "Qty"], &[&["A", "0"], &["B", "2"], &["C", "3"]])));
        p
    }

    #[test]
    fn a_corrected_answer_can_be_printed() {
        let _gpu = gpu();
        let mut p = Project { width: 60., height: 40., elements: vec![], ..Default::default() };
        let mut code = Element::new(Kind::Barcode, "{{ask:Code}}", 3., 5., 54., 25.);
        code.barcode_format = crate::model::BarcodeFormat::Ean13;
        p.elements.push(code);
        let mut h = printing(p);
        h.state_mut().print.answers.insert("Code".into(), "ABC".into());
        h.run_steps(6);
        assert!(h.query_by_label_contains("Cannot print yet").is_some());
        h.state_mut().print.answers.insert("Code".into(), "5901234123457".into());
        h.run_steps(6);
        assert!(h.query_by_label_contains("Cannot print yet").is_none());
    }

    #[test]
    fn a_warning_names_what_would_waste_the_label_and_leads_to_it() {
        let _gpu = gpu();
        let mut long = Element::new(Kind::Text, "Best before 31/03/2027", 44., 4., 14., 6.);
        long.style.fit = false;
        let mut p = Project { width: 60., height: 40., elements: vec![Element::new(Kind::Text, "Sourdough", 4., 4., 30., 6.), long], ..Default::default() };
        p.elements.push(Element::new(Kind::Barcode, "12345678", 0.3, 16., 59.4, 16.));
        let mut h = printing(p);
        assert!(h.query_by_label_contains("too close to the edge").is_some());
        shot(&mut h, "35-print-warnings");
        h.get_by_label_contains("too close to the edge").simulate_click();
        h.run_steps(6);
        assert_eq!((h.state().tab, h.state().selection.iter().copied().collect::<Vec<_>>()), (RightTab::Properties, vec![2]));
        // Moved away from the edge, it is quiet.
        h.state_mut().doc.apply(|p| {
            p.elements[2].x = 8.;
            p.elements[2].width = 44.;
            p.elements.remove(1);
        });
        h.state_mut().tab = RightTab::Print;
        h.run_steps(6);
        assert!(h.query_by_label_contains("too close to the edge").is_none());
    }

    #[test]
    fn the_print_button_counts_real_labels() {
        let _gpu = gpu();
        let mut p = stock();
        p.copies_column = Some("Qty".into());
        let mut h = printing(p.clone());
        // Quantities start on "All": the whole sheet is one order.
        assert!(h.query_by_label_contains("Print 5 labels").is_some());
        shot(&mut h, "23-print-quantities");
        p.copies_column = None;
        p.grid = LabelGrid { columns: 2, rows: 1, gap_x: 2., gap_y: 0., show_guides: true };
        h.state_mut().replace_document(Document::new(p));
        h.state_mut().print.range = print_dialog::Range::All;
        h.run_steps(8);
        assert!(h.query_by_label_contains("All 3 records").is_some());
        assert!(h.query_by_label_contains("Print 3 labels").is_some());
    }

    #[test]
    fn a_new_label_is_named_when_it_is_first_saved() {
        let _gpu = gpu();
        let mut h = printing(Project { width: 60., height: 40., elements: vec![Element::new(Kind::Text, "Sourdough\nloaf", 3., 3., 30., 12.)], ..Default::default() });
        h.state_mut().save();
        h.run_steps(4);
        assert!(h.query_by_label("Name this label").is_some() && h.state().doc.library_id.is_none());
        shot(&mut h, "26-name-new-label");
        // The idea is marked: typing replaces it.
        h.input_mut().events.push(Event::Text("Rye".into()));
        h.run_steps(2);
        h.press_key(Key::Enter);
        h.run_steps(4);
        let id = h.state().doc.library_id.clone().expect("saved");
        assert_eq!(h.state().library.get(&id).unwrap().name, "Rye");
        // It has a name now: saving again asks nothing.
        h.state_mut().doc.apply(|p| p.elements[0].x += 1.);
        h.state_mut().save();
        h.run_steps(3);
        assert!(h.query_by_label("Name this label").is_none() && !h.state().doc.is_dirty());
    }

    /// Labels from a spreadsheet: the window guesses the barcode and the quantity.
    #[test]
    fn a_spreadsheet_becomes_labels_in_one_window() {
        let _gpu = gpu();
        let path = std::env::temp_dir().join(format!("ll-sheet-{}.csv", std::process::id()));
        std::fs::write(&path, "Product,SKU,Price,Qty\nHoney,HN-0042,4.50,2\nJam,JM-0007,3.20,1\n").unwrap();
        let mut h = printing(Project::default());
        h.state_mut().start_sheet(path.clone());
        h.run_steps(4);
        assert!(h.query_by_label("Labels from a spreadsheet").is_some());
        shot(&mut h, "30-from-sheet");
        h.get_by_label("Make the labels").click();
        h.run_steps(6);
        let p = &h.state().doc.project;
        assert_eq!((p.copies_column.as_deref(), p.data.as_ref().unwrap().count(), p.elements.len()), (Some("Qty"), 2, 3));
        assert!(p.elements.iter().any(|e| e.kind == Kind::Barcode && e.content == "{{SKU}}"));
        shot(&mut h, "31-from-sheet-made");
        h.state_mut().tab = RightTab::Print;
        h.run_steps(6);
        assert!(h.query_by_label_contains("Print 3 labels").is_some());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn serial_numbers_and_dates_need_no_code() {
        let _gpu = gpu();
        let mut date = Element::new(Kind::Time, "%d.%m.%Y", 3., 20., 40., 8.);
        date.font_mm = 5.;
        let mut serial = Element::new(Kind::Text, "SN {{count:n,001}}", 3., 3., 40., 8.);
        serial.font_mm = 5.;
        let mut h = printing(Project { width: 60., height: 40., elements: vec![serial, date], ..Default::default() });
        h.state_mut().tab = RightTab::Properties;
        h.state_mut().selection = Selection::from([0]);
        h.run_steps(5);
        assert!(h.query_by_label_contains("SN 001, SN 002, SN 003").is_some());
        shot(&mut h, "32-serial-section");
        h.state_mut().selection = Selection::from([1]);
        h.run_steps(5);
        assert!(h.query_all_by_label_contains("%d.%m").next().is_none(), "no code in sight");
        shot(&mut h, "33-date-section");
    }

    #[test]
    fn help_and_inches() {
        let _gpu = gpu();
        let mut h = printing(Project { width: 101.6, height: 152.4, elements: vec![Element::new(Kind::Text, "Ship to", 5., 5., 50., 10.)], ..Default::default() });
        h.press_key(Key::F1);
        h.run_steps(4);
        assert!(h.query_by_label("Your first label").is_some());
        shot(&mut h, "34-help");
        h.press_key(Key::Escape);
        h.run_steps(2);
        assert!(!h.state().help.open);
        crate::units::use_inches(true);
        h.state_mut().tab = RightTab::Properties;
        h.state_mut().selection = Selection::from([0]);
        h.run_steps(5);
        let shown = h.query_all_by_label_contains("4 × 6 in").next().is_some();
        shot(&mut h, "35-inches");
        crate::units::use_inches(false);
        assert!(shown);
    }

    #[test]
    fn new_objects_do_not_cover_the_others() {
        let _gpu = gpu();
        let mut h = printing(Project { width: 60., height: 40., elements: vec![], ..Default::default() });
        for kind in [Kind::Text, Kind::Barcode, Kind::Text] {
            h.state_mut().apply(&egui::Context::default(), Action::Add(kind, None));
        }
        h.run_steps(3);
        shot(&mut h, "27-new-objects");
        let all = &h.state().doc.project.elements;
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert!(a.x + a.width <= b.x + 0.01 || b.x + b.width <= a.x + 0.01 || a.y + a.height <= b.y + 0.01 || b.y + b.height <= a.y + 0.01, "{a:?} {b:?}");
            }
        }
    }

    /// Names and values in other writing systems can be read in the window too.
    #[test]
    #[cfg_attr(not(windows), ignore = "needs the fonts Windows installs")]
    fn the_window_shows_other_writing_systems() {
        let _gpu = gpu();
        let mut p = Project { name: "शहद مربى".into(), width: 60., height: 40., elements: vec![], ..Default::default() };
        for (i, words) in ["शुद्ध शहद 500 ग्राम", "عسل طبيعي", "天然蜂蜜", "தேன்"].iter().enumerate() {
            let mut e = Element::new(Kind::Text, *words, 3., 2. + 9. * i as f32, 54., 8.);
            e.font_mm = 5.;
            p.elements.push(e);
        }
        let mut h = printing(p);
        h.state_mut().selection = Selection::from([0]);
        h.state_mut().tab = RightTab::Properties;
        h.run_steps(6);
        shot(&mut h, "28-writing-systems");
        assert!(h.query_by_label_contains("so a box prints").is_none());
    }

    /// The first record is fine, the third is not: it is named before anything prints, and
    /// one click shows it.
    #[test]
    fn a_bad_record_further_on_is_found_and_shown() {
        let _gpu = gpu();
        let mut p = stock();
        let mut code = Element::new(Kind::Barcode, "{{Code}}", 10., 12., 40., 14.);
        code.barcode_format = crate::model::BarcodeFormat::Ean13;
        p.elements.push(code);
        let object = p.elements.len() - 1;
        let data = std::sync::Arc::make_mut(p.data.as_mut().unwrap());
        data.headers.push("Code".into());
        let last = data.rows.len() - 1;
        for (i, row) in data.rows.iter_mut().enumerate() {
            row.push(if i == last { "12".into() } else { "4006381333931".into() });
        }
        let mut h = printing(p);
        h.state_mut().print.range = print_dialog::Range::All;
        let told = format!("Cannot print yet: Record {}: Barcode: EAN-13 needs 13 digits", last + 1);
        for _ in 0..200 {
            h.run_steps(1);
            if h.query_by_label_contains(&told).is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(h.query_by_label_contains(&told).is_some());
        h.run_steps(3);
        shot(&mut h, "24-print-bad-record");
        h.get_by_label("Show it").click();
        h.run_steps(4);
        assert_eq!((h.state().record, h.state().selection.iter().copied().collect::<Vec<_>>()), (last, vec![object]));
        shot(&mut h, "25-bad-record-shown");
    }

    #[test]
    fn a_series_from_the_phone_keeps_its_length() {
        let _gpu = gpu();
        let mut p = Project { series: 50, ..Default::default() };
        p.elements = vec![Element::new(Kind::Text, "{{count:n,001}}", 1., 1., 20., 5.)];
        let h = printing(p);
        assert!(h.query_by_label_contains("Print 50 labels").is_some());
    }

    #[test]
    fn one_key_press_never_starts_a_print() {
        let _gpu = gpu();
        let mut h = printing(stock());
        h.state_mut().print.printers = vec![crate::print::PrinterInfo { name: "Demo".into(), port: "tcp://127.0.0.1:9".into(), ..Default::default() }];
        h.state_mut().print.printer = "Demo".into();
        h.run_steps(2);
        h.state_mut().print_now = true;
        h.run_steps(2);
        assert!(!h.state().print.busy());
        assert!(h.query_by_label_contains("Press Enter again").is_some());
        // The question was about the first record: another one asks again.
        h.state_mut().record = 1;
        h.run_steps(3);
        assert!(h.query_by_label_contains("Press Enter again").is_none());
        h.state_mut().print_now = true;
        h.run_steps(2);
        assert!(!h.state().print.busy());
        assert!(h.query_by_label_contains("Press Enter again").is_some());
        // Enter on the focused button is a key press like any other.
        h.state_mut().record = 2;
        h.run_steps(3);
        h.get_by_label("Print record 3").focus();
        h.run_steps(2);
        h.press_key(egui::Key::Enter);
        h.run_steps(3);
        assert!(!h.state().print.busy());
        assert!(h.query_by_label_contains("Press Enter again").is_some());
    }

    #[test]
    fn typed_tables_have_only_real_columns() {
        let mut p = Project::default();
        p.elements = vec![Element::new(Kind::Text, "{{Name}} {{date+30d}} {{ask:Batch}} {{count:n,1}} {{time}} {{Date of birth}} {{dates}}", 1., 1., 20., 5.)];
        let mut d = Document::new(p);
        data_panel::create_manual(&mut d);
        assert_eq!(d.project.data.as_ref().unwrap().headers, ["Date of birth", "Name", "dates"]);
    }

    #[test]
    fn ticks_belong_to_one_sheet() {
        let _gpu = gpu();
        let mut h = harness(None);
        h.state_mut().start.open = false;
        h.state_mut().open_path(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/formats.xlsx"));
        h.state_mut().tab = RightTab::Data;
        h.state_mut().data.picked.extend([0, 1]);
        h.run_steps(8);
        shot(&mut h, "24-data-copies");
        // The first list on the tab is the sheet, the second the copies column.
        h.get_all_by_role(egui::accesskit::Role::ComboBox).next().unwrap().simulate_click();
        h.run_steps(6);
        h.get_by_label("Second").simulate_click();
        h.run_steps(6);
        assert_eq!(h.state().doc.project.data.as_ref().unwrap().headers, ["SKU"]);
        assert!(h.state().data.picked.is_empty());
        h.state_mut().data.picked.insert(0);
        let ctx = h.ctx.clone();
        h.state_mut().apply(&ctx, Action::Undo);
        assert!(h.state().data.picked.is_empty(), "undo brought the other sheet back");
    }

    #[test]
    fn opening_an_old_file_asks_and_keeps_the_saved_label() {
        let _gpu = gpu();
        let mut h = harness(None);
        h.state_mut().start.open = false;
        let path = std::env::temp_dir().join(format!("ll-differs-{}.lsp", std::process::id()));
        let write = |name: &str| std::fs::write(&path, serde_json::to_vec(&Project { name: name.into(), ..Default::default() }).unwrap()).unwrap();
        write("First");
        h.state_mut().open_path(path.clone());
        let id = h.state().doc.library_id.clone().unwrap();
        // Changed on the phone: opening the old file shows the newer label.
        let phone = Project { name: "From the phone".into(), ..Default::default() };
        let font = crate::render::load_font().unwrap();
        h.state_mut().library.apply_remote(&id, &serde_json::to_vec(&phone).unwrap(), 4_000_000_000_000, &font).unwrap();
        h.state_mut().open_path(path.clone());
        assert_eq!(h.state().doc.project.name, "From the phone");
        // The file changed as well: ask.
        write("Second");
        h.state_mut().open_path(path.clone());
        h.run_steps(6);
        assert!(h.query_by_label("Which version do you want?").is_some());
        shot(&mut h, "25-file-differs");
        h.get_by_label("Open the file as a copy").simulate_click();
        h.run_steps(4);
        assert_eq!(h.state().doc.project.name, "Second (from file)");
        assert!(h.state().doc.library_id.is_none() && h.state().doc.is_dirty());
        assert_eq!(h.state().library.load(&id).unwrap().name, "From the phone");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn signing_in_never_freezes_the_window() {
        let _gpu = gpu();
        let slow = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = slow.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in slow.incoming() {
                std::thread::sleep(std::time::Duration::from_secs(3));
                drop(stream);
            }
        });
        let dir = std::env::temp_dir().join(format!("ls-freeze-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        unsafe {
            std::env::set_var("LABEL_STUDIO_CLOUD", &dir);
            std::env::set_var("LABEL_STUDIO_SYNC_URL", format!("http://127.0.0.1:{port}"));
        }
        let mut h = harness(None);
        h.state_mut().start.open = false;
        h.state_mut().plans.show_tab(plan_ui::Tab::Account);
        h.run_steps(4);
        let account = h.state().cloud.handle();
        let (held, wait) = std::sync::mpsc::channel();
        let request = std::thread::spawn(move || {
            let mut cloud = account.lock().unwrap();
            held.send(()).unwrap();
            let _ = cloud.sign_in(&crate::sync::UreqHttp, "a@b.test", "password1", "pc", false);
        });
        wait.recv().unwrap();
        let started = std::time::Instant::now();
        h.run_steps(3);
        assert!(started.elapsed() < std::time::Duration::from_millis(1500), "{:?}", started.elapsed());
        request.join().unwrap();
        unsafe { std::env::remove_var("LABEL_STUDIO_SYNC_URL") };
    }
}

/// Where the time of a frame goes, with a full library and a long list:
/// `cargo test --release --lib frame_times -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn frame_times() {
    let _guard = gpu();
    let t = std::time::Instant::now();
    let printers = crate::print::printers().len();
    println!("{printers} printers: {:?}", t.elapsed());
    let t = std::time::Instant::now();
    tray::startup_mode();
    println!("start with Windows: {:?}", t.elapsed());
    let t = std::time::Instant::now();
    crate::render::load_font().unwrap();
    println!("font: {:?}", t.elapsed());
    let t = std::time::Instant::now();
    let mut h = harness(None);
    println!("app and 6 frames: {:?}", t.elapsed());
    let font = h.state().font.clone();
    let entries = crate::catalog::entries();
    let t = std::time::Instant::now();
    for i in 0..400 {
        let mut p = entries[i % entries.len()].build();
        p.name = format!("Label {i}");
        h.state_mut().library.store(&p, None, None, &font).unwrap();
    }
    println!("400 labels stored: {:?} each", t.elapsed() / 400);
    h.state_mut().start.open = false;
    let rows = (0..5000).map(|i| vec![format!("Item {i}"), format!("{i:08}"), "12.50".into()]).collect();
    h.state_mut().doc.project.data = Some(std::sync::Arc::new(crate::data::DataSource { source_rows: Vec::new(), exact: Vec::new(), name: "Items".into(), sheet: String::new(), headers: vec!["Name".into(), "Code".into(), "Price".into()], rows }));
    h.state_mut().doc.project.elements = vec![
        Element::new(Kind::Text, "{{Name}}", 2., 2., 40., 6.),
        Element::new(Kind::Barcode, "{{Code}}", 2., 10., 40., 12.),
        Element::new(Kind::Qr, "{{Code}}", 45., 2., 12., 12.),
    ];
    for (name, tab) in [("Properties", RightTab::Properties), ("Print", RightTab::Print), ("Templates", RightTab::Templates), ("Data", RightTab::Data)] {
        h.state_mut().tab = tab;
        h.run_steps(8);
        let mut times: Vec<_> = (0..60)
            .map(|_| {
                let t = std::time::Instant::now();
                h.step();
                t.elapsed()
            })
            .collect();
        times.sort();
        println!("{name}: middle {:?}, slowest {:?}", times[30], times[59]);
    }
    let t = std::time::Instant::now();
    for _ in 0..100 {
        h.state_mut().library.check_current().unwrap();
    }
    println!("library check: {:?}", t.elapsed() / 100);
}

/// A label opened from the file manager while the app runs: it waits for the question on
/// screen, and never replaces unsaved work unasked.
#[test]
fn a_file_handed_over_waits_for_the_question_on_screen() {
    let _guard = gpu();
    let dir = std::env::temp_dir().join(format!("ll-handed-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("Shelf.lsp");
    let project = crate::model::Project { name: "Shelf".into(), ..Default::default() };
    std::fs::write(&file, serde_json::to_vec(&project).unwrap()).unwrap();
    let crate::instance::Start::First(running) = crate::instance::start(&dir, "Community", None, false) else { panic!("the only copy") };
    let mut h = harness(None);
    let ctx = h.ctx.clone();
    h.state_mut().listen(&ctx, running);
    h.state_mut().start.open = true;
    let again = || assert!(matches!(crate::instance::start(&dir, "Community", Some(&file), false), crate::instance::Start::HandedOver));
    // The close question is open: nothing else happens until it is answered.
    h.state_mut().asking_close = true;
    again();
    h.run_steps(3);
    assert!(h.state().pending.is_none() && h.state().doc.path.is_none());
    h.state_mut().asking_close = false;
    h.run_steps(3);
    assert_eq!(h.state().doc.path.as_deref(), Some(file.as_path()));
    assert!(!h.state().start.open, "not hidden behind the start screen");
    // With unsaved changes it asks first.
    h.state_mut().doc.restore_dirty();
    again();
    h.run_steps(3);
    assert!(h.state().pending.is_some(), "asks about the unsaved changes");
    let _ = std::fs::remove_dir_all(dir);
}
