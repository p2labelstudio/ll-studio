//! Label Studio desktop editor.
mod add_printer;
mod canvas;
mod cloud;
mod data_panel;
mod document;
pub mod ext;
mod font_library;
mod usage;
mod google;
mod help;
mod inspector;
mod pace;
mod pdf_window;
mod plan_ui;
mod print_dialog;
mod record_search;
mod relay;
mod shared_ui;
mod sheet_window;
mod sidebar;
mod start;
mod templates;
pub mod theme;
mod tour;
mod tray;
mod update_ui;
#[cfg(test)]
mod ui_tests;

use crate::fonts::LabelFont;
use canvas::Canvas;
use data_panel::{DataEvent, DataPanel};
use document::{AlignTo, Document, Order, Selection};
use eframe::egui::{self, vec2, Key, KeyboardShortcut, Modifiers, RichText};
use inspector::Inspector;
use crate::library::{self, FileState, Library};
use crate::{
    formats::{self, Format},
    model::{Element, Kind, LabelGrid, Project, ShapeKind},
    render,
};
use print_dialog::PrintDialog;
use sidebar::Sidebar;
use start::{StartChoice, StartDialog};
use std::path::PathBuf;
use templates::{TemplateEvent, TemplatesPanel};

/// Editions may require a signed-in account; UI tests always run signed out.
const SIGN_IN_GATE: bool = !cfg!(test);

/// What extensions see of the account this frame (borrows only the cloud panel, so the
/// extension itself can be borrowed mutably alongside).
fn ext_cx<'a>(
    cloud: &'a cloud::CloudPanel,
    ctx: &'a egui::Context,
    handle: &'a std::sync::Arc<std::sync::Mutex<crate::sync::Cloud>>,
) -> ext::Cx<'a> {
    ext::Cx {
        ctx,
        cloud: handle,
        plan: cloud.plan(),
        details: cloud.plan_details(),
        signed_in: cloud.signed_in(),
    }
}

const CLIPBOARD_PREFIX: &str = "LabelStudio/elements:";

#[derive(Clone)]
pub enum Action {
    New,
    Open,
    Save,
    SaveAs,
    Print,
    Undo,
    Redo,
    Copy,
    Cut,
    Paste,
    Duplicate,
    Delete,
    SelectAll,
    Deselect,
    Group,
    Ungroup,
    Align(AlignTo),
    Distribute(bool),
    Rotate(bool),
    Order(Order),
    ToggleLock,
    Nudge(f32, f32),
    Add(Kind, Option<String>),
    AddShape(ShapeKind),
    /// A border around each label of the row, or the whole label.
    AddBorder(crate::borders::BorderStyle),
    Fit,
    ZoomIn,
    ZoomOut,
    ActualSize,
    CopyFirstSection,
    NextRecord,
    PreviousRecord,
}

#[derive(PartialEq, Clone, Copy, Debug)]
enum RightTab {
    Properties,
    Data,
    Print,
    Templates,
}

enum Pending {
    New,
    Template(String),
    /// A ready-made template, opened as a new unsaved label.
    Catalog(String),
    Open(Option<PathBuf>),
    Close,
}

/// A file and the saved label made from it that were both changed since.
struct FileDiffers {
    path: PathBuf,
    project: Project,
    id: String,
}

struct Message {
    text: String,
    error: bool,
    at: std::time::Instant,
    /// The label's state it was said about: "Saved" is over once something changed.
    generation: u64,
}

impl Message {
    /// Whether it still says something true: news goes after a while or with the next change,
    /// a problem stays longer.
    fn over(&self, generation: u64) -> bool {
        let age = self.at.elapsed().as_secs();
        if self.error { age > 30 && generation != self.generation || age > 120 } else { age > 20 || age > 1 && generation != self.generation }
    }
}

pub struct App {
    doc: Document,
    selection: Selection,
    /// The selection at the end of the last frame, to notice newly selected objects.
    seen_selection: Selection,
    canvas: Canvas,
    inspector: Inspector,
    sidebar: Sidebar,
    data: DataPanel,
    print: PrintDialog,
    start: StartDialog,
    library: Library,
    templates: TemplatesPanel,
    cloud: cloud::CloudPanel,
    fonts: font_library::FontLibrary,
    /// The last sign-in result, shown on the sign-in screen.
    gate_message: Option<(String, bool)>,
    font: LabelFont,
    record: usize,
    tab: RightTab,
    message: Option<Message>,
    clipboard: Vec<Element>,
    dark: bool,
    pending: Option<Pending>,
    /// Fonts for names and values in other writing systems, and the label they were found for.
    letters: theme::Letters,
    lettered: Option<(u64, usize)>,
    /// The name being typed for a label saved for the first time.
    naming: Option<String>,
    help: help::Help,
    /// Labels from a spreadsheet, being set up.
    sheet: sheet_window::SheetWindow,
    /// Asks which of the two to open.
    differs: Option<FileDiffers>,
    allow_close: bool,
    render_errors: Vec<String>,
    last_title: String,
    maximized: bool,
    /// Print immediately (second Print press, Ctrl+P or Enter on the Print tab).
    print_now: bool,
    dialogs_shown: (bool, bool, bool),
    settle_frames: u8,
    /// What the edition adds (see `ext`).
    ext: Box<dyn ext::Extension>,
    /// UI tests: show the sign-in gate although tests normally skip it.
    #[cfg(test)]
    force_sign_in_gate: bool,
    /// Plan, team and print log.
    plans: plan_ui::PlanWindow,
    /// Find a record by its data, number or scanned code.
    records: record_search::RecordSearch,
    /// A PDF page (or a marketplace shipping label) on a label.
    pdf: pdf_window::PdfWindow,
    /// The notification-area icon: closing the window keeps LL Studio running there.
    tray: Option<tray::Tray>,
    /// The window handle was given to the tray.
    tray_window_known: bool,
    /// Started by Windows at sign-in (`--background`): stay in the tray.
    start_hidden: bool,
    /// Quit was chosen (from the tray or the close question): really close.
    quitting: bool,
    /// What closing the window does: Some(true) keeps running in the tray, Some(false)
    /// quits, None asks each time (until "Don't ask again" is ticked).
    close_to_tray: Option<bool>,
    /// "Don't ask again" in that question.
    close_remember: bool,
    /// The "keep running in the tray?" question is showing.
    asking_close: bool,
    /// The first-run guide, and whether it still has to start in this run.
    tour: tour::Tour,
    tour_due: bool,
    /// Prints other devices sent to this PC's printers, as they finish.
    hosted: Option<std::sync::mpsc::Receiver<relay::Printed>>,
    /// New versions: checked in the background, installed on request.
    updates: update_ui::Updates,
    /// This is the only copy; others started later hand over to it.
    running: Option<crate::instance::Running>,
    /// A label file handed over by such a copy, opened once no other question is on screen.
    handed: Option<PathBuf>,
    pace: pace::Pace,
    /// "Restart now" after an update: start the new version when this one exits.
    restart_on_exit: bool,
}

fn shortcut(ctx: &egui::Context, mods: Modifiers, key: Key) -> bool {
    ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(mods, key)))
}

fn restore_document(storage: Option<&dyn eframe::Storage>, library: &Library) -> Document {
    let Some(storage) = storage else { return Document::new(Project::default()) };
    let Some(mut project) = eframe::get_value::<Project>(storage, "project") else {
        return Document::new(Project::default());
    };
    project.normalize();
    if project.validate().is_err() {
        return Document::new(Project::default());
    }
    let mut doc = Document::new(project);
    if storage.get_string("draft_dirty").as_deref() == Some("true") {
        doc.restore_dirty();
    }
    if let Some(id) = eframe::get_value::<Option<String>>(storage, "library_id").flatten() {
        let revision = storage.get_string("library_revision").and_then(|v| v.parse().ok());
        if library.warning().is_some() || !library.get(&id).is_some_and(|m| Some(m.revision) == revision) {
            // Keep the draft separate from any newer file or template.
            return doc;
        }
        doc.library_id = Some(id);
    }
    doc.path = eframe::get_value::<Option<PathBuf>>(storage, "path").flatten().filter(|p| p.is_file());
    if doc.format() == Format::Btw {
        doc.native_source = doc.path.clone();
    }
    doc
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, open: Option<PathBuf>, ext: Box<dyn ext::Extension>) -> Self {
        let edition = ext.edition();
        egui_extras::install_image_loaders(&cc.egui_ctx);
        theme::install_fonts(&cc.egui_ctx, &[]);
        let get = |key: &str| cc.storage.and_then(|s| s.get_string(key));
        let dark = get("dark").is_some_and(|v| v == "true");
        crate::units::follow_system();
        if let Some(chosen) = get("inches") {
            crate::units::use_inches(chosen == "true");
        }
        theme::apply(&cc.egui_ctx, dark);
        let font = render::load_font().expect("Segoe UI or Arial is required");
        let recent: Vec<start::Recent> = cc
            .storage
            .and_then(|s| eframe::get_value(s, "recent"))
            .unwrap_or_default();
        let dir = library::default_dir();
        let mut library = Library::open(dir.clone()).unwrap_or_else(|e| Library::read_only(dir, e));
        if library.warning().is_none() && library.entries().is_empty() && !recent.is_empty() {
            // First run with the library: bring in files from the old recent list.
            let paths: Vec<PathBuf> = recent
                .iter()
                .map(|r| PathBuf::from(&r.path))
                .filter(|p| p.exists())
                .collect();
            let font = render::load_font().expect("Segoe UI or Arial is required");
            library.import_files(&paths, &font);
        }
        let profiles = cc
            .storage
            .and_then(|s| eframe::get_value(s, "profiles"))
            .unwrap_or_default();
        let history = cc
            .storage
            .and_then(|s| eframe::get_value(s, "print_history"))
            .unwrap_or_default();
        let printer: Option<String> = cc.storage.and_then(|s| eframe::get_value(s, "printer"));
        let mut canvas = Canvas::new();
        canvas.snap = get("snap").is_none_or(|v| v != "false");
        canvas.rulers = get("rulers").is_none_or(|v| v != "false");
        let doc = restore_document(cc.storage, &library);
        let share = get("share_printers").is_none_or(|v| v != "false");
        let mut app = Self {
            ext,
            #[cfg(test)]
            force_sign_in_gate: false,
            plans: plan_ui::PlanWindow::new(),
            records: record_search::RecordSearch::new(),
            pdf: pdf_window::PdfWindow::new(),
            tray: None,
            tray_window_known: false,
            start_hidden: std::env::args().any(|a| a == "--background"),
            quitting: false,
            close_to_tray: cc
                .storage
                .and_then(|s| s.get_string("close_choice"))
                .and_then(|v| v.parse().ok()),
            asking_close: false,
            close_remember: false,
            tour: tour::Tour::default(),
            tour_due: false,
            hosted: None,
            updates: update_ui::Updates::new(),
            running: None,
            handed: None,
            pace: Default::default(),
            restart_on_exit: false,
            doc,
            selection: Selection::new(),
            seen_selection: Selection::new(),
            canvas,
            inspector: Inspector::new(),
            sidebar: Sidebar::new(),
            data: DataPanel::new(),
            print: PrintDialog::new(printer, profiles, history),
            start: StartDialog::new(),
            library,
            cloud: {
                // Official editions share usage data unless switched off; the community edition asks.
                let mut panel = cloud::CloudPanel::new();
                panel.start_usage(edition);
                panel
            },
            fonts: font_library::FontLibrary::default(),
            gate_message: None,
            templates: TemplatesPanel::new(),
            font,
            record: 0,
            tab: RightTab::Properties,
            message: None,
            clipboard: Vec::new(),
            dark,
            pending: None,
            naming: None,
            sheet: sheet_window::SheetWindow::new(),
            help: Default::default(),
            letters: Default::default(),
            lettered: None,
            differs: None,
            allow_close: false,
            render_errors: Vec::new(),
            last_title: String::new(),
            maximized: false,
            print_now: false,
            dialogs_shown: (false, false, false),
            settle_frames: 0,
        };
        // A numbered series from last time still prints all its labels.
        app.print.new_document(&app.doc.project);
        if !cfg!(test) && (!app.cloud.usage.t.guide_done || app.cloud.usage.t.guide_step > 0) {
            // Left in the middle last time: it waits in the status bar instead of popping up.
            app.tour.restore(app.cloud.usage.t.guide_step);
            app.tour_due = !app.tour.paused();
        }
        // This PC's printers serve the account's other devices while the app is open.
        app.print
            .share
            .store(share, std::sync::atomic::Ordering::Relaxed);
        app.cloud.share = Some(app.print.share.clone());
        if !cfg!(test) {
            app.print.share_profiles();
            let (done, hosted) = std::sync::mpsc::channel();
            app.hosted = Some(hosted);
            relay::start_host(app.print.shared_profiles.clone(), app.print.share.clone(), app.font.clone(), done.clone());
            app.ext.start(ext::LocalPrint { profiles: app.print.shared_profiles.clone(), font: app.font.clone(), done, ctx: cc.egui_ctx.clone() });
            app.tray = tray::Tray::new(&cc.egui_ctx, share);
        }
        if let Some(path) = open {
            app.guarded(Pending::Open(Some(path)));
        } else if !app.doc.is_dirty() && app.doc.project.elements.len() <= 1 && app.doc.path.is_none() {
            app.start.open = true;
        }
        if let Some(warning) = app.library.warning().map(str::to_owned) {
            app.say(warning, true);
        }
        app
    }

    #[cfg(test)]
    fn gate_forced(&self) -> bool {
        self.force_sign_in_gate
    }
    #[cfg(not(test))]
    fn gate_forced(&self) -> bool {
        false
    }

    fn say(&mut self, text: impl Into<String>, error: bool) {
        let text = text.into();
        if text.is_empty() {
            return;
        }
        self.message = Some(Message {
            text,
            error,
            at: std::time::Instant::now(),
            generation: self.doc.generation,
        });
    }

    fn page_count(&self) -> usize {
        self.doc.project.data.as_ref().map_or(1, |d| {
            d.count().div_ceil(self.doc.project.grid.count()).max(1)
        })
    }

    fn set_record(&mut self, page: usize) {
        self.record = page.min(self.page_count() - 1);
    }

    fn replace_document(&mut self, doc: Document) {
        self.print.new_document(&doc.project);
        self.print_now = false;
        self.doc = doc;
        self.selection.clear();
        self.record = 0;
        self.data.reset();
        self.canvas.fit_pending = true;
        self.render_errors.clear();
    }

    fn open_path(&mut self, path: PathBuf) {
        if data_panel::is_data_file(&path) {
            let mut events = Vec::new();
            self.data.import_path(&mut self.doc, path, &mut events);
            self.handle_data_events(events);
            self.tab = RightTab::Data;
            return;
        }
        match formats::open(&path, &self.font) {
            Ok((project, message)) => {
                match Format::of(&path) {
                    Format::Btw => self.cloud.usage.event("imported", "bartender", 0),
                    Format::Wdfx => self.cloud.usage.event("imported", "weprint", 0),
                    _ => {}
                }
                // A saved label that was changed since (on the phone, by a colleague) is never
                // replaced by opening the file it once came from.
                let state = self.library.file_state(&path, &project);
                match state {
                    FileState::Same(id) => {
                        let mut doc = Document::opened(project, path);
                        doc.library_id = Some(id);
                        self.replace_document(doc);
                        self.say(message, false);
                        return;
                    }
                    FileState::SavedIsNewer(id) => {
                        if let Ok(saved) = self.library.load(&id) {
                            let mut doc = Document::opened(saved, path);
                            doc.library_id = Some(id);
                            self.replace_document(doc);
                            self.say("Opened your saved label, which is newer than the file", false);
                            return;
                        }
                        self.differs = Some(FileDiffers { path, project, id });
                        return;
                    }
                    FileState::Differ(id) => {
                        self.differs = Some(FileDiffers { path, project, id });
                        return;
                    }
                    FileState::New => {}
                }
                // Opening always works; it joins Templates while the plan has room.
                let known = self.library.find_by_source(&path).map(|m| m.id.clone());
                let plan = self.cloud.plan().clone();
                let room = plan.source == "none"
                    || known.is_some()
                    || plan.may_add_template(self.library.list().len());
                let stored = room.then(|| self.library.store(&project, known.as_deref(), Some(&path), &self.font));
                let id = stored.as_ref().and_then(|result| result.as_ref().ok()).cloned();
                let mut doc = Document::opened(project, path);
                doc.library_id = id;
                self.replace_document(doc);
                if let Some(Err(error)) = stored {
                    self.say(format!("Opened the file. Templates could not be updated: {error}"), true);
                } else if room {
                    self.say(format!("{message} · added to Templates"), false);
                } else {
                    self.say(
                        format!(
                            "{message} · not added to Templates: the {} plan keeps {} labels",
                            plan.name,
                            plan.templates.unwrap_or(0)
                        ),
                        false,
                    );
                }
            }
            Err(e) => self.say(format!("Could not open {}: {e}", path.display()), true),
        }
    }

    fn save_to(&mut self, path: PathBuf) {
        let native = if Format::of(&path) == Format::Btw {
            self.doc.native_source.clone()
        } else {
            None
        };
        match formats::save(&path, &self.doc.project, native.as_deref(), &self.font) {
            Ok(message) => {
                self.cloud.usage.event("label_saved", "", 0);
                let id = self.doc.library_id.take();
                let plan = self.cloud.plan().clone();
                let mut labels = self.library.list();
                labels.sort_by_key(|m| {
                    std::cmp::Reverse(crate::library::Library::stamp_of(m))
                });
                let in_plan = plan.source == "none"
                    || match id
                        .as_deref()
                        .and_then(|id| labels.iter().position(|m| m.id == id))
                    {
                        Some(index) => plan.template_editable(index),
                        None => plan.may_add_template(labels.len()),
                    };
                if in_plan {
                    // A label saved over the file of another one never replaces that one's entry.
                    let free = self.library.release_source(&path, id.as_deref());
                    match free.and_then(|()| self.library.store(
                        &self.doc.project,
                        id.as_deref(),
                        Some(&path),
                        &self.font,
                    )) {
                        Ok(id) => {
                            self.cloud.saved_label(&id);
                            self.doc.library_id = Some(id);
                        }
                        Err(e) => {
                            self.doc.library_id = id;
                            self.doc.mark_saved(path);
                            self.say(format!("File saved. Templates could not be updated: {e}"), true);
                            return;
                        }
                    }
                }
                self.doc.mark_saved(path);
                self.say(
                    if in_plan {
                        message
                    } else {
                        format!(
                            "{message} (the file only: Templates is full on the {} plan)",
                            plan.name
                        )
                    },
                    false,
                );
            }
            Err(e) => self.say(e, true),
        }
    }

    /// Whether the plan lets this label be saved in Templates: print-only members do not
    /// change designs, and on a plan with a label limit only the most recently changed
    /// labels are editable (the rest open and print). Says why not, and offers the plan.
    fn library_write_allowed(&mut self, id: Option<&str>) -> bool {
        let plan = self.cloud.plan().clone();
        // Signed out (UI tests; the app itself always has an account) nothing is limited.
        if plan.source == "none" {
            return true;
        }
        if !plan.can_design {
            self.say("Print-only members print labels and fill in their data, but do not change designs. Ask an editor.", true);
            return false;
        }
        let mut labels = self.library.list();
        labels.sort_by_key(|m| std::cmp::Reverse(crate::library::Library::stamp_of(m)));
        let allowed = match id.and_then(|id| labels.iter().position(|m| m.id == id)) {
            Some(index) => plan.template_editable(index),
            None => plan.may_add_template(labels.len()),
        };
        if !allowed {
            let limit = plan.templates.unwrap_or(0);
            self.say(
                format!("The {} plan keeps {limit} editable labels; this one opens and prints but cannot be saved. Choose a plan for unlimited labels.", plan.name),
                true,
            );
            self.plans.show_tab(plan_ui::Tab::Plan);
        }
        allowed
    }

    fn save(&mut self) {
        match self.doc.path.clone() {
            Some(path) => self.save_to(path),
            None => self.save_to_library(),
        }
    }

    /// Stores the current label in the template library (no file needed).
    fn save_to_library(&mut self) {
        let id = self.doc.library_id.clone();
        if !self.library_write_allowed(id.as_deref()) {
            return;
        }
        // "Untitled label" for every label helps nobody: ask once, with a name to accept.
        if id.is_none() && self.naming.is_none() {
            if let Some(idea) = self.doc.project.name_idea() {
                self.naming = Some(idea);
                return;
            }
        }
        match self.library.store(
            &self.doc.project,
            self.doc.library_id.as_deref(),
            None,
            &self.font,
        ) {
            Ok(id) => {
                self.cloud.saved_label(&id);
                self.doc.library_id = Some(id);
                self.doc.mark_clean();
                self.cloud.usage.event("label_saved", "", 0);
                self.say("Saved to Templates", false);
            }
            Err(e) => self.say(format!("Could not save to Templates: {e}"), true),
        }
    }

    fn open_template(&mut self, id: String) {
        match self.library.load(&id) {
            Ok(project) => {
                let source = self
                    .library
                    .get(&id)
                    .and_then(|m| m.source.clone())
                    .map(PathBuf::from)
                    .filter(|p| p.exists());
                let mut doc = match source {
                    Some(path) => Document::opened(project, path),
                    None => Document::new(project),
                };
                doc.library_id = Some(id);
                let name = doc.display_name();
                self.replace_document(doc);
                self.say(format!("Opened template {name}"), false);
            }
            Err(e) => self.say(e, true),
        }
    }

    fn save_as(&mut self) {
        let stem = sanitize(&self.doc.display_name());
        let mut dialog = rfd::FileDialog::new()
            .add_filter("LL Studio project", &["lsp"])
            .add_filter("Weida template", &["wdfx"]);
        if self.doc.native_source.is_some() {
            dialog = dialog.add_filter("BarTender document (update)", &["btw"]);
        }
        if let Some(dir) = self.doc.path.as_ref().and_then(|p| p.parent()) {
            dialog = dialog.set_directory(dir);
        }
        if let Some(path) = dialog.set_file_name(format!("{stem}.lsp")).save_file() {
            self.save_to(path);
        }
    }

    fn handle_data_events(&mut self, events: Vec<DataEvent>) {
        for event in events {
            match event {
                DataEvent::Imported(format) => self.cloud.usage.event("imported", format, 0),
                DataEvent::GoTo(page) => self.set_record(page),
                DataEvent::Message(text, error) => self.say(text, error),
                DataEvent::Forget(id) => self.cloud.forget_data(&id),
            }
        }
    }

    fn guarded(&mut self, pending: Pending) {
        if self.doc.is_dirty() {
            self.pending = Some(pending);
        } else {
            self.run_pending(pending);
        }
    }

    fn run_pending(&mut self, pending: Pending) {
        match pending {
            Pending::New => self.start.open = true,
            Pending::Template(id) => self.open_template(id),
            Pending::Catalog(id) => {
                if let Some(entry) = crate::catalog::find(&id) {
                    self.replace_document(Document::new(entry.build()));
                    self.say(
                        format!(
                            "New label from “{}”. Change the text, then save or print.",
                            entry.name
                        ),
                        false,
                    );
                }
            }
            Pending::Open(Some(path)) => self.open_path(path),
            Pending::Open(None) => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Labels", formats::OPEN_EXTENSIONS)
                    .add_filter("Data", &["csv", "xlsx", "xls", "ods", "txt"])
                    .pick_file()
                {
                    self.open_path(path);
                }
            }
            Pending::Close => {
                self.allow_close = true;
            }
        }
    }

    fn apply(&mut self, ctx: &egui::Context, action: Action) {
        let sel = self.selection.clone();
        let locked = sel
            .iter()
            .any(|i| self.doc.project.elements.get(*i).is_some_and(|e| e.locked));
        match action {
            Action::New => self.guarded(Pending::New),
            Action::Open => self.guarded(Pending::Open(None)),
            Action::Save => self.save(),
            Action::SaveAs => self.save_as(),
            Action::Print => {
                if self.tab == RightTab::Print {
                    self.print_now = true;
                } else {
                    self.tab = RightTab::Print;
                    self.print.find_printers();
                }
            }
            Action::Undo => {
                let table = self.doc.project.data.clone();
                if self.doc.undo() {
                    self.ticks_follow(table);
                    self.selection
                        .retain(|i| *i < self.doc.project.elements.len());
                }
            }
            Action::Redo => {
                let table = self.doc.project.data.clone();
                if self.doc.redo() {
                    self.ticks_follow(table);
                    self.selection
                        .retain(|i| *i < self.doc.project.elements.len());
                }
            }
            Action::Copy | Action::Cut => {
                if sel.is_empty() {
                    return;
                }
                self.clipboard = sel
                    .iter()
                    .map(|i| self.doc.project.elements[*i].clone())
                    .collect();
                if let Ok(json) = serde_json::to_string(&self.clipboard) {
                    ctx.copy_text(format!("{CLIPBOARD_PREFIX}{json}"));
                }
                if matches!(action, Action::Cut) {
                    self.doc.apply(|p| {
                        document::delete(p, &sel);
                    });
                    self.selection.clear();
                }
            }
            Action::Paste => {
                if self.clipboard.is_empty() {
                    return;
                }
                let items = self.clipboard.clone();
                let mut new_sel = Selection::new();
                self.doc
                    .apply(|p| new_sel = document::insert_copies(p, &items, 2.));
                self.selection = new_sel;
                for e in &mut self.clipboard {
                    e.x += 2.;
                    e.y += 2.;
                }
            }
            Action::Duplicate => {
                let items: Vec<Element> = sel
                    .iter()
                    .map(|i| self.doc.project.elements[*i].clone())
                    .collect();
                let mut new_sel = Selection::new();
                self.doc
                    .apply(|p| new_sel = document::insert_copies(p, &items, 2.));
                self.selection = new_sel;
            }
            Action::Delete => {
                if !sel.is_empty() {
                    let mut n = 0;
                    self.doc.apply(|p| n = document::delete(p, &sel));
                    self.selection.clear();
                    self.say(
                        format!("Deleted {n} object{}", if n == 1 { "" } else { "s" }),
                        false,
                    );
                }
            }
            Action::SelectAll => {
                self.selection = (0..self.doc.project.elements.len())
                    .filter(|i| self.doc.project.elements[*i].visible)
                    .collect();
            }
            Action::Deselect => self.selection.clear(),
            Action::Group if sel.len() > 1 => self.doc.apply(|p| document::group(p, &sel)),
            Action::Ungroup => self.doc.apply(|p| document::ungroup(p, &sel)),
            Action::Align(how) if !locked => self.doc.apply(|p| document::align(p, &sel, how)),
            Action::Distribute(h) if !locked => {
                self.doc.apply(|p| document::distribute(p, &sel, h))
            }
            Action::Rotate(cw) if !locked => self.doc.apply(|p| document::rotate(p, &sel, cw)),
            Action::Order(how) => {
                let mut new_sel = Selection::new();
                self.doc
                    .apply(|p| new_sel = document::reorder(p, &sel, how));
                self.selection = new_sel;
            }
            Action::ToggleLock => {
                let lock = !sel.iter().all(|i| self.doc.project.elements[*i].locked);
                self.doc.apply(|p| {
                    for i in &sel {
                        p.elements[*i].locked = lock;
                    }
                });
            }
            Action::Nudge(dx, dy) if !locked && !sel.is_empty() => {
                // Consecutive nudges merge into one undo step until keys are released.
                let p = self.doc.edit();
                for i in &sel {
                    p.elements[*i].x += dx;
                    p.elements[*i].y += dy;
                }
            }
            Action::Add(kind, content) => {
                if matches!(kind, Kind::Image | Kind::Logo) && content.is_none() {
                    let Some(path) = rfd::FileDialog::new()
                        .add_filter("Images", &["png", "jpg", "jpeg", "bmp", "gif", "webp"])
                        .pick_file()
                    else {
                        return;
                    };
                    let bytes = match std::fs::read(&path) {
                        Ok(b) if image::load_from_memory(&b).is_ok() => b,
                        _ => {
                            self.say("That file is not a PNG, JPEG, BMP, GIF or WebP image", true);
                            return;
                        }
                    };
                    let mut e = document::new_element(
                        &self.doc.project,
                        kind,
                        Some(path.to_string_lossy().into_owned()),
                    );
                    if let Ok(img) = image::load_from_memory(&bytes) {
                        let ratio = img.height() as f32 / img.width().max(1) as f32;
                        e.height = (e.width * ratio).min(self.doc.project.height);
                        e.width = e.height / ratio.max(0.01);
                        // Photos dither, graphics get a clean threshold; adjustable after.
                        e.image_look = crate::model::ImageLook::suggest(&img);
                    }
                    e.image = Some(crate::model::EmbeddedImage {
                        source: e.content.clone(),
                        bytes,
                    });
                    self.add_beside(e);
                    return;
                }
                let e = document::new_element(&self.doc.project, kind, content);
                self.add_beside(e);
                if self.selection.len() == 1 {
                    self.inspector.focus_content = true;
                }
            }
            Action::AddShape(shape) => {
                let mut e = document::new_element(&self.doc.project, Kind::Rectangle, None);
                e.shape = shape;
                if shape == ShapeKind::Ellipse || shape == ShapeKind::Chevron {
                    e.width = e.height;
                }
                self.add_beside(e);
            }
            Action::AddBorder(style) => {
                let p = &self.doc.project;
                let inset = 0.8;
                let boxes: Vec<_> = (0..p.grid.count().max(1))
                    .map(|i| p.grid.cell(p.width, p.height, i))
                    .collect();
                for cell in boxes {
                    let mut e = Element::new(
                        Kind::Rectangle,
                        "",
                        cell.x + inset,
                        cell.y + inset,
                        (cell.width - 2. * inset).max(2.),
                        (cell.height - 2. * inset).max(2.),
                    );
                    e.shape = ShapeKind::Border(style);
                    e.stroke_mm = style.stroke_mm();
                    e.name = "Border".into();
                    self.add_element(e);
                }
            }
            Action::Fit => self.canvas.fit_pending = true,
            Action::ZoomIn => self.canvas.zoom_by(1.25, None, &self.doc.project),
            Action::ZoomOut => self.canvas.zoom_by(0.8, None, &self.doc.project),
            Action::ActualSize => {
                let factor = (96. / 25.4) / self.canvas.zoom;
                self.canvas.zoom_by(factor, None, &self.doc.project);
            }
            Action::CopyFirstSection => self.copy_first_section(),
            Action::NextRecord => self.set_record(self.record + 1),
            Action::PreviousRecord => self.set_record(self.record.saturating_sub(1)),
            _ => {
                if locked {
                    self.say("Unlock the selection first (Ctrl+L)", true);
                }
            }
        }
    }

    /// The first screen until an account is signed in.
    fn sign_in_gate(&mut self, ctx: &egui::Context) {
        let pal = theme::palette(ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(pal.canvas))
            .show(ctx, |ui| {
                ui.add_space((ui.available_height() * 0.1).min(80.));
                ui.vertical_centered(|ui| {
                    egui::Frame::new()
                        .fill(pal.panel)
                        .stroke(egui::Stroke::new(1_f32, pal.border))
                        .corner_radius(14)
                        .inner_margin(28)
                        .show(ui, |ui| {
                            ui.set_width(400.);
                            ui.vertical_centered(|ui| {
                                ui.add(
                                    egui::Image::new(egui::include_image!("../../assets/brand/tile-light.svg"))
                                        .fit_to_exact_size(egui::vec2(48., 48.)),
                                );
                                ui.add_space(4.);
                                let (title, below) = self.cloud.gate_words();
                                ui.heading(egui::RichText::new(title).strong());
                                ui.label(egui::RichText::new(below).color(pal.muted));
                            });
                            ui.add_space(8.);
                            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                                // An edition's other sign-in methods (single sign-on),
                                // drawn inside the form, under the password.
                                let handle = self.cloud.handle();
                                let frame_ctx = ui.ctx().clone();
                                let plan = self.cloud.plan().clone();
                                let details = self.cloud.plan_details().cloned();
                                let extension = &mut self.ext;
                                let mut outcome = None;
                                self.cloud.in_gate = true;
                                self.cloud.ui_with(ui, &self.library, &mut |ui, email| {
                                    let cx = ext::Cx { ctx: &frame_ctx, cloud: &handle, plan: &plan, details: details.as_ref(), signed_in: false };
                                    if let Some(done) = extension.sign_in(ui, &cx, email) {
                                        outcome = Some(done);
                                    }
                                });
                                match outcome {
                                    Some(ext::SignedIn::Done(text)) => {
                                        self.cloud.signed_in_elsewhere(&frame_ctx, &self.library);
                                        self.gate_message = Some((text, false));
                                    }
                                    Some(ext::SignedIn::Failed(text)) => self.gate_message = Some((text, true)),
                                    None => {}
                                }
                                if let Some((text, error)) = &self.gate_message {
                                    ui.add_space(6.);
                                    ui.colored_label(
                                        if *error { pal.danger } else { pal.muted },
                                        text,
                                    );
                                }
                            });
                        });
                    ui.add_space(12.);
                    self.updates.link(ui);
                });
            });
    }

    /// Makes the letters of the open label, its data and the saved labels readable in the
    /// window. Looked at again after a change.
    fn look_at_letters(&mut self, ctx: &egui::Context) {
        let seen = (self.doc.generation, self.library.entries().len());
        if self.lettered.replace(seen) == Some(seen) {
            return;
        }
        let p = &self.doc.project;
        let label = std::iter::once(p.name.as_str()).chain(p.elements.iter().flat_map(|e| [e.name.as_str(), e.content.as_str()]).filter(|t| t.len() < 4000));
        let data = p.data.iter().flat_map(|d| d.headers.iter().chain(d.rows.iter().take(200).flatten())).map(String::as_str);
        let saved = self.library.entries().iter().take(500).flat_map(|m| [m.name.as_str(), m.tag.as_str()]);
        self.letters.look(ctx, label.chain(data).chain(saved));
    }

    /// Adds a new object beside the others, on its own label of the sheet.
    fn add_beside(&mut self, e: Element) {
        let p = &self.doc.project;
        let cell = p.grid.cell(p.width, p.height, p.grid.cell_at(p.width, p.height, e.x + e.width / 2., e.y + e.height / 2.));
        let e = crate::model::free_place(e, &p.elements, &cell);
        self.add_element(e);
    }

    fn add_element(&mut self, e: Element) {
        if self.doc.project.elements.len() >= crate::model::MAX_ELEMENTS {
            self.say(
                "This label already holds the maximum number of objects",
                true,
            );
            return;
        }
        let index = self.doc.project.elements.len();
        self.doc.apply(|p| p.elements.push(e));
        self.selection = Selection::from([index]);
        self.tab = RightTab::Properties;
    }

    fn copy_first_section(&mut self) {
        let p = &self.doc.project;
        let grid = p.grid;
        let first = grid.cell(p.width, p.height, 0);
        let inside: Vec<Element> = p
            .elements
            .iter()
            .filter(|e| {
                e.x + e.width / 2. >= first.x
                    && e.x + e.width / 2. <= first.x + first.width
                    && e.y + e.height / 2. >= first.y
                    && e.y + e.height / 2. <= first.y + first.height
            })
            .cloned()
            .collect();
        if inside.is_empty() {
            self.say("Place objects in the first section, then copy", true);
            return;
        }
        let (w, h) = (p.width, p.height);
        self.doc.apply(|p| {
            p.elements.retain(|e| {
                let cx = e.x + e.width / 2.;
                let cy = e.y + e.height / 2.;
                cx >= first.x
                    && cx <= first.x + first.width
                    && cy >= first.y
                    && cy <= first.y + first.height
            });
            for index in 1..grid.count() {
                let cell = grid.cell(w, h, index);
                for e in &inside {
                    let mut copy = e.clone();
                    copy.x += cell.x - first.x;
                    copy.y += cell.y - first.y;
                    copy.native = None;
                    if let Some(g) = &copy.group {
                        copy.group = Some(format!("{g}-s{index}"));
                    }
                    p.elements.push(copy);
                }
            }
        });
        self.say(
            format!("Copied the first section into {} more", grid.count() - 1),
            false,
        );
    }

    fn shortcuts(&mut self, ctx: &egui::Context) -> Vec<Action> {
        let mut out = Vec::new();
        let ctrl = Modifiers::COMMAND;
        let ctrl_shift = Modifiers::COMMAND | Modifiers::SHIFT;
        // Global (work even while typing).
        if shortcut(ctx, ctrl, Key::F) && self.doc.project.data.is_some() {
            self.records.toggle();
        }
        if shortcut(ctx, Modifiers::NONE, Key::F1) {
            self.help.open = !self.help.open;
        }
        if shortcut(ctx, ctrl, Key::S) {
            out.push(Action::Save);
        }
        if shortcut(ctx, ctrl_shift, Key::S) {
            out.push(Action::SaveAs);
        }
        if shortcut(ctx, ctrl, Key::O) {
            out.push(Action::Open);
        }
        if shortcut(ctx, ctrl, Key::N) {
            out.push(Action::New);
        }
        let fresh = fresh_press(ctx);
        if shortcut(ctx, ctrl, Key::P) && fresh {
            out.push(Action::Print);
        }
        // Escape and the other keys belong to a window that is open.
        if ctx.wants_keyboard_input() || self.start.open || self.help.open || self.sheet.is_open() || self.naming.is_some() {
            return out;
        }
        if self.tab == RightTab::Print && fresh && shortcut(ctx, Modifiers::NONE, Key::Enter) {
            out.push(Action::Print);
        }
        let pairs: &[(Modifiers, Key, Action)] = &[
            (ctrl_shift, Key::Z, Action::Redo),
            (ctrl, Key::Z, Action::Undo),
            (ctrl, Key::Y, Action::Redo),
            (ctrl, Key::D, Action::Duplicate),
            (ctrl, Key::A, Action::SelectAll),
            (ctrl_shift, Key::G, Action::Ungroup),
            (ctrl, Key::G, Action::Group),
            (ctrl, Key::L, Action::ToggleLock),
            (ctrl, Key::R, Action::Rotate(true)),
            (ctrl_shift, Key::CloseBracket, Action::Order(Order::Front)),
            (ctrl_shift, Key::OpenBracket, Action::Order(Order::Back)),
            (ctrl, Key::CloseBracket, Action::Order(Order::Forward)),
            (ctrl, Key::OpenBracket, Action::Order(Order::Backward)),
            (ctrl, Key::Num0, Action::Fit),
            (ctrl, Key::Num1, Action::ActualSize),
            (ctrl, Key::Equals, Action::ZoomIn),
            (ctrl, Key::Plus, Action::ZoomIn),
            (ctrl, Key::Minus, Action::ZoomOut),
            (Modifiers::NONE, Key::Delete, Action::Delete),
            (Modifiers::NONE, Key::Backspace, Action::Delete),
            (Modifiers::NONE, Key::Escape, Action::Deselect),
            (Modifiers::NONE, Key::PageDown, Action::NextRecord),
            (Modifiers::NONE, Key::PageUp, Action::PreviousRecord),
        ];
        for (mods, key, action) in pairs {
            if shortcut(ctx, *mods, *key) {
                out.push(action.clone());
            }
        }
        // Single-key tools.
        for (key, kind) in [
            (Key::T, Kind::Text),
            (Key::B, Kind::Barcode),
            (Key::Q, Kind::Qr),
            (Key::R, Kind::Rectangle),
            (Key::L, Kind::Line),
            (Key::D, Kind::Time),
        ] {
            if shortcut(ctx, Modifiers::NONE, key) {
                out.push(Action::Add(kind, None));
            }
        }
        if shortcut(ctx, Modifiers::NONE, Key::I) {
            out.push(Action::Add(Kind::Image, None));
        }
        let step = if ctx.input(|i| i.modifiers.shift) {
            1.
        } else {
            0.1
        };
        for (key, dx, dy) in [
            (Key::ArrowLeft, -step, 0.),
            (Key::ArrowRight, step, 0.),
            (Key::ArrowUp, 0., -step),
            (Key::ArrowDown, 0., step),
        ] {
            if ctx.input(|i| i.key_pressed(key)) {
                out.push(Action::Nudge(dx, dy));
            }
        }
        ctx.input(|i| {
            for event in &i.events {
                match event {
                    egui::Event::Copy => out.push(Action::Copy),
                    egui::Event::Cut => out.push(Action::Cut),
                    egui::Event::Paste(text) => {
                        if let Some(json) = text.strip_prefix(CLIPBOARD_PREFIX) {
                            if let Ok(items) = serde_json::from_str::<Vec<Element>>(json) {
                                self.clipboard = items;
                            }
                            out.push(Action::Paste);
                        } else if !text.trim().is_empty() {
                            out.push(Action::Add(Kind::Text, Some(text.trim().to_string())));
                        }
                    }
                    _ => {}
                }
            }
        });
        out
    }

    fn top_bar(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let pal = theme::palette(ctx);
        // New, open, save, undo, redo, sync and print always stay. First the zoom buttons go
        // (the canvas has its own), then the view switches move into one menu.
        let width = ctx.screen_rect().width();
        let (tight, narrow) = (width < 1280., width < 1100.);
        egui::TopBottomPanel::top("top")
            .frame(
                egui::Frame::new()
                    .fill(pal.panel)
                    .stroke(egui::Stroke::new(1.0_f32, pal.border))
                    .inner_margin(egui::Margin::symmetric(10, 6)),
            )
            .show(ctx, |ui| {
                // Right-hand tools first, so the left part gets what is left and never
                // runs under them; on a narrow window the left drops its extras.
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::primary_button(ui, Some("printer"), "Print")
                        .on_hover_text("Ctrl+P")
                        .clicked()
                    {
                        actions.push(Action::Print);
                    }
                    ui.add_space(6.);
                    let account_open = self.plans.open && self.plans.tab == plan_ui::Tab::Account;
                    if theme::icon_toggle(ui, "user", "Account and settings", account_open).clicked() {
                        if account_open {
                            self.plans.open = false;
                        } else {
                            self.plans.show_tab(plan_ui::Tab::Account);
                        }
                    }
                    if !tight && theme::icon_toggle(ui, "circle-help", "Help (F1)", self.help.open).clicked() {
                        self.help.open = !self.help.open;
                    }
                    if self.cloud.signed_in() {
                        let plan = self.cloud.plan();
                        let (text, color) = match plan.source.as_str() {
                            "trial" => (
                                if tight {
                                    format!("Trial · {} d", plan.trial_days_left)
                                } else {
                                    format!(
                                        "{} trial · {} day{} left",
                                        plan.name,
                                        plan.trial_days_left,
                                        if plan.trial_days_left == 1 { "" } else { "s" }
                                    )
                                },
                                if plan.trial_days_left <= 3 {
                                    pal.warning
                                } else {
                                    pal.accent
                                },
                            ),
                            "offline" => ("Free (offline)".to_string(), pal.warning),
                            _ => (
                                plan.name.clone(),
                                if plan.id == "free" {
                                    pal.muted
                                } else {
                                    pal.success
                                },
                            ),
                        };
                        if theme::chip(ui, &text, color)
                            .on_hover_text("Your plan: what it includes and what is used of it")
                            .interact(egui::Sense::click())
                            .clicked()
                        {
                            self.plans.show_tab(plan_ui::Tab::Plan);
                            self.cloud.recheck_plan();
                        }
                    }
                    {
                        let handle = self.cloud.handle();
                        let frame_ctx = ui.ctx().clone();
                        let cx = ext::Cx {
                            ctx: &frame_ctx,
                            cloud: &handle,
                            plan: self.cloud.plan(),
                            details: self.cloud.plan_details(),
                            signed_in: self.cloud.signed_in(),
                        };
                        self.ext.top_bar(ui, &cx);
                    }
                    if narrow {
                        ui.menu_image_button(theme::icon_image(ui, "more", 16., pal.text), |ui| {
                            ui.set_min_width(200.);
                            if ui.button(if self.dark { "Light theme" } else { "Dark theme" }).clicked() {
                                self.set_dark(ctx, !self.dark);
                                ui.close_menu();
                            }
                            theme::checkbox(ui, &mut self.canvas.rulers, "Rulers");
                            theme::checkbox(ui, &mut self.canvas.snap, "Snap to objects and label").on_hover_text("Hold Alt to bypass");
                        })
                        .response
                        .on_hover_text("Theme, rulers and snapping");
                    } else {
                        let theme_icon = if self.dark { "sun" } else { "moon" };
                        if theme::icon_button(ui, theme_icon, "Light / dark").clicked() {
                            self.set_dark(ctx, !self.dark);
                        }
                        if !tight {
                            ui.separator();
                            if theme::icon_button(ui, "fit", "Fit to window (Ctrl+0)").clicked() {
                                actions.push(Action::Fit);
                            }
                            if theme::icon_button(ui, "zoom-in", "Zoom in (Ctrl+=)").clicked() {
                                actions.push(Action::ZoomIn);
                            }
                            let pct = self.canvas.zoom_percent();
                            ui.menu_button(format!("{pct:.0}%"), |ui| {
                                for z in [50., 100., 200., 400., 800.] {
                                    if ui
                                        .button(format!("{z:.0}%"))
                                        .on_hover_text("Zoom to this level")
                                        .clicked()
                                    {
                                        let factor = z / pct;
                                        self.canvas.zoom_by(factor, None, &self.doc.project);
                                        ui.close_menu();
                                    }
                                }
                                if ui
                                    .button("Fit")
                                    .on_hover_text("Fit the label to the window (Ctrl+0)")
                                    .clicked()
                                {
                                    actions.push(Action::Fit);
                                    ui.close_menu();
                                }
                            });
                            if theme::icon_button(ui, "zoom-out", "Zoom out (Ctrl+-)").clicked() {
                                actions.push(Action::ZoomOut);
                            }
                        }
                        ui.separator();
                        if theme::icon_toggle(
                            ui,
                            "magnet",
                            "Snap to objects and label (hold Alt to bypass)",
                            self.canvas.snap,
                        )
                        .clicked()
                        {
                            self.canvas.snap = !self.canvas.snap;
                        }
                        if theme::icon_toggle(ui, "grid", "Rulers", self.canvas.rulers).clicked() {
                            self.canvas.rulers = !self.canvas.rulers;
                        }
                    }
                    ui.separator();
                    let signed_in = self.cloud.signed_in();
                    let busy = self.cloud.busy();
                    let tip = if !signed_in {
                        "Sign in to sync labels and printers"
                    } else if busy {
                        "An account operation is in progress"
                    } else {
                        "Sync saved changes with your other devices now"
                    };
                    let sync = ui.add_enabled_ui(!busy, |ui| {
                        if ctx.screen_rect().width() >= 1100. {
                            theme::secondary_button(ui, Some("refresh"), if self.cloud.syncing() { "Syncing…" } else { "Sync" })
                        } else {
                            theme::icon_button(ui, "refresh", tip)
                        }
                    }).inner.on_hover_text(tip).on_disabled_hover_text(tip);
                    if sync.clicked() {
                        if signed_in {
                            self.cloud.sync_now(ctx, &self.library);
                        } else {
                            self.plans.show_tab(plan_ui::Tab::Account);
                        }
                    }
                    ui.add_space(8.);
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.set_clip_rect(ui.max_rect().intersect(ui.clip_rect()));
                        let avail = ui.available_width();
                        ui.add(theme::icon_image(ui, "tag", 20., pal.accent));
                        if avail > 560. {
                            ui.label(RichText::new("LL Studio").strong().size(15.));
                        }
                        ui.add_space(10.);
                        if theme::icon_button(ui, "file-plus", "New label (Ctrl+N)").clicked() {
                            actions.push(Action::New);
                        }
                        if theme::icon_button(ui, "folder-open", "Open (Ctrl+O)").clicked() {
                            actions.push(Action::Open);
                        }
                        let save = theme::icon_button(ui, "save", "Save (Ctrl+S)");
                        tour::mark(ui, "tour-save", save.rect);
                        if save.clicked() {
                            actions.push(Action::Save);
                        }
                        save.context_menu(|ui| {
                            if ui
                                .button("Save as…")
                                .on_hover_text("Save to a new file (Ctrl+Shift+S)")
                                .clicked()
                            {
                                actions.push(Action::SaveAs);
                                ui.close_menu();
                            }
                        });
                        ui.menu_image_button(
                            theme::icon_image(ui, "chevron-down", 12., pal.muted),
                            |ui| {
                                if ui
                                    .button("Save as…   Ctrl+Shift+S")
                                    .on_hover_text("Save to a new .lsp, .wdfx or .btw file")
                                    .clicked()
                                {
                                    actions.push(Action::SaveAs);
                                    ui.close_menu();
                                }
                                if ui
                                    .button("Templates…")
                                    .on_hover_text("Show the template library")
                                    .clicked()
                                {
                                    self.tab = RightTab::Templates;
                                    ui.close_menu();
                                }
                                ui.separator();
                                if ui.button("Check for updates…").clicked() {
                                    self.updates.check_now(ctx);
                                    ui.close_menu();
                                }
                            },
                        );
                        ui.separator();
                        if theme::icon_toggle_enabled(
                            ui,
                            self.doc.can_undo(),
                            "undo",
                            "Undo (Ctrl+Z)",
                            false,
                        )
                        .clicked()
                        {
                            actions.push(Action::Undo);
                        }
                        if theme::icon_toggle_enabled(
                            ui,
                            self.doc.can_redo(),
                            "redo",
                            "Redo (Ctrl+Y)",
                            false,
                        )
                        .clicked()
                        {
                            actions.push(Action::Redo);
                        }
                        ui.separator();
                        // The name gets what is left (up to 220 pt); the format chip and
                        // the size only show when they fit after it.
                        let room = ui.available_width();
                        if room > 110. {
                            let mut name = self.doc.project.name.clone();
                            let r = ui.add(
                                egui::TextEdit::singleline(&mut name)
                                    .desired_width((room - 30.).min(220.))
                                    .frame(false)
                                    .font(egui::TextStyle::Heading)
                                    .hint_text(theme::hint(ui, "Untitled label")),
                            );
                            if r.changed() {
                                self.doc.edit().name = name;
                            }
                        }
                        if self.doc.is_dirty() {
                            ui.label(RichText::new("●").color(pal.warning))
                                .on_hover_text("Unsaved changes");
                        }
                        if ui.available_width() > 70. {
                            theme::chip(ui, self.doc.format().label(), pal.accent).on_hover_text(
                                self.doc
                                    .path
                                    .as_ref()
                                    .map(|p| p.display().to_string())
                                    .unwrap_or_else(|| "Not saved yet".into()),
                            );
                        }
                        if ui.available_width() > 130. {
                            ui.label(
                                RichText::new(crate::units::size(self.doc.project.width, self.doc.project.height))
                                .color(pal.muted),
                            );
                        }
                    });
                });
            });
    }

    fn set_dark(&mut self, ctx: &egui::Context, dark: bool) {
        self.dark = dark;
        theme::apply(ctx, dark);
        self.cloud.set_theme(dark);
    }

    fn status_bar(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let pal = theme::palette(ctx);
        egui::TopBottomPanel::bottom("status")
            .frame(
                egui::Frame::new()
                    .fill(pal.panel)
                    .stroke(egui::Stroke::new(1.0_f32, pal.border))
                    .inner_margin(egui::Margin::symmetric(10, 4)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    // With records to step through there is less room.
                    let share = if self.doc.project.data.is_some() { 0.36 } else { 0.5 };
                    let msg_width = (ui.available_width() - 145.) * share;
                    if self.message.as_ref().is_some_and(|m| m.over(self.doc.generation)) {
                        self.message = None;
                    }
                    ui.allocate_ui(vec2(msg_width, 22.), |ui| {
                        if let Some(m) = &self.message {
                            let color = if m.error {
                                pal.danger
                            } else if m.at.elapsed().as_secs() < 6 {
                                pal.success
                            } else {
                                pal.muted
                            };
                            let icon = if m.error { "alert" } else { "check" };
                            ui.add(theme::icon_image(ui, icon, 14., color));
                            let whole = ui
                                .add(egui::Label::new(RichText::new(&m.text).color(color)).truncate().sense(egui::Sense::click()))
                                .on_hover_text(&m.text)
                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                            // A long message can be read in full, and copied, on a click.
                            let id = egui::Id::new("message-in-full");
                            if whole.clicked() {
                                ui.memory_mut(|mem| mem.toggle_popup(id));
                            }
                            egui::popup::popup_above_or_below_widget(ui, id, &whole, egui::AboveOrBelow::Above, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
                                ui.set_min_width(420.);
                                ui.label(&m.text);
                                if ui.small_button("Copy").clicked() {
                                    ui.ctx().copy_text(m.text.clone());
                                }
                            });
                        } else if let Some(err) = self.render_errors.first() {
                            ui.add(theme::icon_image(ui, "alert", 14., pal.danger));
                            ui.add(
                                egui::Label::new(RichText::new(err).color(pal.danger)).truncate(),
                            );
                        } else {
                            ui.label(RichText::new("Ready").color(pal.muted));
                        }
                    });
                    // Record navigation.
                    let pages = self.page_count();
                    if self.doc.project.data.is_some() {
                        ui.separator();
                        if theme::icon_toggle_enabled(
                            ui,
                            self.record > 0,
                            "chevrons-left",
                            "First record",
                            false,
                        )
                        .clicked()
                        {
                            self.set_record(0);
                        }
                        if theme::icon_toggle_enabled(
                            ui,
                            self.record > 0,
                            "chevron-left",
                            "Previous (Page Up)",
                            false,
                        )
                        .clicked()
                        {
                            actions.push(Action::PreviousRecord);
                        }
                        let mut page = self.record + 1;
                        if ui
                            .add(egui::DragValue::new(&mut page).range(1..=pages))
                            .changed()
                        {
                            self.set_record(page - 1);
                        }
                        ui.label(RichText::new(format!("of {pages}")).color(pal.muted));
                        if theme::icon_toggle_enabled(
                            ui,
                            self.record + 1 < pages,
                            "chevron-right",
                            "Next (Page Down)",
                            false,
                        )
                        .clicked()
                        {
                            actions.push(Action::NextRecord);
                        }
                        if theme::icon_toggle_enabled(
                            ui,
                            self.record + 1 < pages,
                            "chevrons-right",
                            "Last record",
                            false,
                        )
                        .clicked()
                        {
                            self.set_record(pages - 1);
                        }
                        if theme::icon_toggle(ui, "search", "Find a record (Ctrl+F): search its data, type its number, or scan its code", self.records.open).clicked() {
                            self.records.toggle();
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        self.updates.link(ui);
                        if self.tour.paused() && ui.small_button("Continue the guide").on_hover_text("Go on with the short walk through the app").clicked() {
                            let facts = self.tour_facts(ui.ctx());
                            self.tour.begin(&facts);
                        }
                        ui.separator();
                        // The same words as the chip in the Print panel.
                        let (text, color) = match self.print.status() {
                            None if self.print.looking() => ("Looking for printers…".to_string(), pal.muted),
                            None => ("No printer".to_string(), pal.muted),
                            Some((status, ready)) => (format!("{} · {status}", self.print.printer_title()), if ready { pal.muted } else { pal.warning }),
                        };
                        let r = ui.add(
                            egui::Button::image_and_text(
                                theme::icon_image(ui, "printer", 14., color),
                                RichText::new(text).color(color),
                            )
                            .truncate().frame(false),
                        );
                        if r.clicked() && self.tab != RightTab::Print {
                            actions.push(Action::Print);
                        }
                        if let Some(mm) = self.canvas.hover_mm {
                            ui.label(
                                RichText::new(if crate::units::inches() { format!("{:.2}, {:.2} in", mm.x / 25.4, mm.y / 25.4) } else { format!("{:.1}, {:.1} mm", mm.x, mm.y) })
                                    .color(pal.muted)
                                    .monospace(),
                            );
                        }
                    });
                });
            });
    }

    /// Undo and redo can bring back another table: ticked rows belong to the one before.
    fn ticks_follow(&mut self, before: Option<std::sync::Arc<crate::data::DataSource>>) {
        let same = match (&before, &self.doc.project.data) {
            (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b) || (&a.name, &a.sheet, &a.headers, &a.rows) == (&b.name, &b.sheet, &b.headers, &b.rows),
            _ => false,
        };
        if !same {
            self.data.picked.clear();
        }
    }

    /// The file and the saved label both changed: the person chooses, nothing is replaced
    /// unless they say so.
    fn differs_modal(&mut self, ctx: &egui::Context) {
        let Some(asked) = self.differs.take() else { return };
        #[derive(Clone, Copy, PartialEq)]
        enum Choice {
            Saved,
            Copy,
            Replace,
            Cancel,
        }
        let pal = theme::palette(ctx);
        let saved = self.library.get(&asked.id).cloned();
        let mut choice = None;
        let modal = egui::Modal::new(egui::Id::new("file-differs")).show(ctx, |ui| {
            ui.set_width(460.);
            ui.heading("Which version do you want?");
            let name = saved.as_ref().map_or(asked.project.name.as_str(), |m| m.name.as_str());
            ui.label(RichText::new(format!("The file and the label saved in Templates as “{name}” are different.")).color(pal.muted));
            if let Some(when) = saved.as_ref().and_then(|m| chrono::DateTime::from_timestamp_millis(Library::stamp_of(m) as i64)) {
                ui.label(RichText::new(format!("Saved label: changed {}", when.with_timezone(&chrono::Local).format("%d %b %Y, %H:%M"))).color(pal.muted));
            }
            if let Ok(when) = std::fs::metadata(&asked.path).and_then(|m| m.modified()) {
                ui.label(RichText::new(format!("File: changed {}", chrono::DateTime::<chrono::Local>::from(when).format("%d %b %Y, %H:%M"))).color(pal.muted));
            }
            ui.add_space(12.);
            ui.horizontal_wrapped(|ui| {
                if theme::primary_button(ui, None, "Open the saved label").clicked() {
                    choice = Some(Choice::Saved);
                }
                if theme::secondary_button(ui, None, "Open the file as a copy").on_hover_text("Keeps both. The copy is a label of its own").clicked() {
                    choice = Some(Choice::Copy);
                }
                if theme::secondary_button(ui, None, "Use the file instead").on_hover_text("Replaces the saved label, also on your other devices").clicked() {
                    choice = Some(Choice::Replace);
                }
                if theme::secondary_button(ui, None, "Cancel").clicked() {
                    choice = Some(Choice::Cancel);
                }
            });
        });
        if choice.is_none() && modal.should_close() {
            choice = Some(Choice::Cancel);
        }
        let Some(choice) = choice else {
            self.differs = Some(asked);
            return;
        };
        let FileDiffers { path, mut project, id } = asked;
        match choice {
            Choice::Cancel => {}
            Choice::Saved => self.open_template(id),
            Choice::Copy => {
                project.name = format!("{} (from file)", project.name);
                let mut doc = Document::new(project);
                if Format::of(&path) == Format::Btw {
                    doc.native_source = Some(path);
                }
                doc.restore_dirty();
                self.replace_document(doc);
                self.say("Opened the file as a copy. Save it to keep it in Templates", false);
            }
            Choice::Replace => {
                if !self.library_write_allowed(Some(&id)) {
                    return;
                }
                match self.library.store(&project, Some(&id), Some(&path), &self.font) {
                    Ok(id) => {
                        self.cloud.saved_label(&id);
                        let mut doc = Document::opened(project, path);
                        doc.library_id = Some(id);
                        self.replace_document(doc);
                        self.say("The saved label now matches the file", false);
                    }
                    Err(e) => self.say(format!("Could not update Templates: {e}"), true),
                }
            }
        }
    }

    /// The name typed for a new label, in a field that is ready for typing.
    fn name_field(&mut self, ui: &mut egui::Ui) -> bool {
        let Some(name) = self.naming.as_mut() else { return false };
        let id = egui::Id::new("label-name");
        let label = ui.label("Name");
        let edit = ui.add(egui::TextEdit::singleline(name).id(id).char_limit(60).desired_width(f32::INFINITY)).labelled_by(label.id);
        if !ui.memory(|m| m.has_focus(id)) && ui.memory(|m| m.focused().is_none()) && !edit.lost_focus() {
            edit.request_focus();
            // Marked, so typing replaces the idea.
            let mut state = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
            state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(name.chars().count()))));
            state.store(ui.ctx(), id);
        }
        edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
    }

    /// Gives the label the typed name; "Untitled label" stays when the field was emptied.
    fn take_name(&mut self) {
        if let Some(name) = self.naming.as_ref().map(|n| n.trim().to_string()).filter(|n| !n.is_empty() && *n != self.doc.project.name) {
            self.doc.apply(|p| p.name = name);
        }
    }

    /// Asked when a label is saved for the first time without a name of its own.
    fn naming_modal(&mut self, ctx: &egui::Context) {
        // The question about unsaved changes has the field itself.
        if self.naming.is_none() || self.pending.is_some() {
            return;
        }
        let pal = theme::palette(ctx);
        let (mut save, mut cancel) = (false, false);
        let modal = egui::Modal::new(egui::Id::new("naming")).show(ctx, |ui| {
            ui.set_width(380.);
            ui.heading("Name this label");
            ui.label(RichText::new("To find it again under Templates. It is not printed.").color(pal.muted));
            ui.add_space(8.);
            save = self.name_field(ui);
            ui.add_space(12.);
            ui.horizontal(|ui| {
                save |= theme::primary_button(ui, Some("save"), "Save").clicked();
                cancel = theme::secondary_button(ui, None, "Cancel").clicked();
            });
        });
        if save {
            self.take_name();
            self.save_to_library();
            self.naming = None;
        } else if cancel || modal.should_close() {
            self.naming = None;
        }
    }

    fn unsaved_modal(&mut self, ctx: &egui::Context) {
        let Some(pending) = self.pending.take() else {
            return;
        };
        if self.naming.is_none() && self.doc.library_id.is_none() && self.doc.path.is_none() {
            self.naming = self.doc.project.name_idea();
        }
        let mut decision: Option<bool> = None; // Some(true) = save, Some(false) = discard
        let mut cancel = false;
        let pal = theme::palette(ctx);
        egui::Modal::new(egui::Id::new("unsaved")).show(ctx, |ui| {
            ui.set_width(420.);
            ui.heading("Save changes?");
            ui.label(
                RichText::new(format!(
                    "“{}” has unsaved changes.",
                    self.doc.display_name()
                ))
                .color(pal.muted),
            );
            if self.naming.is_some() {
                ui.add_space(8.);
                if self.name_field(ui) {
                    decision = Some(true);
                }
            }
            ui.add_space(12.);
            ui.horizontal(|ui| {
                if theme::primary_button(ui, Some("save"), "Save")
                    .on_hover_text("Save your changes first")
                    .clicked()
                {
                    decision = Some(true);
                }
                if theme::secondary_button(ui, None, "Don't save")
                    .on_hover_text("Discard your changes")
                    .clicked()
                {
                    decision = Some(false);
                }
                if theme::secondary_button(ui, None, "Cancel")
                    .on_hover_text("Go back to the label")
                    .clicked()
                {
                    cancel = true;
                }
            });
        });
        match (decision, cancel) {
            (_, true) => self.naming = None,
            (Some(save), _) => {
                if save {
                    self.take_name();
                    self.save();
                }
                self.naming = None;
                if save {
                    if self.doc.is_dirty() {
                        return; // save failed or was cancelled
                    }
                }
                // A cancelled picker or failed load leaves the current draft intact.
                let close = matches!(pending, Pending::Close);
                self.run_pending(pending);
                if close {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            (None, false) => self.pending = Some(pending),
        }
    }
}

fn sanitize(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| if "<>:\"/\\|?*".contains(c) { '_' } else { c })
        .collect();
    if s.trim().is_empty() {
        "label".into()
    } else {
        s.trim().to_string()
    }
}

impl eframe::App for App {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(running) = &self.running {
            running.close();
        }
        if self.restart_on_exit {
            if let Err(e) = crate::update::restart() {
                eprintln!("{e}");
            }
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let discard = self.allow_close && self.doc.is_dirty();
        if discard {
            // Do not resurrect discarded edits on the next launch.
            for key in ["project", "path", "library_id", "library_revision"] {
                storage.set_string(key, String::new());
            }
        } else {
            eframe::set_value(storage, "project", &self.doc.project);
            eframe::set_value(storage, "path", &self.doc.path);
            let meta = self.doc.library_id.as_deref().and_then(|id| self.library.get(id));
            eframe::set_value(storage, "library_id", &meta.map(|m| m.id.as_str()));
            storage.set_string("library_revision", meta.map(|m| m.revision.to_string()).unwrap_or_default());
        }
        storage.set_string("draft_dirty", (!discard && self.doc.is_dirty()).to_string());
        eframe::set_value(storage, "profiles", &self.print.profiles);
        eframe::set_value(storage, "print_history", &self.print.history);
        eframe::set_value(storage, "printer", &self.print.printer);
        storage.set_string("dark", self.dark.to_string());
        storage.set_string("inches", crate::units::inches().to_string());
        storage.set_string(
            "share_printers",
            self.print
                .share
                .load(std::sync::atomic::Ordering::Relaxed)
                .to_string(),
        );
        storage.set_string("snap", self.canvas.snap.to_string());
        storage.set_string("rulers", self.canvas.rulers.to_string());
        // "" when it asks each time (an earlier choice made without the checkbox is gone).
        storage.set_string(
            "close_choice",
            self.close_to_tray.map(|c| c.to_string()).unwrap_or_default(),
        );
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if !cfg!(test) {
            self.pace.frame();
        }
        self.started_again(ctx);
        if ctx.input(|i| i.events.contains(&egui::Event::WindowFocused(true))) {
            // The printer's settings may have been changed in Windows meanwhile.
            self.print.look_again();
        }
        let mut actions = Vec::new();
        self.tray(ctx, frame);
        if !self.maximized {
            // Some window managers ignore the initial maximized flag.
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
            self.maximized = true;
        }
        // Keep servicing sync and print completions while the editor is hidden.
        // Laying out panels, thumbnails or animated spinners would request more frames.
        let hidden = self.tray.as_ref().is_some_and(|t| t.window.hidden())
            && !self.quitting && !ctx.input(|i| i.viewport().close_requested());

        // An edition's own screen first (a licence page), then its sign-in requirement.
        if self.ext.gate(ctx) {
            ctx.request_repaint_after(std::time::Duration::from_secs(30));
            return;
        }
        if !hidden && matches!(self.updates.ui(ctx), Some(update_ui::UpdateAction::Restart)) {
            self.restart_on_exit = true;
            self.quitting = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if let Some(result) = self.updates.outcome.take() {
            self.cloud.usage.event("update_result", result, 0);
        }
        self.look_at_letters(ctx);
        let gate = SIGN_IN_GATE || cfg!(test) && self.gate_forced();
        if gate && self.ext.require_sign_in() && !self.cloud.signed_in() {
            if let Some((text, error)) = self.cloud.poll(ctx, &mut self.library, &self.font, hidden) {
                self.gate_message = Some((text, error));
            }
            if !hidden {
                self.sign_in_gate(ctx);
            }
            return;
        }

        self.open_handed();
        // Background work.
        self.print.share_profiles();
        if !hidden {
            let handle = self.cloud.handle();
            self.cloud.usage.windows(ctx, &handle, self.tour.running() || self.tour_due, self.cloud.signed_in());
        }
        while let Some(done) = self.hosted.as_ref().and_then(|rx| rx.try_recv().ok()) {
            if done.ok {
                self.cloud.record_print(
                    &done.name,
                    &format!("{} (sent from {})", done.printer, done.from),
                    None,
                    done.labels,
                );
                self.say(
                    format!(
                        "Printed “{}” sent from {} on {}",
                        done.name, done.from, done.printer
                    ),
                    false,
                );
            } else {
                self.say(
                    format!("A print from {} failed here: {}", done.from, done.message),
                    true,
                );
                // What went out is written down, also when the rest did not.
                if done.labels > 0 {
                    self.cloud.record_print(&done.name, &format!("{} (sent from {})", done.printer, done.from), None, done.labels);
                }
            }
        }
        if let Some((error, text)) = self.print.poll(ctx) {
            // Cut short, what went out is written down as printed.
            if !error || self.print.job_labels > 0 {
                self.cloud.usage.event("printed", &self.print.job_kind, self.print.job_labels);
                let printer = self.print.printer_label();
                // A spreadsheet printed from is kept in the account, as the phone does.
                // Another label may have been opened meanwhile.
                let same = self.print.job_name == self.doc.project.name;
                if let Some(table) = self.doc.project.data.clone().filter(|_| same) {
                    self.cloud.keep_data(&table);
                }
                self.cloud.record_print(
                    &self.print.job_name,
                    &printer,
                    self.doc.library_id.as_deref().filter(|_| same),
                    self.print.job_labels as usize,
                );
            }
            self.say(text, error);
        }
        // Account sync runs by itself; labels that arrived show up under Templates.
        if let Some(dark) = self.cloud.take_theme() {
            if dark != self.dark {
                self.dark = dark;
                theme::apply(ctx, dark);
            }
        }
        if std::mem::take(&mut self.inspector.open_fonts) {
            self.fonts.open = true;
        }
        if !hidden {
            if let Some((text, error)) = self.fonts.show(ctx, || self.cloud.server()) {
                self.say(text, error);
            }
        }
        let sync_message = self.cloud.poll(ctx, &mut self.library, &self.font, hidden);
        let mut refreshed = false;
        for id in std::mem::take(&mut self.cloud.updated_labels) {
            if self.doc.library_id.as_deref() == Some(&id) {
                refreshed = true;
                if self.doc.is_dirty() || self.tab == RightTab::Print || self.print_now || self.print.busy() {
                    // Saved later, the open one becomes a label of its own: neither is lost.
                    self.doc.library_id = None;
                    self.say("A newer version is in Templates. Your open label was kept and saves as its own copy.", false);
                } else {
                    self.open_template(id);
                }
            }
        }
        // A refresh can produce its own status. Never let it hide a conflict.
        if let Some((text, error)) = sync_message {
            if error || !refreshed { self.say(text, error); }
        }
        if self.print.take_advance() && self.record + 1 < self.page_count() {
            self.set_record(self.record + 1);
        }
        if hidden {
            return;
        }
        // Files dropped on the window.
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        for path in dropped {
            if data_panel::is_data_file(&path) {
                self.open_path(path);
            } else {
                self.guarded(Pending::Open(Some(path)));
            }
        }

        // Closing: to the tray (the label stays open there), or quitting.
        self.on_close(ctx);
        self.close_question(ctx);
        // Quitting with unsaved work.
        if ctx.input(|i| i.viewport().close_requested())
            && (self.quitting || self.tray.is_none())
            && self.doc.is_dirty()
            && !self.allow_close
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.pending = Some(Pending::Close);
        }

        if let Some(event) = self.tour.keys(ctx) {
            self.tour_event(event);
        } else if self.tour.running() {
            // Under the dimmed page only saving works from the keyboard: it is one of the steps.
            if shortcut(ctx, Modifiers::COMMAND, Key::S) {
                actions.push(Action::Save);
            }
        } else {
            actions.extend(self.shortcuts(ctx));
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.start.open = false;
            }
        }

        self.top_bar(ctx, &mut actions);
        self.status_bar(ctx, &mut actions);

        let pal = theme::palette(ctx);
        egui::SidePanel::left("left")
            .resizable(true)
            .default_width(236.)
            .width_range(200.0..=360.)
            .frame(theme::panel_frame(ctx))
            .show(ctx, |ui| {
                theme::section(ui, "Insert");
                self.sidebar.tools(ui, &mut actions);
                ui.add_space(6.);
                ui.separator();
                self.sidebar.layers(ui, &mut self.doc, &mut self.selection);
            });

        egui::SidePanel::right("right")
            .resizable(true)
            .default_width(320.)
            // The label keeps most of a small window, whatever the panel was dragged to.
            .width_range(280.0..=(ctx.screen_rect().width() * 0.36).clamp(280., 480.))
            .frame(theme::panel_frame(ctx))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for (tab, label, icon) in [
                        (RightTab::Properties, "Properties", "sliders"),
                        (RightTab::Print, "Print", "printer"),
                        (RightTab::Templates, "Templates", "templates"),
                        (RightTab::Data, "Data", "database"),
                    ] {
                        let on = self.tab == tab;
                        let color = if on { pal.accent } else { pal.muted };
                        let text = if tab == RightTab::Data {
                            match &self.doc.project.data {
                                Some(d) => format!("{label} · {}", d.count()),
                                None => label.to_string(),
                            }
                        } else {
                            label.to_string()
                        };
                        let r = ui.add(
                            egui::Button::image_and_text(
                                theme::icon_image(ui, icon, 15., color),
                                RichText::new(text).color(color).strong(),
                            )
                            .fill(if on {
                                pal.accent_soft
                            } else {
                                egui::Color32::TRANSPARENT
                            })
                            .stroke(egui::Stroke::NONE),
                        );
                        if r.clicked() {
                            self.tab = tab;
                        }
                    }
                });
                ui.separator();
                match self.tab {
                    RightTab::Properties => {
                        self.inspector
                            .show(ui, &mut self.doc, &mut self.selection, &mut actions, &self.font)
                    }
                    RightTab::Data => {
                        let mut events = Vec::new();
                        let handle = self.cloud.handle();
                        let frame_ctx = ui.ctx().clone();
                        let cx = ext_cx(&self.cloud, &frame_ctx, &handle);
                        let extension = &mut self.ext;
                        let mut more = |ui: &mut egui::Ui| extension.data_sources(ui, &cx);
                        self.data.show(
                            ui,
                            &mut self.doc,
                            self.record,
                            &mut events,
                            self.cloud.data_files(),
                            &mut more,
                        );
                        self.handle_data_events(events);
                    }
                    RightTab::Templates => {
                        let mut events = Vec::new();
                        let current = self.doc.library_id.clone();
                        self.templates.show(
                            ui,
                            &mut self.library,
                            current.as_deref(),
                            &self.font,
                            &mut self.cloud,
                            &mut events,
                        );
                        for event in events {
                            match event {
                                TemplateEvent::Open(id) => self.guarded(Pending::Template(id)),
                                TemplateEvent::OpenCatalog(id) => {
                                    self.guarded(Pending::Catalog(id))
                                }
                                TemplateEvent::Changed => self.cloud.dirty = true,
                                TemplateEvent::AddCurrent => self.save_to_library(),
                                TemplateEvent::Message(text, error) => self.say(text, error),
                                TemplateEvent::Access(name) => self.plans.show_shared(&name),
                                TemplateEvent::Plans => {
                                    self.plans.show_tab(plan_ui::Tab::Plan);
                                    self.cloud.recheck_plan();
                                }
                            }
                        }
                    }
                    RightTab::Print => {
                        let picked: Vec<usize> = self.data.picked.iter().copied().collect();
                        let generation = self.doc.generation;
                        let mut project = self.doc.project.clone();
                        let before = (
                            project.print_darkness,
                            project.print_speed,
                            project.gap_mm,
                            project.offset_x,
                            project.offset_y,
                            project.print_flip,
                        );
                        let now = std::mem::take(&mut self.print_now);
                        if let Some((error, text)) = self.print.panel(
                            ui,
                            &mut project,
                            &self.font,
                            self.record,
                            &picked,
                            generation,
                            now,
                        ) {
                            self.say(text, error);
                        }
                        // A warning about an object was clicked: go to it.
                        if let Some((i, page)) = self.print.show_object.take().filter(|(i, _)| *i < self.doc.project.elements.len()) {
                            if let Some(page) = page {
                                self.record = page.min(crate::records::pages(&self.doc.project) - 1);
                            }
                            self.selection = Selection::from([i]);
                            self.tab = RightTab::Properties;
                        }
                        let data_changed = match (&project.data, &self.doc.project.data) {
                            (Some(a), Some(b)) => !std::sync::Arc::ptr_eq(a, b),
                            _ => false,
                        };
                        if (
                            project.print_darkness,
                            project.print_speed,
                            project.gap_mm,
                            project.offset_x,
                            project.offset_y,
                            project.print_flip,
                        ) != before
                            || data_changed
                        {
                            let p = self.doc.edit();
                            p.print_darkness = project.print_darkness;
                            p.print_speed = project.print_speed;
                            p.gap_mm = project.gap_mm;
                            p.offset_x = project.offset_x;
                            p.offset_y = project.offset_y;
                            p.print_flip = project.print_flip;
                            p.data = project.data.clone();
                        }
                    }
                }
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(pal.canvas))
            .show(ctx, |ui| {
                self.render_errors.clear();
                let out = self.canvas.show(
                    ui,
                    &mut self.doc,
                    &mut self.selection,
                    self.record,
                    &self.font,
                    &mut self.render_errors,
                );
                actions.extend(out.actions);
                if let Some(i) = out.edit_content {
                    self.selection = Selection::from([i]);
                    self.tab = RightTab::Properties;
                    self.inspector.focus_content = true;
                }
            });

        // Dialogs.
        // The print panel follows the plan, and opens it after a limit.
        self.print.remote_allowed = self.cloud.plan().remote_printing;
        self.print.can_bill = self.cloud.plan().can_bill;
        self.print.can_add_station = self.cloud.plan().takes_stations();
        if let Some(request) = self.print.take_plan_request() {
            let handle = self.cloud.handle();
            match request {
                print_dialog::PlanRequest::Usage => self.plans.show_tab(plan_ui::Tab::Plan),
                print_dialog::PlanRequest::AddStation => {
                    self.plans.show_tab(plan_ui::Tab::Plan);
                    let cx = ext_cx(&self.cloud, ctx, &handle);
                    self.ext.open_billing("station", None, &cx);
                }
                print_dialog::PlanRequest::Upgrade => {
                    self.plans.show_tab(plan_ui::Tab::Plan);
                    if self.cloud.plan().can_bill {
                        let cx = ext_cx(&self.cloud, ctx, &handle);
                        self.ext.open_billing("upgrade", Some("team"), &cx);
                    }
                }
            }
        }
        if self.help.show(ctx) {
            self.cloud.usage.restart_guide = true;
        }
        if let Some(made) = self.sheet.show(ctx) {
            self.from_sheet(made);
        }
        if let Some(made) = self.pdf.window(ctx) {
            self.pdf_label(made);
        }
        if let Some(page) =
            self.records
                .window(ctx, &self.doc.project, self.doc.generation, self.record)
        {
            self.set_record(page);
        }
        {
            self.plans.window(ctx, &mut self.cloud, &self.library, &mut *self.ext);
            if std::mem::take(&mut self.plans.plan_changed) {
                self.cloud.reload_plan();
                // Another team's labels, perhaps.
                self.cloud.dirty = true;
            }
            if std::mem::take(&mut self.plans.shared.changed) {
                self.cloud.dirty = true;
            }
        }
        {
            let handle = self.cloud.handle();
            let cx = ext_cx(&self.cloud, ctx, &handle);
            self.ext.windows(&cx);
            if let Some((text, error)) = self.ext.message() {
                self.say(text, error);
            }
        }
        let choice = self.start.show(ctx, &self.library);
        if let Some(choice) = choice {
            // Another way in than a new label leads somewhere else: the guide waits.
            if self.tour.running() && !matches!(choice, StartChoice::New { .. }) {
                self.tour.pause();
                self.tour_event(tour::Event::Paused);
            }
            if matches!(choice, StartChoice::New { .. }) {
                self.start.made += 1;
            }
            match choice {
                StartChoice::New {
                    width,
                    height,
                    columns,
                } => {
                    let mut project = Project::default();
                    project.width = width;
                    project.height = height;
                    self.cloud.usage.event("label_created", "", 0);
                    project.name = "Untitled label".into();
                    project.elements.clear();
                    if columns > 1 {
                        project.grid = LabelGrid {
                            columns,
                            rows: 1,
                            gap_x: 2.,
                            gap_y: 0.,
                            show_guides: true,
                        };
                    }
                    self.replace_document(Document::new(project));
                }
                StartChoice::Template(id) => self.guarded(Pending::Template(id)),
                StartChoice::Browse => self.run_pending(Pending::Open(None)),
                StartChoice::Excel => self.quick_excel(),
                StartChoice::Serial => self.quick_serial(),
                StartChoice::Photo => self.quick_photo(),
                StartChoice::Pdf { shipping } => self.pdf.start(ctx, shipping),
            }
        }
        self.naming_modal(ctx);
        self.unsaved_modal(ctx);
        self.differs_modal(ctx);

        for action in actions {
            self.apply(ctx, action);
        }
        self.run_tour(ctx);

        // Selecting an object means looking at or changing it: show its properties.
        if self
            .selection
            .iter()
            .any(|i| !self.seen_selection.contains(i))
        {
            self.tab = RightTab::Properties;
        }
        if self.seen_selection != self.selection {
            self.seen_selection = self.selection.clone();
        }

        // An edit session ends once nothing is being dragged or typed.
        let typing = ctx.wants_keyboard_input();
        let pointer_down = ctx.input(|i| i.pointer.any_down());
        let arrows = ctx.input(|i| {
            [
                Key::ArrowLeft,
                Key::ArrowRight,
                Key::ArrowUp,
                Key::ArrowDown,
            ]
            .iter()
            .any(|k| i.key_down(*k))
        });
        if !typing && !pointer_down && !arrows && !self.canvas.is_dragging() {
            self.doc.end_session();
        }

        // egui lays out a new dialog invisibly on its first frame; keep painting until it
        // has settled, otherwise it can stay blank until the mouse moves.
        let shown = (
            self.tab == RightTab::Print,
            self.start.open,
            self.pending.is_some(),
        );
        if shown != self.dialogs_shown {
            self.dialogs_shown = shown;
            self.settle_frames = 4;
        }
        if self.settle_frames > 0 {
            self.settle_frames -= 1;
            ctx.request_repaint();
        }

        let title = format!(
            "{}{} — LL Studio",
            if self.doc.is_dirty() { "• " } else { "" },
            self.doc.display_name()
        );
        if title != self.last_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
        if self.cloud.has_pending_saves() {
            ctx.request_repaint();
        }
        if let Some(message) = &self.message {
            if let Some(remaining) = std::time::Duration::from_secs(21).checked_sub(message.at.elapsed()) {
                ctx.request_repaint_after(remaining);
            }
        }
        if self
            .doc
            .project
            .elements
            .iter()
            .any(|e| e.kind == Kind::Time)
        {
            ctx.request_repaint_after(std::time::Duration::from_secs(20));
        }
    }
}

impl App {
    /// What the guide looks at to see that a step was done by hand.
    fn tour_facts(&self, ctx: &egui::Context) -> tour::Facts {
        let chosen = (self.selection.len() == 1).then(|| self.selection.iter().next().and_then(|i| self.doc.project.elements.get(*i))).flatten();
        let kept = self.doc.library_id.is_some() || self.doc.path.is_some();
        tour::Facts {
            start_open: self.start.open,
            made: self.start.made,
            // The sample label a new window shows is nobody's work.
            has_work: kept || self.doc.is_dirty(),
            objects: self.doc.project.elements.len(),
            blank: self.doc.project.elements.iter().all(|e| e.kind == Kind::Text && e.content.trim().is_empty()),
            has_text: self.doc.project.elements.iter().any(|e| e.kind == Kind::Text),
            content: chosen.map(|e| e.content.clone()).unwrap_or_default(),
            typing: ctx.wants_keyboard_input(),
            saved: kept && !self.doc.is_dirty(),
            printer: self.print.printer_label(),
            prints: self.cloud.usage.t.prints,
            data: self.doc.project.data.is_some(),
        }
    }

    /// The first-run guide, drawn over the finished page. Any dialog or window goes first.
    fn run_tour(&mut self, ctx: &egui::Context) {
        if std::mem::take(&mut self.cloud.usage.restart_guide) {
            self.plans.open = false;
            let facts = self.tour_facts(ctx);
            self.tour.restart(&facts);
        }
        if self.tour_due && !self.cloud.usage.asking(self.cloud.signed_in()) {
            self.tour_due = false;
            let facts = self.tour_facts(ctx);
            self.tour.begin(&facts);
        }
        let busy = self.pending.is_some() || self.differs.is_some() || self.plans.open || self.fonts.open || self.pdf.open || self.print.adding() || self.asking_close;
        if !self.tour.running() || busy {
            return;
        }
        let facts = self.tour_facts(ctx);
        if let Some(event) = self.tour.show(ctx, &facts) {
            self.tour_event(event);
        }
    }

    fn tour_event(&mut self, event: tour::Event) {
        use tour::{Event, Step};
        let usage = &mut self.cloud.usage;
        match event {
            Event::Enter(step) => {
                let at = self.tour.saved();
                if at > 0 {
                    usage.event("guide_step", "", at.into());
                    usage.guide_at(at, false);
                }
                self.start.open = step == Step::Size;
                match step {
                    Step::Content => {
                        self.tab = RightTab::Properties;
                        let text = |i: &usize| self.doc.project.elements.get(*i).is_some_and(|e| e.kind == Kind::Text);
                        if !(self.selection.len() == 1 && self.selection.iter().all(text)) {
                            self.selection = (0..self.doc.project.elements.len()).find(text).into_iter().collect();
                            self.seen_selection = self.selection.clone();
                        }
                        self.inspector.focus_content = !self.selection.is_empty();
                    }
                    Step::Printer | Step::Print => self.tab = RightTab::Print,
                    Step::Data => self.tab = RightTab::Data,
                    Step::Size | Step::Text | Step::Save | Step::End => {}
                }
            }
            Event::Create => self.start.create = true,
            Event::Paused => usage.guide_at(self.tour.saved(), false),
            Event::Skipped => {
                usage.event("guide_skipped", "", 0);
                usage.guide_at(0, true);
            }
            Event::Finished => {
                usage.event("guide_finished", "", 0);
                usage.guide_at(0, true);
            }
        }
    }

    /// The tray: give it the window, handle its menu, keep its checkmarks current.
    /// Takes requests of copies started later (see `instance`).
    pub fn listen(&mut self, ctx: &egui::Context, running: crate::instance::Running) {
        let ctx = ctx.clone();
        let show = self.tray.as_ref().map(|t| t.window.shower());
        running.on_request(move || {
            // A window in the tray draws no frames, so it is shown from here.
            if let Some(show) = &show {
                show();
            }
            ctx.request_repaint();
        });
        self.running = Some(running);
    }

    /// LL Studio was started again, or a label file opened: this window answers.
    fn started_again(&mut self, ctx: &egui::Context) {
        let requests: Vec<_> = self.running.iter().flat_map(|r| r.requests.try_iter()).collect();
        for crate::instance::Request::Show(open) in requests {
            self.start_hidden = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            // The one asked for last.
            self.handed = open.or(self.handed.take());
        }
    }

    /// Opens a file handed over. It waits behind the sign-in page, and while a question is on
    /// screen: answering that one must not open or lose anything else.
    fn open_handed(&mut self) {
        if self.pending.is_none() && self.differs.is_none() && !self.asking_close && !self.quitting {
            if let Some(path) = self.handed.take() {
                // Else it would open behind the start screen.
                self.start.open = false;
                self.guarded(Pending::Open(Some(path)));
            }
        }
    }

    fn tray(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let Some(tray) = &self.tray else { return };
        if !self.tray_window_known {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(handle) = frame.window_handle() {
                if let RawWindowHandle::Win32(h) = handle.as_raw() {
                    tray.window.set(h.hwnd.get());
                    self.tray_window_known = true;
                    if self.start_hidden {
                        // eframe shows the native window after its first frame.
                        // Hide it on the following frame so startup stays in the tray.
                        ctx.request_repaint();
                    }
                }
            }
        } else if std::mem::take(&mut self.start_hidden) {
            tray.window.hide();
        }
        let events = tray.events();
        let sharing = self.print.share.load(std::sync::atomic::Ordering::Relaxed);
        tray.set_sharing(sharing);
        tray.set_ask_on_close(self.close_to_tray.is_none());
        tray.set_tooltip(if sharing && self.cloud.signed_in() {
            "LL Studio · printing for your other devices"
        } else {
            "LL Studio"
        });
        for event in events {
            match event {
                tray::TrayEvent::Open => {}
                tray::TrayEvent::Share(on) => self
                    .print
                    .share
                    .store(on, std::sync::atomic::Ordering::Relaxed),
                tray::TrayEvent::Startup(mode) => {
                    let result = tray::set_startup(mode);
                    if let Some(t) = &self.tray {
                        t.set_startup(if result.is_ok() { mode } else { tray::startup_mode() });
                    }
                    if let Err(e) = result {
                        self.say(format!("Could not change Windows startup: {e}"), true);
                    }
                }
                tray::TrayEvent::AskOnClose(on) => {
                    self.close_to_tray = if on { None } else { self.close_to_tray.or(Some(true)) };
                }
                tray::TrayEvent::Quit => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    /// Closing the window: with a tray it hides there or quits, as chosen (asking until
    /// "Don't ask again" is ticked); without a tray it quits.
    fn on_close(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.viewport().close_requested()) || self.quitting || self.tray.is_none() {
            return;
        }
        match self.close_to_tray {
            Some(true) => {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                if let Some(t) = &self.tray {
                    t.window.hide();
                }
            }
            Some(false) => self.quitting = true,
            None => {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.asking_close = true;
            }
        }
    }

    /// Asked on closing: keep running in the tray, or quit?
    fn close_question(&mut self, ctx: &egui::Context) {
        if !self.asking_close {
            return;
        }
        let pal = theme::palette(ctx);
        egui::Modal::new(egui::Id::new("close-to-tray")).show(ctx, |ui| {
            ui.set_width(380.);
            ui.label(egui::RichText::new("Keep LL Studio running in the background?").strong().size(15.));
            ui.add_space(4.);
            ui.label(egui::RichText::new("It stays as an icon by the clock, so your phone and other PCs can keep printing on this PC's printers and your labels keep syncing. Open or quit it from that icon.").color(pal.muted));
            ui.add_space(10.);
            ui.horizontal(|ui| {
                if theme::primary_button(ui, None, "Keep running").clicked() {
                    if self.close_remember {
                        self.close_to_tray = Some(true);
                    }
                    self.asking_close = false;
                    if let Some(t) = &self.tray {
                        t.window.hide();
                    }
                }
                if theme::secondary_button(ui, None, "Quit").clicked() {
                    if self.close_remember {
                        self.close_to_tray = Some(false);
                    }
                    self.asking_close = false;
                    self.quitting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.add_space(6.);
            theme::checkbox(ui, &mut self.close_remember, "Don't ask again");
            ui.label(egui::RichText::new("To be asked again, tick \"Ask when closing\" in the tray icon's menu.").color(pal.muted).small());
        });
    }
}

/// Quick starts from the New & open dialog, as on the phone's Home.
impl App {
    fn blank(&mut self, name: &str, width: f32, height: f32) {
        let mut project = Project::default();
        project.width = width;
        project.height = height;
        project.name = name.into();
        project.elements.clear();
        self.replace_document(Document::new(project));
    }

    /// A spreadsheet: one label per row. A window asks for its columns, the barcode and the size.
    fn quick_excel(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Spreadsheets", &["xlsx", "xls", "ods", "csv", "txt"])
            .pick_file()
        else {
            return;
        };
        self.start_sheet(path);
    }

    fn start_sheet(&mut self, path: PathBuf) {
        if let Err(e) = self.sheet.start(path) {
            self.say(format!("Could not read that spreadsheet: {e}"), true);
        }
    }

    /// The label chosen in that window: its data and a first layout.
    fn from_sheet(&mut self, made: sheet_window::FromSheet) {
        let name = made.path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Labels".into());
        let csv = made.path.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv") || e.eq_ignore_ascii_case("txt"));
        self.cloud.usage.event("imported", if csv { "csv" } else { "excel" }, 0);
        self.blank(&name, made.size.0, made.size.1);
        let rows = made.source.count();
        let mut laid_out = Ok(());
        self.doc.apply(|p| {
            p.data = Some(std::sync::Arc::new(made.source));
            p.copies_column = made.copies;
            laid_out = crate::starter::data_fields(p, made.barcode.as_deref());
        });
        self.data.adopt(made.path, made.sheets, made.sheet);
        self.print.range = print_dialog::Range::All;
        self.record = 0;
        self.selection.clear();
        self.tab = RightTab::Data;
        match laid_out {
            Ok(()) => self.say(format!("{rows} label{}, one for each row. Move and edit what is on it, then print.", if rows == 1 { "" } else { "s" }), false),
            Err(e) => self.say(e, true),
        }
    }

    /// 001, 002, 003 with a barcode.
    fn quick_serial(&mut self) {
        self.blank("Serial labels", 50., 25.);
        let (w, h) = (self.doc.project.width, self.doc.project.height);
        self.doc.apply(|p| {
            p.series = 10;
            let mut text = Element::new(Kind::Text, "SN {{count:n,001}}", 2., 2., w - 4., h * 0.3);
            text.font_mm = 4.;
            text.style.align = crate::model::Align::Center;
            p.elements.push(text);
            let mut code = Element::new(
                Kind::Barcode,
                "{{count:n,001}}",
                w * 0.1,
                h * 0.42,
                w * 0.8,
                h * 0.5,
            );
            code.human_readable = true;
            code.font_mm = 2.2;
            p.elements.push(code);
        });
        self.print.repeat = 10;
        self.selection = Selection::from([0]);
        self.tab = RightTab::Properties;
        self.say("Numbers 001, 002, 003… Change the start, step and digits in the text; set how many under Print > Labels.", false);
    }

    /// A picture filling the label, in black and white (dither and level in Properties).
    fn quick_photo(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Images", &["png", "jpg", "jpeg", "bmp", "gif", "webp"])
            .pick_file()
        else {
            return;
        };
        let bytes = match std::fs::read(&path) {
            Ok(b) if image::load_from_memory(&b).is_ok() => b,
            _ => {
                self.say("That file is not a PNG, JPEG, BMP, GIF or WebP image", true);
                return;
            }
        };
        let img = image::load_from_memory(&bytes).expect("checked above");
        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Photo".into());
        // A 50 mm wide label in the picture's proportions (at most 100 mm tall).
        let ratio = img.height() as f32 / img.width().max(1) as f32;
        let (w, h) = (50., (50. * ratio).clamp(10., 100.));
        self.blank(&name, w, h);
        let source = path.to_string_lossy().into_owned();
        self.doc.apply(|p| {
            let mut e = Element::new(Kind::Image, &source, 0., 0., w, h);
            let (ew, eh) = if h / w > ratio {
                (w, w * ratio)
            } else {
                (h / ratio.max(0.001), h)
            };
            (e.x, e.y, e.width, e.height) = ((w - ew) / 2., (h - eh) / 2., ew, eh);
            e.image_look = crate::model::ImageLook::suggest(&img);
            e.image = Some(crate::model::EmbeddedImage {
                source: source.clone(),
                bytes,
            });
            p.elements.push(e);
        });
        self.selection = Selection::from([0]);
        self.tab = RightTab::Properties;
        self.say(
            "Adjust black and white, dither, brightness, contrast and invert in Properties.",
            false,
        );
    }

    /// The part of a PDF page as a label: the picture fills it, in black and white.
    fn pdf_label(&mut self, made: pdf_window::Created) {
        let Ok(img) = image::load_from_memory(&made.png) else {
            return;
        };
        let (w, h) = (made.width_mm, made.height_mm);
        self.blank(&made.name, w, h);
        let ratio = img.height() as f32 / img.width().max(1) as f32;
        let (ew, eh) = if h / w > ratio {
            (w, w * ratio)
        } else {
            (h / ratio.max(0.001), h)
        };
        let source = format!("{}.png", made.name);
        let mut look = crate::model::ImageLook::suggest(&img);
        if made.shipping {
            // Shipping labels are text and barcodes: crisp black and white.
            look.mode = crate::model::ImageMode::Threshold;
        }
        self.doc.apply(|p| {
            let mut e = Element::new(Kind::Image, &source, (w - ew) / 2., (h - eh) / 2., ew, eh);
            e.image_look = look;
            e.image = Some(crate::model::EmbeddedImage {
                source: source.clone(),
                bytes: made.png,
            });
            p.elements.push(e);
        });
        self.selection = Selection::from([0]);
        self.tab = RightTab::Print;
        self.say(
            format!(
                "{} is ready to print. Adjust black and white in Properties if needed.",
                made.name
            ),
            false,
        );
    }
}

/// A key held down repeats by itself: only a new press prints, or one long press would confirm
/// its own question.
fn fresh_press(ctx: &egui::Context) -> bool {
    !ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { key: Key::Enter | Key::P | Key::Space, pressed: true, repeat: true, .. })))
}
