//! Print dialog and background print jobs.
use super::theme::{self, row};
use crate::fonts::LabelFont;
use eframe::egui::{self, RichText, Vec2};
use crate::{
    model::{Calibration, Project},
    print::{self, JobState, Language, MediaSettings, PrinterInfo, Profile},
    render,
};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
};

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Range {
    Current,
    All,
    From,
    Picked,
}

pub(super) enum Msg {
    Progress(usize, usize, &'static str),
    /// The plan's print stations are all in use: (in use, limit).
    Limit(u32, u32),
    Done(Result<String, CutShort>),
}

/// A print that did not reach its end: why, and the labels that are surely out.
#[derive(Debug, PartialEq)]
pub(super) struct CutShort {
    pub message: String,
    pub labels: usize,
}

impl From<String> for CutShort {
    /// Nothing went out.
    fn from(message: String) -> Self {
        Self { message, labels: 0 }
    }
}

impl CutShort {
    /// It failed after data had gone to the printer, which may have printed more than is known.
    fn unsure(why: &str, labels: usize, all: usize) -> Self {
        let why = why.trim_end_matches('.');
        let message = match labels {
            0 => format!("{why}. Check whether labels came out before you print again."),
            _ => format!("{why}. At least {labels} of {all} labels were sent. Check the printer before you print again."),
        };
        Self { message, labels }
    }
}

/// What the print panel asks the app to open after a plan limit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlanRequest {
    /// The plan window, at its usage.
    Usage,
    /// Billing: one more print station on the plan.
    AddStation,
    /// Billing: choose a bigger plan.
    Upgrade,
}

/// Asks the plan before printing (this PC is a print station once it prints) and logs the
/// print for the team. Err((in use, limit)) when the plan's stations are all taken; a PC
/// removed from the plan lately is Err((0, 0)).
pub(super) fn plan_allows(
    info: &PrinterInfo,
    label: &str,
    labels: usize,
    copies: u32,
    via: Option<&str>,
) -> Result<(), (u32, u32)> {
    use crate::sync::account::{printer_key, PrintCheck};
    if cfg!(test) {
        return Ok(());
    }
    let address = if print::direct::is_direct(&info.port) {
        info.port.as_str()
    } else {
        info.name.as_str()
    };
    // Its own handle: a sync running meanwhile never holds up a print.
    let mut cloud = crate::sync::Cloud::open(crate::sync::desktop_folder());
    match cloud.check_print(
        &crate::sync::UreqHttp,
        &printer_key(address),
        &info.name,
        super::relay::kind_of(info),
        label,
        labels as u64,
        copies,
        via,
    ) {
        PrintCheck::Allowed => Ok(()),
        PrintCheck::StationLimit { used, limit } => Err((used, limit)),
        PrintCheck::Removed { .. } => Err((0, 0)),
    }
}

/// Who else prints on the plan, when this device may not.
pub(super) fn stations_taken(limit: u32) -> String {
    format!("All {limit} print stations (computers and phones) on your plan are in use.")
}

struct Job {
    rx: mpsc::Receiver<Msg>,
    cancel: Arc<AtomicBool>,
    progress: (usize, usize),
    stage: &'static str,
}

pub struct PrintDialog {
    /// The labels the last print made, or got to before it was cut short.
    pub job_labels: u64,
    /// The label it was, which may not be the one open by now.
    pub job_name: String,
    pub job_kind: String,
    pub printers: Vec<PrinterInfo>,
    /// A search for printers under way.
    finding: Option<mpsc::Receiver<Vec<PrinterInfo>>>,
    pub printer: String,
    pub profiles: BTreeMap<String, Profile>,
    pub copies: u32,
    pub range: Range,
    pub from: usize,
    pub to: usize,
    pub repeat: u32,
    pub history: Vec<String>,
    job: Option<Job>,
    pub last: Option<(bool, String)>,
    /// Render check of the first page to print, keyed by everything that decides it.
    validated: Option<(Option<String>, u64)>,
    /// Move to the next record after a successful one-by-one print.
    pub advance: bool,
    advance_on_success: bool,
    advance_ready: bool,
    paper_check: Option<String>,
    adder: super::add_printer::AddPrinter,
    /// A printer on another device of the account, chosen instead of one on this PC.
    pub remote: Option<super::relay::RemoteChoice>,
    remotes: super::relay::RemoteList,
    show_offline: bool,
    /// The printer settings, as the host side (printing for other devices) sees them.
    pub shared_profiles: Arc<std::sync::Mutex<BTreeMap<String, Profile>>>,
    /// Whether this PC's printers are offered to the account's other devices.
    pub share: Arc<AtomicBool>,
    /// The plan's station limit stopped the last print: (in use, limit).
    limit: Option<(u32, u32)>,
    /// The printer that limit stopped: another one may still print.
    limit_for: String,
    /// What to open for the plan (read by the app with `take_plan_request`).
    plan_request: Option<PlanRequest>,
    /// The plan allows printing through other devices, and the owner may buy more.
    pub remote_allowed: bool,
    pub can_bill: bool,
    /// Extra print stations can be added to this plan (Team and Business).
    pub can_add_station: bool,
    /// Values typed for the label's {{ask:…}} fields, by name.
    pub answers: BTreeMap<String, String>,
    /// The run a first key press offered: pressing again prints it. Printing one record
    /// after another keeps it, so the same key goes on.
    offered: Option<Offered>,
    /// What may spoil the labels of the run: the first at once, the others when `looking_on` ends.
    warnings: Vec<crate::print_check::Warning>,
    /// The first record that cannot print.
    stop: Option<crate::print_check::Warning>,
    /// The look through the rest of a run, in the background.
    looking_on: Option<LookingOn>,
    /// All of them are listed, not only the first two.
    all_warnings: bool,
    /// An object to select, and the page it is on: its warning was clicked.
    pub show_object: Option<(usize, Option<usize>)>,
}

/// The records of a run being looked at. Dropped for another run, it stops.
struct LookingOn {
    found: mpsc::Receiver<crate::print_check::Found>,
    cancel: Arc<AtomicBool>,
}

impl LookingOn {
    fn start(ctx: &egui::Context, project: Project, pages: Vec<usize>, font: LabelFont, printing: crate::print_check::Printing) -> Self {
        let (tx, found) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let (stop, ctx) = (cancel.clone(), ctx.clone());
        std::thread::spawn(move || {
            let seen = crate::print_check::check_run(&project, &pages, &font, printing, std::time::Duration::from_secs(4), &stop);
            if tx.send(seen).is_ok() {
                ctx.request_repaint();
            }
        });
        Self { found, cancel }
    }
}

impl Drop for LookingOn {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// A run named by a first key press, or just printed.
#[derive(Clone, Copy)]
struct Offered {
    run: u64,
    /// The first page of it: another record asks again.
    first: usize,
    at: std::time::Instant,
    /// Printed already: only the next record may follow on one key press.
    printed: bool,
}

/// How long a first key press waits for the second.
const OFFER: std::time::Duration = std::time::Duration::from_secs(6);
/// How long printing record after record goes on with one key press each. Later than this the
/// first press only says what will print, as before the first.
const ONE_BY_ONE: std::time::Duration = std::time::Duration::from_secs(60);

/// One unit of output: which data page of which (possibly filtered) project.
fn pages_for(
    project: &Project,
    range: Range,
    current: usize,
    from: usize,
    to: usize,
    picked: &[usize],
) -> (Project, Vec<usize>) {
    let per_page = project.grid.count().max(1);
    let total = project
        .data
        .as_ref()
        .map_or(1, |d| d.count().div_ceil(per_page).max(1));
    match range {
        Range::Current => (project.clone(), vec![current.min(total - 1)]),
        Range::All => (project.clone(), (0..total).collect()),
        Range::From => {
            let a = from.clamp(1, total) - 1;
            let b = to.clamp(a + 1, total);
            (project.clone(), (a..b).collect())
        }
        Range::Picked => {
            let mut subset = project.clone();
            if let Some(data) = &project.data {
                let mut d = (**data).clone();
                d.source_rows = picked
                    .iter()
                    .map(|i| data.source_rows.get(*i).copied().unwrap_or(*i))
                    .collect();
                d.rows = picked
                    .iter()
                    .filter_map(|i| data.rows.get(*i).cloned())
                    .collect();
                if d.rows.is_empty() {
                    return (subset, Vec::new());
                }
                let pages = d.rows.len().div_ceil(per_page);
                subset.data = Some(Arc::new(d));
                return (subset, (0..pages).collect());
            }
            (subset, vec![0])
        }
    }
}

/// Windows calls a printer of another computer \\\\COMPUTER\\Printer: "Printer on COMPUTER".
fn titled(name: &str) -> String {
    match name.strip_prefix(r"\\").and_then(|rest| rest.split_once('\\')) {
        Some((computer, printer)) if !printer.is_empty() => format!("{printer} on {computer}"),
        _ => name.to_string(),
    }
}

#[test]
fn a_shared_printer_has_a_plain_name() {
    assert_eq!(titled(r"\\OFFICE\4BARCODE 4B-2054N"), "4BARCODE 4B-2054N on OFFICE");
    assert_eq!(titled("Zebra ZD421"), "Zebra ZD421");
}

/// For a printer added by address, whether it answers (checked in the background).
fn reach_of(p: &PrinterInfo) -> Option<print::direct::Reach> {
    print::direct::is_direct(&p.port).then(|| print::direct::reach(&p.port))
}

fn offline(p: &PrinterInfo) -> bool {
    match reach_of(p) {
        Some(reach) => reach == print::direct::Reach::No,
        // PRINTER_STATUS_OFFLINE or PRINTER_STATUS_NOT_AVAILABLE. A paper
        // jam or a paused queue can coexist with either flag.
        None => p.status & (0x0080 | 0x1000) != 0,
    }
}

#[test]
fn offline_queues_are_distinct_from_busy_or_paused_queues() {
    for (status, hidden) in [(0, false), (1, false), (0x200, false), (0x80, true), (0x1010, true)] {
        assert_eq!(offline(&PrinterInfo { status, ..Default::default() }), hidden);
    }
}

/// The printer's state in words, and whether it is ready to print.
fn status_of(p: &PrinterInfo) -> (&'static str, bool) {
    use print::direct::Reach;
    match reach_of(p) {
        Some(Reach::Yes) => ("Ready", true),
        Some(Reach::No) => ("Not found", false),
        Some(Reach::Checking) => ("Checking…", false),
        None => match print::spool::status_text(p.status) {
            Some(s) => (s, false),
            None => ("Ready", true),
        },
    }
}

/// The numbered series of a run of `rows` rows: its own length when all of it prints (the
/// last row may then hold fewer labels), else 0 for every place filled.
fn run_series(project: &Project, rows: u32) -> u32 {
    project.series_end().filter(|end| rows as usize == end.div_ceil(project.grid.count().max(1))).unwrap_or(0) as u32
}

/// Pages and copies for a print run; without data, counters need one page per label.

fn plan(project: &Project, pages: Vec<usize>, copies: u32, repeat: u32) -> (Vec<usize>, u32) {
    if project.data.is_some() {
        (pages, copies)
    } else if project.has_counters() || project.series > 1 {
        ((0..repeat as usize).collect(), copies)
    } else {
        (pages, copies * repeat)
    }
}

impl PrintDialog {
    pub fn new(
        printer: Option<String>,
        profiles: BTreeMap<String, Profile>,
        history: Vec<String>,
    ) -> Self {
        let mut dialog = Self {
            printers: Vec::new(),
            finding: None,
            printer: printer.unwrap_or_default(),
            profiles,
            copies: 1,
            range: Range::Current,
            from: 1,
            to: 0,
            repeat: 1,
            history,
            job: None,
            last: None,
            validated: None,
            advance: true,
            advance_on_success: false,
            advance_ready: false,
            paper_check: None,
            adder: super::add_printer::AddPrinter::new(),
            remote: None,
            remotes: Default::default(),
            job_labels: 0,
            job_name: String::new(),
            job_kind: String::new(),
            show_offline: false,
            shared_profiles: Default::default(),
            share: Arc::new(AtomicBool::new(true)),
            limit: None,
            limit_for: String::new(),
            plan_request: None,
            remote_allowed: true,
            can_bill: true,
            can_add_station: false,
            answers: BTreeMap::new(),
            offered: None,
            warnings: Vec::new(),
            all_warnings: false,
            show_object: None,
            stop: None,
            looking_on: None,
        };
        dialog.find_printers();
        dialog
    }

    /// Looks for printers in the background: Windows asks network printers one by one, which
    /// takes seconds when one is away. The list on screen stays until the new one is there.
    pub fn find_printers(&mut self) {
        // One search at a time; its result is on the way.
        if self.finding.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        if cfg!(test) {
            let _ = tx.send(print::printers());
        } else {
            std::thread::spawn(move || tx.send(print::printers()));
        }
        self.finding = Some(rx);
        self.take_printers();
    }

    /// Looks at the label again before the next print, with the resolution the driver has by
    /// then. Asking the driver takes a moment, so only when it can have changed.
    pub fn look_again(&mut self) {
        self.validated = None;
    }

    /// The first search is still under way: there may well be a printer.
    pub fn looking(&self) -> bool {
        self.remote.is_none() && self.printers.is_empty() && self.finding.is_some()
    }

    /// Puts the printers found in place; whether it is still looking.
    fn take_printers(&mut self) -> bool {
        let Some(rx) = &self.finding else { return false };
        match rx.try_recv() {
            Ok(printers) => {
                self.printers = printers;
                self.finding = None;
                self.look_again();
                // One that is gone gives way to the usual one.
                if self.info().is_none() {
                    self.printer = self.printers.iter().find(|p| p.is_default).or(self.printers.first()).map(|p| p.name.clone()).unwrap_or_default();
                }
                false
            }
            Err(mpsc::TryRecvError::Empty) => true,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.finding = None;
                false
            }
        }
    }

    fn device_choices(&mut self, ui: &mut egui::Ui, d: &crate::sync::relay::RemoteDevice) {
        let pal = theme::palette(ui.ctx());
        ui.horizontal(|ui| {
            ui.label(RichText::new(&d.device).strong().color(if d.online { pal.text } else { pal.muted }));
            if d.online {
                theme::chip(ui, "Online", pal.success);
            } else {
                theme::chip(ui, "Offline", pal.muted).on_hover_text("Open LL Studio on it to print there; a print sent now waits up to 30 minutes");
            }
        });
        for p in &d.printers {
            let on = self.remote.as_ref().is_some_and(|r| r.host == d.host && r.printer == p.id);
            let text = format!("     {}  ·  {}", p.name, p.kind);
            if ui.selectable_label(on, RichText::new(text).color(if d.online { pal.text } else { pal.muted }))
                .on_hover_text(format!("Prints through {} with its own printer settings", d.device))
                .clicked()
            {
                self.remote = Some(super::relay::RemoteChoice { host: d.host.clone(), device: d.device.clone(), printer: p.id.clone(), name: p.name.clone(), dpi: p.dpi });
                self.paper_check = None;
                ui.memory_mut(|m| m.close_popup());
            }
        }
    }

    /// The chosen printer's state in words and whether it can print; None without a printer.
    /// The status bar and the panel show the same.
    pub fn status(&self) -> Option<(&'static str, bool)> {
        match &self.remote {
            Some(r) => Some(match self.remotes.known(&r.host) {
                Some(true) => ("Online", true),
                Some(false) => ("Offline", false),
                None => ("Checking…", true),
            }),
            None => self.info().map(status_of),
        }
    }

    /// The "Add a printer" window is open.
    pub fn adding(&self) -> bool {
        self.adder.open
    }

    /// Printer settings are persistent, customer values and record choices are not.
    pub fn new_document(&mut self, project: &Project) {
        self.offered = None;
        self.all_warnings = false;
        self.answers.clear();
        self.validated = None;
        self.copies = 1;
        // A numbered series keeps its length (set here or on the phone).
        self.repeat = if project.data.is_none() { (project.records().div_ceil(project.grid.count().max(1)) as u32).max(1) } else { 1 };
        self.range = if crate::print_plan::has_quantities(project) { Range::All } else { Range::Current };
        self.from = 1;
        self.to = 0;
        self.advance_on_success = false;
        self.advance_ready = false;
    }

    /// Keeps the host side's copy of the printer settings current (call every frame).
    pub fn share_profiles(&self) {
        if let Ok(mut shared) = self.shared_profiles.lock() {
            if *shared != self.profiles {
                *shared = self.profiles.clone();
            }
        }
    }

    /// Whether a printer is chosen (here or on another device).
    fn has_printer(&self) -> bool {
        self.remote.is_some() || self.info().is_some()
    }

    /// What the printer is called in messages and history.
    pub fn printer_label(&self) -> String {
        match &self.remote {
            Some(r) => format!("{} on {}", r.name, r.device),
            None => self.printer.clone(),
        }
    }

    /// The printer as a person calls it.
    pub fn printer_title(&self) -> String {
        match &self.remote {
            Some(r) => format!("{} on {}", titled(&r.name), r.device),
            None => titled(&self.printer),
        }
    }

    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    pub fn info(&self) -> Option<&PrinterInfo> {
        self.printers.iter().find(|p| p.name == self.printer)
    }

    pub fn profile(&self) -> Profile {
        self.profiles
            .get(&self.printer)
            .cloned()
            .unwrap_or_default()
    }

    fn calibration(&self, project: &Project) -> Calibration {
        let mut c = self.profile().calibration;
        c.x += project.offset_x;
        c.y += project.offset_y;
        c
    }

    /// How finely the chosen printer prints, and where: for the look before printing.
    fn printing(&self, project: &Project) -> crate::print_check::Printing {
        if let Some(remote) = &self.remote {
            // Its own shift is set there.
            let calibration = Calibration { x: project.offset_x, y: project.offset_y, ..Default::default() };
            return crate::print_check::Printing::new(if remote.dpi == 0 { 203 } else { remote.dpi }, calibration);
        }
        let dpi = self.info().map_or(203, |i| print::render_dpi(&self.profile(), i, project.width, project.height, 600.));
        crate::print_check::Printing::new(dpi, self.calibration(project))
    }

    pub fn language(&self) -> Language {
        if self.remote.is_some() {
            // The other device decides; offer only what works everywhere.
            return Language::Gdi;
        }
        self.info()
            .map(|i| print::effective_language(&self.profile(), i))
            .unwrap_or(Language::Gdi)
    }

    /// Polls a running job; returns a finished message for the status bar.
    pub fn poll(&mut self, ctx: &egui::Context) -> Option<(bool, String)> {
        if self.take_printers() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        let printer = self.printer_label();
        let job = self.job.as_mut()?;
        let mut finished = None;
        while let Ok(msg) = job.rx.try_recv() {
            match msg {
                Msg::Progress(done, total, stage) => {
                    job.progress = (done, total);
                    job.stage = stage;
                }
                Msg::Limit(used, limit) => {
                    self.limit = Some((used, limit));
                    self.limit_for = printer.clone();
                }
                Msg::Done(result) => finished = Some(result),
            }
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(80));
        let result = finished?;
        self.job = None;
        let result = result.map_err(|cut| {
            self.job_labels = cut.labels as u64;
            cut.message
        });
        let entry = match &result {
            Ok(m) | Err(m) => format!("{} · {m}", chrono::Local::now().format("%d %b %H:%M")),
        };
        self.history.insert(0, entry);
        self.history.truncate(200);
        let out = match result {
            Ok(m) => (false, m),
            Err(m) => (true, m),
        };
        if !out.0 && self.advance_on_success {
            self.advance_ready = true;
        }
        self.advance_on_success = false;
        self.last = Some(out.clone());
        self.find_printers();
        Some(out)
    }

    fn start(
        &mut self,
        project: Project,
        pages: Vec<usize>,
        copies: u32,
        font: LabelFont,
        calibration_sheet: bool,
    ) {
        let labels = if calibration_sheet { 1 } else { crate::print_plan::totals(&project, &pages).1 };
        self.job_labels = labels as u64 * copies as u64;
        self.job_name = project.name.clone();
        self.job_kind = if self.remote.is_some() { "remote".into() } else { format!("{:?}", self.language()).to_lowercase() };
        if let Some(choice) = self.remote.clone() {
            self.start_remote(choice, project, pages, copies, calibration_sheet);
            return;
        }
        let Some(info) = self.info().cloned() else {
            return;
        };
        let profile = self.profile();
        let calibration = self.calibration(&project);
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        let total = pages.len();
        self.last = None;
        self.limit = None;
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Progress(0, total, "Checking the plan"));
            if let Err((used, limit)) = plan_allows(&info, &project.name, labels, copies, None) {
                let message = if limit == 0 {
                    "This PC was removed from your plan in the last 30 days, so it cannot print on it yet. Nothing was sent.".to_string()
                } else {
                    let _ = tx.send(Msg::Limit(used, limit));
                    format!("{} Nothing was sent.", stations_taken(limit))
                };
                let _ = tx.send(Msg::Done(Err(message.into())));
                return;
            }
            let result = run_job(
                &info,
                &profile,
                &project,
                &pages,
                copies,
                &font,
                calibration,
                calibration_sheet,
                &tx,
                &stop,
            );
            let _ = tx.send(Msg::Done(result));
        });
        self.job = Some(Job {
            rx,
            cancel,
            progress: (0, total),
            stage: "Preparing",
        });
    }

    /// Sends the job to another device's printer and follows it.
    fn start_remote(
        &mut self,
        choice: super::relay::RemoteChoice,
        project: Project,
        pages: Vec<usize>,
        copies: u32,
        alignment: bool,
    ) {
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        self.last = None;
        std::thread::spawn(move || {
            let progress = |step: super::relay::Step| {
                let stage = match step {
                    super::relay::Step::Sending => "Sending to",
                    super::relay::Step::Waiting { online: true } => "Waiting for",
                    super::relay::Step::Waiting { online: false } => {
                        "Waiting for LL Studio to open on"
                    }
                    super::relay::Step::Printing => "Printing on",
                    super::relay::Step::Lost => "No connection. Still trying to reach",
                };
                let _ = tx.send(Msg::Progress(0, 1, stage));
            };
            let result = super::relay::send(
                &choice, &project, &pages, copies, alignment, &stop, &progress,
            );
            let _ = tx.send(Msg::Done(result.map_err(CutShort::from)));
        });
        self.job = Some(Job {
            rx,
            cancel,
            progress: (0, 1),
            stage: "Sending to",
        });
    }

    /// Print settings as a side panel next to the canvas, so the label stays visible and
    /// records can be printed one after another (the canvas is the preview). Settings sit
    /// in cards that scroll; the Print button stays pinned at the bottom.
    #[allow(clippy::too_many_arguments)]
    pub fn panel(
        &mut self,
        ui: &mut egui::Ui,
        project: &mut Project,
        font: &LabelFont,
        current: usize,
        picked: &[usize],
        generation: u64,
        print_now: bool,
    ) -> Option<(bool, String)> {
        let pal = theme::palette(ui.ctx());
        let mut message = None;
        let has_data = project.data.is_some();
        let per_page = project.grid.count().max(1);
        let total = project
            .data
            .as_ref()
            .map_or(1, |d| d.count().div_ceil(per_page).max(1));
        if has_data {
            // Only zero is unset. 1–1 is a deliberate one-record selection.
            self.from = self.from.clamp(1, total);
            self.to = if self.to == 0 { total } else { self.to.clamp(self.from, total) };
            if picked.is_empty() && self.range == Range::Picked {
                self.range = Range::Current;
            }
        }

        // What this print is, worked out first so the pinned footer can show it.
        let (subset, pages) = pages_for(project, self.range, current, self.from, self.to, picked);
        // Fields asked for at print time ({{ask:Name}}), filled from what is typed below.
        let asks = crate::data::asks(project);
        let mut subset = if asks.is_empty() { subset } else { crate::data::answer_asks(&subset, &self.answers) };
        subset.series = run_series(project, self.repeat);
        let subset = subset;
        // Fields left empty stop the print, so no label goes out with a blank in it.
        let missing: Vec<&str> = asks
            .iter()
            .filter(|(name, default)| self.answers.get(name).map_or(default.is_empty(), |v| v.trim().is_empty()))
            .map(|(name, _)| name.as_str())
            .collect();
        // Every label counted once: quantities from the sheet, empty places on the last sheet.
        let (sheets, labels) = if has_data {
            crate::print_plan::totals(&subset, &pages)
        } else {
            let rows = self.repeat as usize;
            (rows, subset.series_end().unwrap_or(rows * per_page))
        };
        let (sheets, labels) = (sheets * self.copies as usize, labels * self.copies as usize);
        let quantities = crate::print_plan::has_quantities(project);
        let unreadable = crate::print_plan::problem(&subset, &pages);
        let length_mm = sheets as f32 * (project.height + project.gap_mm);
        let stock = if crate::units::inches() {
            if length_mm < 304.8 { format!("{:.1} in", length_mm / 25.4) } else { format!("{:.1} ft", length_mm / 304.8) }
        } else if length_mm < 1000. {
            format!("{length_mm:.0} mm")
        } else {
            format!("{:.2} m", length_mm / 1000.)
        };
        // Validate the first page to print (the canvas shows what it looks like).
        let first = pages.first().copied().unwrap_or(0);
        let key = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (generation, self.range as u8, first, &self.printer, &self.answers).hash(&mut h);
            (picked, self.from, self.to, self.printer_label()).hash(&mut h);
            // Its resolution and shift decide what scans and what falls off the paper.
            format!("{:?} {:?}", self.profiles.get(&self.printer), self.remote.as_ref().map(|r| r.dpi)).hash(&mut h);
            h.finish()
        };
        if self.validated.as_ref().map(|(_, k)| *k) != Some(key) {
            // The first label that really prints: a record with 0 copies may hold anything.
            let (shown, run) = match crate::print_plan::expand(&subset, &pages) {
                Ok((filled, pages)) if quantities => (std::borrow::Cow::Owned(filled), pages),
                _ => (std::borrow::Cow::Borrowed(&subset), pages.clone()),
            };
            let page = run.first().copied().unwrap_or(0);
            let printing = self.printing(&shown);
            let problem = render::render_row(&shown, Calibration::default(), printing.dpi, font, false, page).err();
            self.warnings = if problem.is_none() { crate::print_check::check(&shown, page, font, printing) } else { Vec::new() };
            self.validated = Some((problem, key));
            self.stop = None;
            // The others are looked at meanwhile, so the window never waits for a long sheet.
            self.looking_on = (run.len() > 1).then(|| LookingOn::start(ui.ctx(), shown.into_owned(), run, font.clone(), printing));
        }
        if let Some(found) = self.looking_on.as_ref().and_then(|l| l.found.try_recv().ok()) {
            (self.stop, self.warnings) = (found.stop, found.warnings);
            self.looking_on = None;
        }
        let problem = self.validated.as_ref().and_then(|(p, _)| p.clone()).or_else(|| self.stop.as_ref().map(|s| s.text.clone()))
            // Without the answers a code has no value yet; that is asked for by itself.
            .filter(|_| missing.is_empty());
        if self.limit.is_some() && self.limit_for != self.printer_label() {
            self.limit = None;
        }

        // ---------------- pinned footer: Print ----------------
        egui::TopBottomPanel::bottom("print-footer")
            .resizable(false)
            .show_separator_line(true)
            .frame(egui::Frame::new().fill(pal.panel).inner_margin(egui::Margin { left: 0, right: 0, top: 8, bottom: 2 }))
            .show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{labels} label{} · ≈ {stock} of stock", if labels == 1 { "" } else { "s" })).color(pal.muted).small());
                    if self.has_printer() {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add(egui::Label::new(RichText::new(format!("to {}", self.printer_title())).color(pal.muted).small()).truncate());
                        });
                    }
                });
                ui.add_space(4.);
                if let Some((used, limit)) = self.limit.filter(|_| self.job.is_none()) {
                    egui::Frame::new().fill(pal.warning.gamma_multiply(0.12)).corner_radius(8).inner_margin(10).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(stations_taken(limit)).strong().color(pal.text)).on_hover_text(format!("{used} printed in the last 30 days"));
                        let how = if self.can_add_station { "Add this PC to your plan, or remove one you no longer use." } else { "Choose a plan with more of them, or remove one you no longer use." };
                        ui.label(RichText::new(format!("Each prints on any number of printers. {how}")).color(pal.muted).small());
                        ui.horizontal_wrapped(|ui| {
                            if self.can_bill {
                                if self.can_add_station && theme::primary_button(ui, Some("plus"), "Add a print station").clicked() {
                                    self.plan_request = Some(PlanRequest::AddStation);
                                }
                                if theme::secondary_button(ui, Some("star"), "Choose a plan").clicked() {
                                    self.plan_request = Some(PlanRequest::Upgrade);
                                }
                            }
                            if theme::secondary_button(ui, None, "See stations in use").clicked() {
                                self.plan_request = Some(PlanRequest::Usage);
                            }
                            if theme::secondary_button(ui, Some("refresh"), "Try again").on_hover_text("After adding or removing a station").clicked() {
                                self.limit = None;
                            }
                        });
                    });
                    ui.add_space(4.);
                }
                if let Some(job) = &self.job {
                    let (done, total) = job.progress;
                    let text = match &self.remote {
                        Some(r) => format!("{} {}…", job.stage, r.device),
                        None => format!("{} {done}/{total}", job.stage),
                    };
                    ui.horizontal(|ui| {
                        ui.add(egui::ProgressBar::new(done as f32 / total.max(1) as f32).text(text).fill(pal.accent.gamma_multiply(0.35)).desired_width(ui.available_width() - 84.));
                        if theme::secondary_button(ui, Some("x"), "Stop").on_hover_text("Cancel the remaining pages").clicked() {
                            job.cancel.store(true, Ordering::Relaxed);
                        }
                    });
                } else {
                    let (pages, copies) = plan(&subset, pages.clone(), self.copies, self.repeat);
                    let enabled = self.has_printer() && self.limit.is_none() && labels > 0 && unreadable.is_none() && !pages.is_empty() && problem.is_none() && missing.is_empty();
                    let label = if has_data && self.range == Range::Current && !quantities {
                        format!("Print {} {}", if per_page > 1 { "sheet" } else { "record" }, current + 1)
                    } else {
                        format!("Print {labels} label{}", if labels == 1 { "" } else { "s" })
                    };
                    // What may spoil the label. It never stops the print; a click shows the object.
                    let many = self.warnings.len() > 3 && !self.all_warnings;
                    // A long list scrolls, so the Print button stays in reach.
                    if !self.warnings.is_empty() { egui::ScrollArea::vertical().id_salt("print-warnings").max_height(130.).auto_shrink([false, true]).show(ui, |ui| for w in self.warnings.iter().take(if many { 2 } else { usize::MAX }) {
                        let link = ui.add(egui::Button::image_and_text(theme::icon_image(ui, "alert", 14., pal.warning), RichText::new(&w.text).color(pal.warning).small().underline()).frame(false).wrap());
                        theme::focus_ring(ui, &link);
                        if link.on_hover_text("Click to select it").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            self.show_object = Some((w.element, w.record.map(|r| r / per_page)));
                        }
                    }); }
                    if many {
                        let more = ui.add(egui::Button::new(RichText::new(format!("Show {} more", self.warnings.len() - 2)).color(pal.warning).small().underline()).frame(false));
                        theme::focus_ring(ui, &more);
                        self.all_warnings |= more.clicked();
                    }
                    let button = ui
                        .add_enabled_ui(enabled, |ui| {
                            theme::wide_button(ui, "printer", &label)
                        })
                        .inner
                        .on_hover_text("Ctrl+P or Enter, twice");
                    super::tour::mark(ui, "tour-print", button.rect);
                    // From the keyboard the first press only says what will print, so a stray
                    // Enter never starts a job. Going through records one by one, it goes on.
                    let one_by_one = {
                        use std::hash::{Hash, Hasher};
                        let mut h = std::collections::hash_map::DefaultHasher::new();
                        // Another quantity in the sheet is another run: it is shown before it prints.
                        (self.copies, generation, self.printer_label(), &self.answers, if quantities { labels } else { 0 }).hash(&mut h);
                        h.finish()
                    };
                    let run = if has_data && self.range == Range::Current { one_by_one } else { key ^ u64::from(copies) ^ ((pages.len() as u64) << 32) };
                    let now = std::time::Instant::now();
                    // The question was about this very label; another record asks again.
                    let waiting = self.offered.is_some_and(|o| !o.printed && o.run == run && o.first == first && o.at.elapsed() < OFFER);
                    // One record after another (the panel moved on to the next by itself): the same key goes on.
                    let again = self.offered.is_some_and(|o| o.printed && o.run == run && first == o.first + 1 && o.at.elapsed() < ONE_BY_ONE)
                        && has_data
                        && self.range == Range::Current
                        && self.advance
                        && matches!(self.last, Some((false, _)));
                    // Enter or Space on the focused button is a key press like any other.
                    let by_key = button.clicked() && !button.clicked_by(egui::PointerButton::Primary) && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space));
                    let print_now = print_now || by_key && super::fresh_press(ui.ctx());
                    if print_now && enabled && !waiting && !again {
                        self.offered = Some(Offered { run, first, at: now, printed: false });
                        self.last = None;
                    } else if (button.clicked() && !by_key || print_now) && enabled {
                        self.offered = Some(Offered { run, first, at: now, printed: true });
                        self.advance_on_success = has_data && self.range == Range::Current && self.advance;
                        self.start(subset.clone(), pages, copies, font.clone(), false);
                    } else if waiting && enabled && self.last.is_none() {
                        ui.label(RichText::new(format!("Press Enter again to print on {}", self.printer_title())).color(pal.accent));
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
                    }
                }
                if self.looking() {
                    ui.label(RichText::new("Looking for printers…").color(pal.muted));
                } else if !self.has_printer() {
                    ui.colored_label(pal.warning, "Choose a printer above, or add one with +");
                }
                if let Some(problem) = &problem {
                    ui.colored_label(pal.danger, format!("Cannot print yet: {problem}"));
                    if let Some(stop) = &self.stop {
                        if theme::secondary_button(ui, None, "Show it").clicked() {
                            self.show_object = Some((stop.element, stop.record.map(|r| r / per_page)));
                        }
                    }
                }
                if let Some(problem) = &unreadable {
                    ui.colored_label(pal.danger, problem);
                } else if quantities && labels == 0 {
                    ui.colored_label(pal.warning, "The copies column is 0 or blank for these records");
                }
                if !missing.is_empty() {
                    ui.colored_label(pal.warning, format!("Fill in {} above to print", missing.join(", ")));
                }
                if let Some((error, text)) = &self.last {
                    ui.colored_label(if *error { pal.danger } else { pal.success }, text);
                }
            });

        egui::CentralPanel::default().frame(egui::Frame::NONE).show_inside(ui, |ui| {
        let settings = egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width() - 6.);
            ui.add_space(4.);

            // ---------------- printer ----------------
            card(ui, |ui| {
                card_title(ui, "printer", "Printer");
                let choice = ui
                    .horizontal(|ui| {
                        let mut devices = self.remotes.devices(ui.ctx());
                        devices.retain(|d| self.remote_allowed && !d.printers.is_empty());
                        let shown = match &self.remote {
                            Some(r) => format!("{}  ·  on {}", r.name, r.device),
                            None if self.looking() => "Looking for printers…".to_string(),
                            None if self.printer.is_empty() => "No printer".to_string(),
                            None => titled(&self.printer),
                        };
                        // The list takes what the two buttons leave; a long name is cut short.
                        let width = ui.available_width() - 92.;
                        ui.allocate_ui(Vec2::new(width, 30.), |ui| {
                        egui::ComboBox::from_id_salt("printer")
                            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                            .width(width)
                            .truncate()
                            .selected_text(shown)
                            .show_ui(ui, |ui| {
                                // Printers added by address (Bluetooth, network…) count as on
                                // this PC only while they answer.
                                let (here, away): (Vec<PrinterInfo>, Vec<PrinterInfo>) = self
                                    .printers
                                    .iter().cloned()
                                    .partition(|p| !offline(p));
                                let offline = away.len() + devices.iter().filter(|d| !d.online).map(|d| d.printers.len()).sum::<usize>();
                                if !here.is_empty() {
                                    ui.label(RichText::new("ON THIS PC").small().color(pal.muted));
                                }
                                for p in &here {
                                    let status = status_of(p);
                                    let text = format!("{}{}  ·  {}", titled(&p.name), if p.is_default { " (default)" } else { "" }, status.0);
                                    if ui.selectable_label(self.remote.is_none() && p.name == self.printer, text).on_hover_text(format!("Driver: {}\nPort: {}", p.driver, p.port)).clicked() {
                                        self.printer = p.name.clone();
                                        self.remote = None;
                                        self.paper_check = None;
                                        ui.memory_mut(|m| m.close_popup());
                                    }
                                }
                                if devices.is_empty() || devices.iter().any(|d| d.online) {
                                    ui.add_space(4.);
                                    ui.label(RichText::new("ON YOUR OTHER DEVICES").small().color(pal.muted));
                                }
                                if !self.remote_allowed {
                                    ui.label(RichText::new("Print on the printer of your phone or another PC: part of the Team plan and up.").small().color(pal.muted));
                                    if ui.small_button(if self.can_bill { "Upgrade to Team" } else { "See plans" }).clicked() {
                                        self.plan_request = Some(PlanRequest::Upgrade);
                                        ui.memory_mut(|m| m.close_popup());
                                    }
                                } else if devices.is_empty() {
                                    ui.label(RichText::new("None yet. Printers on your phone or other PCs show here while LL Studio is open on them.").small().color(pal.muted));
                                }
                                for d in devices.iter().filter(|d| d.online) {
                                    self.device_choices(ui, d);
                                }
                                if offline > 0 {
                                    ui.separator();
                                    let label = if self.show_offline { "Show less".to_owned() }
                                        else { format!("Show more ({offline} offline)") };
                                    if ui.button(label).clicked() {
                                        self.show_offline = !self.show_offline;
                                    }
                                    if self.show_offline {
                                        if !away.is_empty() {
                                            ui.label(RichText::new("OFFLINE ON THIS PC").small().color(pal.muted));
                                        }
                                        for p in away {
                                            let text = format!("{}  ·  {}", titled(&p.name), status_of(&p).0);
                                            if ui.selectable_label(self.remote.is_none() && p.name == self.printer, RichText::new(text).color(pal.muted))
                                                .on_hover_text("Check power and the connection. For Bluetooth, bring the printer closer.").clicked()
                                            {
                                                self.printer = p.name.clone();
                                                self.remote = None;
                                                self.paper_check = None;
                                                ui.memory_mut(|m| m.close_popup());
                                            }
                                        }
                                        if devices.iter().any(|d| !d.online) {
                                            ui.label(RichText::new("OFFLINE ON OTHER DEVICES").small().color(pal.muted));
                                        }
                                        for d in devices.iter().filter(|d| !d.online) {
                                            self.device_choices(ui, d);
                                        }
                                    }
                                }
                            });
                        });
                        if theme::icon_button(ui, "plus", "Add a printer: network, USB, serial, Bluetooth LE or AirPrint").clicked() {
                            self.adder.open = true;
                        }
                        theme::icon_button(ui, "refresh", "Refresh printers").clicked()
                    });
                super::tour::mark(ui, "tour-printer", choice.response.rect);
                if choice.inner {
                    print::direct::recheck();
                    self.find_printers();
                }
                if self.printers.iter().any(|p| reach_of(p) == Some(print::direct::Reach::Checking)) {
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
                }
                if let Some(name) = self.adder.show(ui.ctx()) {
                    // An older search must not take the new one out again.
                    self.finding = None;
                    self.printers = print::printers();
                    self.printer = name;
                    self.paper_check = None;
                }
                if let Some(r) = self.remote.clone() {
                    let online = self.remotes.devices(ui.ctx()).iter().find(|d| d.host == r.host).map(|d| d.online);
                    ui.horizontal_wrapped(|ui| {
                        match online {
                            Some(true) => theme::chip(ui, &format!("{} is online", r.device), pal.success),
                            Some(false) => theme::chip(ui, &format!("{} is offline", r.device), pal.warning),
                            None => theme::chip(ui, &format!("{} no longer offers it", r.device), pal.danger),
                        };
                    });
                    ui.label(RichText::new(format!("Printed by {} with its own printer settings. If it is offline, the print waits until LL Studio opens there (up to 30 minutes).", r.device)).color(pal.muted).small());
                }
                if let Some(info) = self.info().filter(|_| self.remote.is_none()).cloned() {
                    let language = self.language();
                    ui.horizontal_wrapped(|ui| {
                        match status_of(&info) {
                            (s, true) => theme::chip(ui, s, pal.success),
                            (s, false) => theme::chip(ui, s, pal.warning),
                        };
                        if reach_of(&info) == Some(print::direct::Reach::No) && ui.small_button("Try again").on_hover_text("Check the power and the connection, then look for it again").clicked() {
                            print::direct::recheck();
                        }
                        theme::chip(ui, language.short(), pal.accent);
                        if info.jobs > 0 {
                            theme::chip(ui, &format!("{} in queue", info.jobs), pal.muted);
                        }
                        // A network Zebra or TSPL printer says whether it has paper, its head is shut…
                        if self.job.is_none() && info.port.starts_with("tcp://") && matches!(language, Language::Zpl | Language::Tspl) {
                            match print::status::latest(&info.port, language) {
                                Some(Ok(s)) => {
                                    theme::chip(ui, &s.text(), if s.ready() { pal.success } else { pal.danger })
                                        .on_hover_text("What the printer reports about itself (asked every 15 seconds)");
                                }
                                Some(Err(e)) => {
                                    theme::chip(ui, "No status", pal.muted).on_hover_text(e);
                                }
                                None => {
                                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
                                }
                            }
                        }
                    });
                }
            });

            // ---------------- what ----------------
            card(ui, |ui| {
                card_title(ui, "copy", "What to print");
                if has_data {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.;
                        let n = picked.len();
                        if per_page > 1 {
                            segment(ui, &mut self.range, Range::Current, "This sheet", true, "Print the sheet shown on the canvas; the arrows beside it move between sheets");
                        } else {
                            segment(ui, &mut self.range, Range::Current, "This record", true, "Print the record shown on the canvas; the arrows beside the label move between records");
                        }
                        segment(ui, &mut self.range, Range::All, "All", true, "Print every record in the data");
                        segment(ui, &mut self.range, Range::From, "Range", true, if per_page > 1 { "Print a range of sheets" } else { "Print a range of records" });
                        segment(ui, &mut self.range, Range::Picked, &format!("Ticked · {n}"), n > 0, "Print only the records ticked in the Data tab");
                    });
                    match self.range {
                        Range::Current => {
                            ui.label(RichText::new(format!("{} {} of {total}", if per_page > 1 { "Sheet" } else { "Record" }, current + 1)).color(pal.muted));
                            let one = if per_page > 1 { "sheet" } else { "record" };
                            theme::checkbox(ui, &mut self.advance, format!("Then go to the next {one}")).on_hover_text(format!("Print one by one: each Print moves on to the next {one}"));
                        }
                        Range::All => {
                            let records = project.data.as_ref().map_or(0, |d| d.count());
                            ui.label(RichText::new(format!("All {records} record{}", if records == 1 { "" } else { "s" })).color(pal.muted));
                        }
                        Range::From => {
                            row(ui, "From", |ui| stepper(ui, &mut self.from, 1, total, 1., |v| format!("{v:.0}")));
                            self.to = self.to.max(self.from);
                            let from = self.from;
                            row(ui, "To", |ui| stepper(ui, &mut self.to, from, total, 1., |v| format!("{v:.0}")));
                        }
                        Range::Picked => {
                            ui.label(RichText::new(format!("{} record{} ticked in the Data tab", picked.len(), if picked.len() == 1 { "" } else { "s" })).color(pal.muted));
                        }
                    }
                    if !picked.is_empty() && self.range != Range::Picked {
                        let what = match self.range {
                            Range::All => "This prints every record",
                            Range::From if per_page > 1 => "This prints the sheets from–to",
                            Range::From => "This prints the records from–to",
                            _ if per_page > 1 => "This prints the sheet shown",
                            _ => "This prints the record shown",
                        };
                        ui.label(RichText::new(format!("{what}. Choose “Ticked” to print only the {} you ticked.", picked.len())).color(pal.warning).small());
                    }
                } else {
                    // A multi-up roll prints a whole row of labels per page.
                    row(ui, if per_page > 1 { "Rows" } else { "Labels" }, |ui| {
                        stepper(ui, &mut self.repeat, 1, 9999, 1., |v| format!("{v:.0}"))
                    });
                }
                row(ui, "Copies", |ui| stepper(ui, &mut self.copies, 1, 999, 1., |v| format!("{v:.0}")))
                    .on_hover_text(if has_data { "Copies of each record" } else { "Copies of each label" });
                if let Some(column) = project.copies_column.as_ref().filter(|_| quantities) {
                    ui.label(RichText::new(format!("Each record prints as often as “{column}” says. Change this in the Data tab.")).color(pal.muted).small());
                }
            });

            // Values the label asks for at every print ({{ask:Name}} fields).
            if !asks.is_empty() {
                card(ui, |ui| {
                    card_title(ui, "type", "Fill in before printing");
                    for (name, default) in &asks {
                        let value = self.answers.entry(name.clone()).or_insert_with(|| default.clone());
                        let empty = value.trim().is_empty();
                        row(ui, name, |ui| {
                            let mut edit = egui::TextEdit::singleline(value)
                                .hint_text(theme::hint(ui, "Type a value"))
                                .min_size(Vec2::new(0., 24.))
                                .desired_width(f32::INFINITY);
                            if empty {
                                edit = edit.background_color(pal.warning.gamma_multiply(0.12));
                            }
                            ui.add(edit)
                        });
                    }
                    ui.label(RichText::new("Printed on every label of this run.").color(pal.muted).small());
                });
            }

            // Values typed at print time (like a data-entry form).
            if let Some(data) = project.data.as_mut() {
                if data.name == "Manual entry" {
                    card(ui, |ui| {
                        card_title(ui, "type", "Values for this print");
                        let row = (current * per_page).min(data.rows.len().saturating_sub(1));
                        let headers = data.headers.clone();
                        egui::Grid::new("print-values").num_columns(2).spacing([8., 4.]).show(ui, |ui| {
                            for (c, header) in headers.iter().enumerate() {
                                ui.label(RichText::new(header).color(pal.muted));
                                let mut value = data.rows[row][c].clone();
                                if ui.add(egui::TextEdit::singleline(&mut value).desired_width(f32::INFINITY)).changed() {
                                    Arc::make_mut(data).set_cell(row, c, value);
                                }
                                ui.end_row();
                            }
                        });
                    });
                }
            }

            // ---------------- quality ----------------
            let language = self.language();
            card(ui, |ui| {
                card_title(ui, "sun", "Print quality");
                row(ui, "Darkness", |ui| {
                    stepper(ui, &mut project.print_darkness, 1, 15, 1., |v| format!("{v:.0} · {}", darkness_word(v as u8)))
                })
                .on_hover_text("Print-head heat: higher is darker");
                if language != Language::Gdi {
                    row(ui, "Speed", |ui| {
                        stepper(ui, &mut project.print_speed, 0, 8, 1., |v| if v < 0.5 { "Auto".into() } else { format!("{v:.0} in/s") })
                    })
                    .on_hover_text("Slower prints darker and sharper; Auto keeps the printer's own speed");
                }
                let note = if self.remote.is_some() {
                    "The other device prints at its printer's own speed."
                } else if language == Language::Gdi {
                    "Through the Windows driver, darkness is applied as image tone; speed is set in the driver."
                } else {
                    "Darkness and speed go to the printer with each job."
                };
                ui.label(RichText::new(note).color(pal.muted).small());
            });

            // ---------------- paper and position ----------------
            let mut profile = self.profile();
            let before = profile.clone();
            let remote = self.remote.clone();
            let gap = mm(project.gap_mm);
            // The label's own: gap, where it sits on the stock, upside down. These travel
            // with the label (also to another device's printer).
            let summary = format!(
                "Gap {gap} · offset {}, {}{}",
                mm(project.offset_x),
                mm(project.offset_y),
                if project.print_flip { " · upside down" } else { "" }
            );
            fold(ui, "print-paper", "move", "Paper and position", &summary, |ui| {
                row(ui, "Gap", |ui| stepper(ui, &mut project.gap_mm, 0., 20., 0.5, |v| mm(v as f32)))
                    .on_hover_text("Blank space between labels on the roll");
                row(ui, "Move right", |ui| stepper(ui, &mut project.offset_x, -20., 20., 0.5, |v| mm(v as f32)))
                    .on_hover_text("Moves the print right on this label; negative moves it left. Drag the value for fine steps.");
                row(ui, "Move down", |ui| stepper(ui, &mut project.offset_y, -20., 20., 0.5, |v| mm(v as f32)))
                    .on_hover_text("Moves the print down on this label; negative moves it up. Drag the value for fine steps.");
                theme::checkbox(ui, &mut project.print_flip, "Print upside down").on_hover_text("Turn this label 180° (stock loaded the other way round)");
                ui.label(RichText::new("These belong to this label and are saved with it, so it prints the same on any printer.").color(pal.muted).small());
                if remote.is_none() {
                    ui.horizontal_wrapped(|ui| {
                        if ui.add_enabled(!self.busy() && self.has_printer(), egui::Button::new("Print alignment sheet")).on_hover_text("Print a numbered mm ruler to check position and width").clicked() {
                            self.start(project.clone(), vec![0], 1, font.clone(), true);
                        }
                        if ui.add_enabled(self.has_printer(), egui::Button::new("Check paper size")).on_hover_text("Asks the Windows driver whether it accepts this label size").clicked() {
                            self.look_again();
                            self.paper_check = Some(match print::gdi::inspect(&self.printer, project.width, project.height) {
                                Ok(d) => format!("Driver accepts {:.1} × {:.1} mm at {} dpi", d.width_mm, d.height_mm, d.dpi_x),
                                Err(e) => e,
                            });
                        }
                    });
                    if let Some(check) = &self.paper_check {
                        ui.small(check);
                    }
                }
            });

            // ---------------- printer setup ----------------
            if remote.is_none() && self.has_printer() {
                let dpi = if profile.dpi == 0 { "driver dpi".to_string() } else { format!("{} dpi", profile.dpi) };
                fold(ui, "print-setup", "sliders", "Printer setup", &format!("{} · {dpi}", profile.language.label()), |ui| {
                    row(ui, "Language", |ui| {
                        egui::ComboBox::from_id_salt("lang").selected_text(profile.language.label()).width(ui.available_width()).show_ui(ui, |ui| {
                            for l in Language::ALL {
                                ui.selectable_value(&mut profile.language, *l, l.label());
                            }
                        });
                    });
                    row(ui, "Resolution", |ui| {
                        let text = if profile.dpi == 0 { "Ask driver".into() } else { format!("{} dpi", profile.dpi) };
                        egui::ComboBox::from_id_salt("dpi").selected_text(text).width(ui.available_width()).show_ui(ui, |ui| {
                            ui.selectable_value(&mut profile.dpi, 0, "Ask driver");
                            for d in [203u32, 300, 600] {
                                ui.selectable_value(&mut profile.dpi, d, format!("{d} dpi"));
                            }
                        });
                    });
                    ui.add_space(4.);
                    ui.label(RichText::new("Printer correction").strong()).on_hover_text("For this printer only, on every label: when it always prints a little off, or a little wide");
                    row(ui, "Nudge right", |ui| stepper(ui, &mut profile.calibration.x, -5., 5., 0.1, |v| mm(v as f32)))
                        .on_hover_text("Added to every label's own position on this printer");
                    row(ui, "Nudge down", |ui| stepper(ui, &mut profile.calibration.y, -5., 5., 0.1, |v| mm(v as f32)))
                        .on_hover_text("Added to every label's own position on this printer");
                    row(ui, "Width", |ui| stepper(ui, &mut profile.calibration.scale, 90., 110., 0.5, |v| format!("{v:.1} %")))
                        .on_hover_text("Stretches the print to match the real label width on this printer");
                    theme::checkbox(ui, &mut profile.flip, "This printer feeds labels upside down").on_hover_text("Turns every label 180° on this printer; a label set to upside down then prints the right way");
                    // Cutter, peeler and label sensing: printer languages only (a driver has its own).
                    if matches!(profile.language, Language::Auto | Language::Tspl | Language::Zpl | Language::EscPos) {
                        ui.add_space(4.);
                        ui.label(RichText::new("Paper and finishing").strong()).on_hover_text("What this printer has: a cutter or peeler, and how it finds the end of a label");
                        let o = &mut profile.output;
                        if matches!(profile.language, Language::Zpl | Language::Auto) {
                            theme::checkbox(ui, &mut o.plain, "Plain picture data (Zebra)").on_hover_text("Only if labels come out as rubbish: sends pictures the long way, which is slower");
                        }
                        row(ui, "After printing", |ui| {
                            egui::ComboBox::from_id_salt("finish").selected_text(o.finish.label()).width(ui.available_width()).show_ui(ui, |ui| {
                                for f in print::Finish::ALL {
                                    ui.selectable_value(&mut o.finish, *f, f.label());
                                }
                            });
                        });
                        if o.finish == print::Finish::Cut {
                            row(ui, "Cut every", |ui| {
                                let unit = if o.cut_every == 1 { " label" } else { " labels" };
                                ui.add(egui::DragValue::new(&mut o.cut_every).range(1..=999).suffix(unit));
                            });
                        }
                        row(ui, "Label sensing", |ui| {
                            egui::ComboBox::from_id_salt("sensing").selected_text(o.sensing.label()).width(ui.available_width()).show_ui(ui, |ui| {
                                for v in print::Sensing::ALL {
                                    ui.selectable_value(&mut o.sensing, *v, v.label());
                                }
                            })
                            .response
                            .on_hover_text("Gap: die-cut labels. Black mark: a printed mark on the back. Continuous: plain roll, cut or torn at the label length");
                        });
                        if o.sensing == print::Sensing::Mark {
                            row(ui, "Mark height", |ui| stepper(ui, &mut o.mark_mm, 1., 10., 0.5, |v| mm(v as f32)));
                        }
                        if matches!(profile.language, Language::Auto | Language::Zpl) {
                            row(ui, "Media", |ui| {
                                egui::ComboBox::from_id_salt("media-type").selected_text(o.media_type.label()).width(ui.available_width()).show_ui(ui, |ui| {
                                    for v in print::MediaType::ALL {
                                        ui.selectable_value(&mut o.media_type, *v, v.label());
                                    }
                                })
                                .response
                                .on_hover_text("Zebra printers: direct thermal labels or thermal transfer with a ribbon");
                            });
                        }
                    }
                    if let Some(info) = self.info().cloned() {
                        ui.label(RichText::new(format!("Driver: {}  ·  Port: {}", info.driver, info.port)).color(pal.muted).small());
                        if print::direct::is_direct(&info.port)
                            && ui.small_button("Remove this printer").on_hover_text("Remove this direct printer from the list").clicked()
                        {
                            let _ = print::direct::remove(&info.port);
                            self.finding = None;
                            self.printers = print::printers();
                            self.printer = self.printers.first().map(|p| p.name.clone()).unwrap_or_default();
                        }
                    }
                });
            }
            if profile != before && remote.is_none() {
                self.profiles.insert(self.printer.clone(), profile);
            }

            // ---------------- export and history ----------------
            // The same labels the Print button makes: a series exports all its numbers.
            let (export_pages, export_copies) = plan(&subset, pages.clone(), self.copies, self.repeat);
            let ready = missing.is_empty() && !export_pages.is_empty();
            fold(ui, "print-export", "file-down", "Export", "PDF, PNG, JPG or printer file", |ui| {
                if !missing.is_empty() {
                    ui.colored_label(pal.warning, format!("Fill in {} above first", missing.join(", ")));
                }
                ui.add_enabled_ui(ready, |ui| ui.horizontal_wrapped(|ui| {
                    if theme::secondary_button(ui, Some("file-down"), "Save as PDF…").on_hover_text("Save the pages as a PDF instead of printing").clicked() {
                        message = Some(export_pdf(&subset, &export_pages, self.calibration(project), font));
                    }
                    for (label, ext) in [("PNG…", "png"), ("JPG…", "jpg")] {
                        if theme::secondary_button(ui, Some("image"), label).on_hover_text("Save the pages as 300 dpi images, one file per page").clicked() {
                            message = Some(export_images(&subset, &export_pages, self.calibration(project), font, ext));
                        }
                    }
                    if language != Language::Gdi
                        && theme::secondary_button(ui, Some("save"), "Save printer file…").on_hover_text("Writes the exact bytes sent to the printer (.prn)").clicked()
                    {
                        if let Some(info) = self.info().cloned() {
                            message = Some(save_prn(&info, &self.profile(), &subset, &export_pages, export_copies, self.calibration(project), font));
                        }
                    }
                }));
            });
            let n = self.history.len();
            fold(ui, "print-history", "history", "History", &format!("{n} print{}", if n == 1 { "" } else { "s" }), |ui| {
                if self.history.is_empty() {
                    ui.label(RichText::new("Nothing printed yet").color(pal.muted).small());
                }
                for h in self.history.iter().take(50) {
                    ui.small(h);
                }
            });
            ui.add_space(12.);
        });
        // More below: the last lines fade out instead of being cut.
        let hidden = settings.content_size.y - settings.inner_rect.height() - settings.state.offset.y;
        if hidden > 2. {
            let area = settings.inner_rect;
            let fade = egui::Rect::from_min_max(egui::pos2(area.left(), area.bottom() - 22.), area.right_bottom());
            let mut mesh = egui::Mesh::default();
            for (corner, color) in [(fade.left_top(), pal.panel.gamma_multiply(0.)), (fade.right_top(), pal.panel.gamma_multiply(0.)), (fade.right_bottom(), pal.panel), (fade.left_bottom(), pal.panel)] {
                mesh.colored_vertex(corner, color);
            }
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            ui.painter().add(egui::Shape::mesh(mesh));
        }
        });
        message
    }

    /// For screenshots: the other devices' printers, without the network.
    #[cfg(test)]
    pub fn set_remote_devices(&mut self, devices: Vec<crate::sync::relay::RemoteDevice>) {
        self.remotes.set_for_test(devices);
    }

    /// For UI tests: as if the plan's station limit stopped a print.
    #[cfg(test)]
    pub fn set_limit(&mut self, used: u32, limit: u32) {
        self.limit = Some((used, limit));
    }

    /// What the user asked to open about the plan, once.
    pub fn take_plan_request(&mut self) -> Option<PlanRequest> {
        self.plan_request.take()
    }

    /// True once after a one-by-one print succeeds, so the editor moves to the next record.
    pub fn take_advance(&mut self) -> bool {
        std::mem::take(&mut self.advance_ready)
    }
}

/// A rounded group of settings.
fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let pal = theme::palette(ui.ctx());
    let r = egui::Frame::new()
        .fill(pal.raised)
        .stroke(egui::Stroke::new(1.0_f32, pal.border))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.;
            add(ui)
        })
        .inner;
    ui.add_space(8.);
    r
}

fn card_title(ui: &mut egui::Ui, icon: &str, title: &str) {
    let pal = theme::palette(ui.ctx());
    ui.horizontal(|ui| {
        ui.add(theme::icon_image(ui, icon, 15., pal.accent));
        ui.label(RichText::new(title).strong().size(13.5).color(pal.text));
    });
}

/// A card that folds away; folded, it shows a one-line summary of its settings.
fn fold(
    ui: &mut egui::Ui,
    id: &str,
    icon: &str,
    title: &str,
    summary: &str,
    add: impl FnOnce(&mut egui::Ui),
) {
    let pal = theme::palette(ui.ctx());
    let id = egui::Id::new(id);
    let mut open = ui.data_mut(|d| *d.get_persisted_mut_or(id, false));
    card(ui, |ui| {
        let header = ui.horizontal(|ui| {
            ui.add(theme::icon_image(ui, icon, 15., pal.accent));
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.;
                ui.add(
                    egui::Label::new(RichText::new(title).strong().size(13.5).color(pal.text))
                        .selectable(false),
                );
                if !open {
                    ui.add(
                        egui::Label::new(RichText::new(summary).color(pal.muted).small())
                            .selectable(false)
                            .truncate(),
                    );
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add(theme::icon_image(
                    ui,
                    if open {
                        "chevron-down"
                    } else {
                        "chevron-right"
                    },
                    14.,
                    pal.muted,
                ));
            });
        });
        let click = ui.interact(
            header.response.rect,
            id.with("header"),
            egui::Sense::click(),
        );
        if click.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if click
            .on_hover_text(if open {
                "Fold away"
            } else {
                "Show these settings"
            })
            .clicked()
        {
            open = !open;
            ui.data_mut(|d| d.insert_persisted(id, open));
        }
        if open {
            ui.add_space(2.);
            add(ui);
        }
    });
}

/// One choice of a segmented control.
fn segment(
    ui: &mut egui::Ui,
    value: &mut Range,
    this: Range,
    text: &str,
    enabled: bool,
    tip: &str,
) {
    let pal = theme::palette(ui.ctx());
    let on = *value == this;
    let button =
        egui::Button::new(RichText::new(text).color(if on { pal.on_accent } else { pal.text }))
            .fill(if on { pal.accent_fill } else { pal.panel })
            .stroke(egui::Stroke::new(
                1.0_f32,
                if on { pal.accent_fill } else { pal.border },
            ))
            .corner_radius(egui::CornerRadius::same(8))
            .min_size(Vec2::new(0., 28.));
    if ui.add_enabled(enabled, button).on_hover_text(tip).clicked() {
        *value = this;
    }
}

/// − value + : the buttons step by `step`; the value can be dragged for finer steps or
/// double-clicked to type an exact one.
fn stepper<T: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    value: &mut T,
    min: T,
    max: T,
    step: f64,
    format: impl Fn(f64) -> String + 'static,
) -> egui::Response {
    let pal = theme::palette(ui.ctx());
    ui.spacing_mut().item_spacing.x = 4.;
    // Small padding so the − and + buttons are exactly their 28 px minimum.
    ui.spacing_mut().button_padding = Vec2::splat(4.);
    let (lo, hi) = (min.to_f64(), max.to_f64());
    let v = value.to_f64();
    // Lengths are typed in the unit they are shown in, or with one of their own.
    let lengths = format(0.).ends_with(crate::units::suffix());
    let side = |ui: &mut egui::Ui, icon: &str, enabled: bool, tip: &str| {
        ui.add_enabled(
            enabled,
            egui::Button::image(theme::icon_image(ui, icon, 14., pal.text))
                .fill(pal.panel)
                .stroke(egui::Stroke::new(1.0_f32, pal.border))
                .corner_radius(egui::CornerRadius::same(8))
                .min_size(Vec2::new(28., 28.)),
        )
        .on_hover_text(tip)
    };
    let minus = side(ui, "minus", v > lo + 1e-6, "Less");
    if minus.clicked() {
        *value = T::from_f64((((v - step) / step).round() * step).clamp(lo, hi));
    }
    let width = (ui.available_width() - 34.).max(60.);
    let drag = ui.add_sized(
        [width, 28.],
        egui::DragValue::new(value)
            .range(min..=max)
            .speed(step * 0.1)
            .custom_formatter(move |v, _| format(v))
            .custom_parser(move |s| {
                let s = s.trim();
                if lengths {
                    return crate::units::parse(s).map(f64::from);
                }
                if s.to_ascii_lowercase().starts_with("auto") {
                    return Some(0.);
                }
                let number: String = s
                    .chars()
                    .take_while(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+'))
                    .collect();
                number.replace(',', ".").parse().ok()
            }),
    );
    let plus = side(ui, "plus", v < hi - 1e-6, "More");
    if plus.clicked() {
        *value = T::from_f64((((v + step) / step).round() * step).clamp(lo, hi));
    }
    minus.union(drag).union(plus)
}

fn darkness_word(v: u8) -> &'static str {
    match v {
        0..=4 => "Light",
        5..=8 => "Normal",
        9..=12 => "Dark",
        _ => "Darkest",
    }
}

use crate::units::length as mm;

fn media(project: &Project, dpi: u32, profile: &Profile) -> MediaSettings {
    MediaSettings {
        width_mm: project.width,
        height_mm: project.height,
        gap_mm: project.gap_mm,
        darkness: project.print_darkness,
        speed: project.print_speed,
        dpi,
        // The printer's setting and the label's: two flips cancel out.
        flip: profile.flip ^ project.print_flip,
        output: profile.output,
        before: 0,
        more: false,
    }
}

/// The lock each printer's runs take turns with.
fn lane(printer: &str) -> std::sync::Arc<std::sync::Mutex<()>> {
    static LANES: std::sync::Mutex<BTreeMap<String, std::sync::Arc<std::sync::Mutex<()>>>> = std::sync::Mutex::new(BTreeMap::new());
    LANES.lock().unwrap_or_else(|e| e.into_inner()).entry(printer.to_string()).or_default().clone()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run_job(
    info: &PrinterInfo,
    profile: &Profile,
    project: &Project,
    pages: &[usize],
    copies: u32,
    font: &LabelFont,
    calibration: Calibration,
    calibration_sheet: bool,
    tx: &mpsc::Sender<Msg>,
    cancel: &AtomicBool,
) -> Result<String, CutShort> {
    let language = print::effective_language(profile, info);
    let dpi = print::render_dpi(profile, info, project.width, project.height, 600.);
    let made;
    let (project, pages) = if calibration_sheet {
        (project, pages)
    } else {
        made = crate::print_plan::expand(project, pages).map_err(|e| format!("{e}. Nothing was sent."))?;
        (&made.0, &made.1[..])
    };
    // One run at a time for each printer: a job from another device never lands in the middle.
    let lane = lane(&info.name);
    let _turn = loop {
        match lane.try_lock() {
            Ok(turn) => break turn,
            Err(std::sync::TryLockError::Poisoned(turn)) => break turn.into_inner(),
            Err(std::sync::TryLockError::WouldBlock) => {
                if cancel.load(Ordering::Relaxed) {
                    return Err("Stopped before printing; nothing was sent".to_string().into());
                }
                let _ = tx.send(Msg::Progress(0, pages.len(), "Waiting for another print"));
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
        }
    };
    // The labels carry the moment their print begins, from the first to the last.
    let _clock = crate::clock::stop_at(crate::clock::now());
    // A long run is drawn and sent in parts, so ten thousand labels need no more memory than
    // a few dozen. Anything that would stop it is found before the first part goes out.
    let megabytes = if language == Language::Gdi { 512 } else { 256 };
    let part = crate::print_plan::part_size(project.width, project.height, dpi, megabytes).min(if language == Language::Gdi { 50 } else { 250 });
    let parts = crate::print_plan::Parts::new(pages, copies, print::repeats(language, &profile.output, copies), part, &profile.output);
    let total = parts.total();
    let _ = tx.send(Msg::Progress(0, total, "Preparing"));
    if parts.count() > 1 && !calibration_sheet {
        render::check_rows(project, calibration, dpi as f32, font, pages).map_err(|e| format!("{e}. Nothing was sent."))?;
    }
    let labels_on = |part: &crate::print_plan::Part| part.copies as usize * if calibration_sheet { part.pages.len() } else { crate::print_plan::totals(project, &part.pages).1 };
    let all = copies as usize * if calibration_sheet { 1 } else { crate::print_plan::totals(project, pages).1 };
    let stopped = |labels: usize| match labels {
        0 => CutShort::from("Stopped before printing; nothing was sent".to_string()),
        _ => CutShort { message: format!("Stopped. {labels} of {all} labels were sent; those still print"), labels },
    };
    // Pages done, for the progress bar, and the labels on them with copies.
    let (mut sent, mut out) = (0, 0);
    for part in parts.iter() {
        if cancel.load(Ordering::Relaxed) {
            return Err(stopped(out));
        }
        let progress = |n: usize| {
            let _ = tx.send(Msg::Progress(sent + n, total, "Preparing"));
        };
        let failed = |e: String| match out {
            0 => CutShort::from(format!("{e}. Nothing was sent.")),
            _ => CutShort { message: format!("{e}. {out} of {all} labels were sent; those still print"), labels: out },
        };
        let rendered = render::render_pages(project, calibration, dpi as f32, font, calibration_sheet, &part.pages, &progress).map_err(failed)?;
        if cancel.load(Ordering::Relaxed) {
            return Err(stopped(out));
        }
        let _ = tx.send(Msg::Progress(sent, total, "Sending"));
        let mut settings = media(project, dpi, profile);
        (settings.before, settings.more) = (part.before, part.more);
        let submitted = print::submit(info, profile, rendered, part.copies, &settings).map_err(|e| {
            // A printer that did not answer, or a queue that took nothing, has printed nothing.
            let nothing = !print::direct::is_direct(&info.port) || e.starts_with("No printer answered");
            if out == 0 && nothing { CutShort::from(e) } else { CutShort::unsure(&e, out, all) }
        })?;
        let _ = tx.send(Msg::Progress(sent, total, "Printing"));
        match print::spool::wait_for_job(&info.name, submitted.job, std::time::Duration::from_secs(30)) {
            JobState::Failed(why) => return Err(CutShort::unsure(&why, out, all)),
            _ => {
                sent += part.pages.len();
                out += labels_on(&part);
            }
        }
    }
    let _ = tx.send(Msg::Progress(total, total, "Done"));
    Ok(format!(
        "Sent {all} label{} to {} ({}, {dpi} dpi)",
        if all == 1 { "" } else { "s" },
        info.name,
        language.short()
    ))
}

fn export_pdf(
    project: &Project,
    pages: &[usize],
    calibration: Calibration,
    font: &LabelFont,
) -> (bool, String) {
    if pages.is_empty() {
        return (true, "Nothing to export".into());
    }
    let (project, pages) = match crate::print_plan::export(project, pages, false) {
        Ok(run) => run,
        Err(e) => return (true, e),
    };
    let Some(path) = rfd::FileDialog::new()
        .add_filter("PDF", &["pdf"])
        .set_file_name(format!("{}.pdf", project.name))
        .save_file()
    else {
        return (false, String::new());
    };
    let contiguous = pages.windows(2).all(|w| w[1] == w[0] + 1);
    if !contiguous || pages.len() > 100 {
        return (
            true,
            "PDF export supports up to 100 consecutive pages".into(),
        );
    }
    match crate::pdf_export::export(
        &path,
        &project,
        calibration,
        font,
        pages[0] + 1,
        pages[pages.len() - 1] + 1,
    ) {
        Ok(()) => (false, format!("Saved {}", path.display())),
        Err(e) => (true, e),
    }
}

/// Saves pages as 300 dpi PNG or JPG files: one file, or name-001, name-002… for several.
fn export_images(
    project: &Project,
    pages: &[usize],
    calibration: Calibration,
    font: &LabelFont,
    ext: &str,
) -> (bool, String) {
    if pages.is_empty() {
        return (true, "Nothing to export".into());
    }
    let (project, pages) = match crate::print_plan::export(project, pages, true) {
        Ok(run) => run,
        Err(e) => return (true, e),
    };
    if pages.len() > 500 {
        return (true, "Image export takes up to 500 pages at a time".into());
    }
    let filter = if ext == "png" { "PNG image" } else { "JPG image" };
    let Some(path): Option<PathBuf> = rfd::FileDialog::new()
        .add_filter(filter, &[ext])
        .set_file_name(format!("{}.{ext}", project.name.replace(['<', '>', ':', '"', '/', '\\', '|', '?', '*'], "_")))
        .save_file()
    else {
        return (false, String::new());
    };
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let dir = path.parent().map(PathBuf::from).unwrap_or_default();
    let part = crate::print_plan::part_size(project.width, project.height, 300, 256);
    // Half a set of pictures is worse than none.
    if pages.len() > part {
        if let Err(e) = render::check_rows(&project, calibration, 300., font, &pages) {
            return (true, e);
        }
    }
    let _clock = crate::clock::stop_at(crate::clock::now());
    let mut done = 0;
    for chunk in pages.chunks(part) {
        let images = match render::render_pages(&project, calibration, 300., font, false, chunk, &|_| {}) {
            Ok(images) => images,
            Err(e) => return (true, e),
        };
        for img in &images {
            done += 1;
            let target = if pages.len() == 1 { path.clone() } else { dir.join(format!("{stem}-{done:03}.{ext}")) };
            if let Err(e) = crate::render::save_picture(img, &target) {
                return (true, e);
            }
        }
    }
    if done == 1 {
        (false, format!("Saved {}", path.display()))
    } else {
        (false, format!("Saved {done} images as {stem}-001.{ext}… in {}", dir.display()))
    }
}

fn save_prn(
    info: &PrinterInfo,
    profile: &Profile,
    project: &Project,
    pages: &[usize],
    copies: u32,
    calibration: Calibration,
    font: &LabelFont,
) -> (bool, String) {
    let Some(path): Option<PathBuf> = rfd::FileDialog::new()
        .add_filter("Printer file", &["prn"])
        .set_file_name(format!("{}.prn", project.name))
        .save_file()
    else {
        return (false, String::new());
    };
    let language = print::effective_language(profile, info);
    let dpi = print::render_dpi(profile, info, project.width, project.height, 600.);
    let (project, pages) = match crate::print_plan::expand(project, pages) {
        Ok(run) => run,
        Err(e) => return (true, e),
    };
    if matches!(language, Language::Gdi | Language::Auto) {
        return (true, "The Windows driver path has no printer file".into());
    }
    if let Err(e) = render::check_rows(&project, calibration, dpi as f32, font, &pages) {
        return (true, e);
    }
    // Written beside it first, under a name nobody has: a file that is there is replaced only
    // by a complete one, and no other file is touched.
    let (beside, file) = match new_beside(&path) {
        Ok(made) => made,
        Err(e) => return (true, format!("Could not write there: {e}")),
    };
    let _clock = crate::clock::stop_at(crate::clock::now());
    let written = (|| -> Result<(), String> {
        use std::io::Write;
        let mut file = std::io::BufWriter::new(file);
        let size = crate::print_plan::part_size(project.width, project.height, dpi, 256);
        for part in crate::print_plan::Parts::new(&pages, copies, print::repeats(language, &profile.output, copies), size, &profile.output).iter() {
            let images = render::render_pages(&project, calibration, dpi as f32, font, false, &part.pages, &|_| {})?;
            let mut settings = media(&project, dpi, profile);
            (settings.before, settings.more) = (part.before, part.more);
            let bytes = print::encode(language, &images, part.copies, &settings).ok_or("This printer has no printer file")?;
            file.write_all(&bytes).map_err(|e| e.to_string())?;
        }
        file.flush().map_err(|e| e.to_string())?;
        drop(file);
        std::fs::rename(&beside, &path).map_err(|e| e.to_string())
    })();
    match written {
        Ok(()) => (false, format!("Saved {} ({} pages, {})", path.display(), pages.len(), language.short())),
        Err(e) => {
            let _ = std::fs::remove_file(&beside);
            (true, e)
        }
    }
}

/// A new, empty file next to `path`.
fn new_beside(path: &std::path::Path) -> std::io::Result<(PathBuf, std::fs::File)> {
    let mut n = 0;
    loop {
        let mut name = path.as_os_str().to_os_string();
        name.push(format!(".{}-{n}.part", std::process::id()));
        let beside = PathBuf::from(name);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&beside) {
            Ok(file) => return Ok((beside, file)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 100 => n += 1,
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Element, Kind};

    /// A printer that takes one part and then breaks the line.
    #[test]
    fn a_print_that_breaks_off_says_what_is_out() {
        use std::io::Read;
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let (mut first, _) = server.accept().unwrap();
            let _ = first.read_to_end(&mut Vec::new());
            let (mut second, _) = server.accept().unwrap();
            let _ = second.read(&mut [0; 1000]);
            // Closed with data unread: the sender gets an error.
        });
        let info = PrinterInfo { name: "Broken".into(), port: format!("tcp://127.0.0.1:{port}"), ..Default::default() };
        let profile = Profile { language: Language::Tspl, dpi: 203, ..Default::default() };
        let mut p = Project { width: 100., height: 150., series: 90, ..Default::default() };
        p.elements = vec![Element::new(Kind::Text, "{{count:n,001}}", 5., 5., 60., 20.)];
        let pages: Vec<usize> = (0..90).collect();
        let first = crate::print_plan::part_size(100., 150., 203, 256);
        assert!(first < 90, "the run has more than one part");
        let (tx, _rx) = mpsc::channel();
        let run = |cancel: bool, info: &PrinterInfo| run_job(info, &profile, &p, &pages, 3, &render::load_font().unwrap(), Calibration::default(), false, &tx, &AtomicBool::new(cancel));
        let cut = run(false, &info).unwrap_err();
        assert_eq!(cut.labels, first * 3, "{}", cut.message);
        assert!(cut.message.contains(&format!("At least {} of 270 labels were sent. Check the printer", first * 3)), "{}", cut.message);
        // Stopped before it began, and a printer that is not there: nothing is out.
        assert_eq!(run(true, &info).unwrap_err().labels, 0);
        let nobody = PrinterInfo { port: "tcp://127.0.0.1:1".into(), ..info };
        let cut = run(false, &nobody).unwrap_err();
        assert!(cut.labels == 0 && !cut.message.contains("Check"), "{}", cut.message);
    }

    #[test]
    fn a_file_in_the_making_never_takes_the_place_of_another() {
        let dir = std::env::temp_dir().join(format!("ll-beside-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("order.prn");
        let (first, _a) = new_beside(&path).unwrap();
        let (second, _b) = new_beside(&path).unwrap();
        assert!(first != second && first != path && !path.exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Counters made on the phone ({{count:…}}) print 001, 002, 003 from the PC too,
    /// not one label repeated.
    #[test]
    fn every_counter_syntax_prints_a_series() {
        for content in ["{{#}}", "SN {{serial:0001}}", "{{count:n,001}}"] {
            let mut p = Project::default();
            p.elements = vec![Element::new(Kind::Text, content, 1., 1., 20., 5.)];
            assert_eq!(plan(&p, vec![0], 2, 3), (vec![0, 1, 2], 2), "{content}");
        }
        // Three labels from the phone, two side by side: two rows, the last place empty.
        let mut p = Project { series: 3, width: 60., ..Default::default() };
        p.grid.columns = 2;
        assert_eq!((run_series(&p, 2), run_series(&p, 3), run_series(&p, 1)), (3, 0, 0));
        p.elements = vec![Element::new(Kind::Text, "Tea", 1., 1., 20., 5.), Element::new(Kind::Text, "Tea", 32., 1., 20., 5.)];
        let shown = |page: usize| p.elements.iter().filter(|e| render::resolved_content(&p, e, page).unwrap().is_some()).count();
        assert_eq!((shown(0), shown(1)), (2, 1));
        assert_eq!(crate::print_plan::totals(&p, &[0, 1]), (2, 3));
        // One numbered label on such a roll is one label, not a row of them.
        p.series = 1;
        for e in &mut p.elements {
            e.content = "{{count:n,001}}".into();
        }
        assert_eq!((run_series(&p, 1), crate::print_plan::totals(&p, &[0])), (1, (1, 1)));
        let shown = p.elements.iter().filter(|e| render::resolved_content(&p, e, 0).unwrap().is_some()).count();
        assert_eq!(shown, 1);
        let mut plain = Project::default();
        plain.elements = vec![Element::new(Kind::Text, "Same", 1., 1., 20., 5.)];
        assert_eq!(plan(&plain, vec![0], 2, 3), (vec![0], 6));
    }
}
