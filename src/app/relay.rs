//! Printing through the account's other devices, on the PC.
//!
//! * As a host: while the app is open, the printers of this PC are offered to the
//!   account's phones and other PCs, and jobs they send are printed here with this PC's
//!   printer settings ([`start_host`]).
//! * As a sender: the print panel lists the other devices' printers ([`RemoteList`]) and
//!   sends the label to one of them ([`send`]).
use crate::{
    model::Project,
    print::{self, PrinterInfo, Profile},
    sync::{
        desktop_folder,
        relay::{self, RemoteDevice, Shared},
        Cloud, UreqHttp,
    },
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    time::{Duration, Instant},
};

/// A print another device sent here, once it is done.
pub struct Printed {
    pub name: String,
    pub from: String,
    pub printer: String,
    pub ok: bool,
    pub message: String,
    /// The labels that went out, also when the rest did not.
    pub labels: usize,
}

/// Printers that are not real label printers are not offered to other devices.
fn worth_sharing(p: &PrinterInfo) -> bool {
    let n = format!("{} {}", p.name, p.driver).to_lowercase();
    !["pdf", "xps", "onenote", "fax", "send to"]
        .iter()
        .any(|w| n.contains(w))
}

pub(super) fn kind_of(p: &PrinterInfo) -> &'static str {
    let port = p.port.to_lowercase();
    match () {
        _ if port.starts_with("ble://") => "bluetooth",
        _ if port.starts_with("tcp://") || port.starts_with("ipp") || port.starts_with("http") => {
            "network"
        }
        _ if port.starts_with("com://") => "serial",
        _ if port.starts_with("usb") => "usb",
        _ => "windows",
    }
}

/// The printers this PC offers.
fn offered(printers: &[PrinterInfo], profiles: &BTreeMap<String, Profile>) -> Vec<Shared> {
    printers
        .iter()
        .filter(|p| worth_sharing(p))
        .map(|p| Shared {
            id: p.name.clone(),
            name: p.name.clone(),
            kind: kind_of(p).into(),
            dpi: profiles
                .get(&p.name)
                .map(|f| f.dpi)
                .filter(|d| *d > 0)
                .unwrap_or(203),
        })
        .collect()
}

/// Starts checking in as a host. `profiles` follows the print panel's printer settings;
/// `share` turns offering on and off. Finished prints go to `tx`.
pub fn start_host(
    profiles: Arc<Mutex<BTreeMap<String, Profile>>>,
    share: Arc<AtomicBool>,
    font: crate::fonts::LabelFont,
    tx: mpsc::Sender<Printed>,
) {
    std::thread::spawn(move || {
        let mut printers: Vec<PrinterInfo> = Vec::new();
        let mut listed = Instant::now() - Duration::from_secs(3600);
        let mut was_sharing = false;
        // Straight from the account's devices on this network (no internet trip).
        let mut lan: Option<(crate::sync::lan::LanHost, String)> = None;
        crate::sync::lan::watch();
        loop {
            let cloud = Cloud::open(desktop_folder());
            if !cloud.signed_in() {
                lan = None;
                std::thread::sleep(Duration::from_secs(10));
                continue;
            }
            // Only plans with printing through other devices offer printers (no idle
            // check-ins on Free and Solo).
            let sharing = share.load(Ordering::Relaxed) && cloud.plan().remote_printing;
            match (sharing, cloud.lan_identity()) {
                (true, Some((device, key))) => {
                    if lan.as_ref().map(|(_, k)| k) != Some(&key) {
                        lan = start_lan(&device, &key, profiles.clone(), font.clone(), tx.clone())
                            .map(|h| (h, key));
                    }
                }
                _ => lan = None,
            }
            if !sharing {
                if was_sharing {
                    let _ = cloud.relay_publish(&UreqHttp, "windows", &[]);
                    was_sharing = false;
                }
                std::thread::sleep(Duration::from_secs(5));
                continue;
            }
            // Windows printers change rarely; asking every check-in would be wasteful.
            if listed.elapsed() > Duration::from_secs(30) {
                printers = print::printers();
                listed = Instant::now();
            }
            let snapshot = profiles.lock().map(|p| p.clone()).unwrap_or_default();
            let list = offered(&printers, &snapshot);
            let (jobs, busy) = match cloud.relay_publish(&UreqHttp, "windows", &list) {
                Ok(v) => v,
                Err(_) => {
                    std::thread::sleep(Duration::from_secs(20));
                    continue;
                }
            };
            was_sharing = !list.is_empty();
            for job in jobs {
                let Ok(Some(claimed)) = cloud.relay_claim(&UreqHttp, &job.id) else {
                    continue;
                };
                let result = print_claimed(&claimed, &printers, &snapshot, &font);
                let (ok, message, labels) = match &result {
                    Ok(m) => (true, m.clone(), job.labels as usize),
                    Err(cut) => (false, cut.message.clone(), cut.labels),
                };
                let _ = cloud.relay_finish(&UreqHttp, &job.id, ok, &message);
                let _ = tx.send(Printed {
                    name: claimed.name.clone(),
                    from: claimed.from.clone(),
                    printer: claimed.printer.clone(),
                    ok,
                    message,
                    labels,
                });
            }
            std::thread::sleep(relay::check_in_every(busy));
        }
    });
}

/// Listens for the account's devices on this network; each job is printed as one sent
/// through the cloud would be (same printer settings, plan check and print log).
fn start_lan(
    device: &str,
    key: &str,
    profiles: Arc<Mutex<BTreeMap<String, Profile>>>,
    font: crate::fonts::LabelFont,
    tx: mpsc::Sender<Printed>,
) -> Option<crate::sync::lan::LanHost> {
    let (host, jobs) = crate::sync::lan::host(device, key).ok()?;
    std::thread::spawn(move || {
        for job in jobs {
            let printers = print::printers();
            let snapshot = profiles.lock().map(|p| p.clone()).unwrap_or_default();
            let result = print_claimed(&job.job, &printers, &snapshot, &font);
            let (ok, message, labels) = match &result {
                Ok(m) => (true, m.clone(), job.labels as usize),
                Err(cut) => (false, cut.message.clone(), cut.labels),
            };
            let printed = Printed {
                name: job.job.name.clone(),
                from: job.job.from.clone(),
                printer: job.job.printer.clone(),
                ok,
                message: message.clone(),
                labels,
            };
            job.finish(ok, &message);
            let _ = tx.send(printed);
        }
    });
    Some(host)
}

/// Prints a job another device sent, as the print panel would.
fn print_claimed(
    job: &relay::Claimed,
    printers: &[PrinterInfo],
    profiles: &BTreeMap<String, Profile>,
    font: &crate::fonts::LabelFont,
) -> Result<String, super::print_dialog::CutShort> {
    let mut project: Project = serde_json::from_slice(&job.project)
        .map_err(|e| format!("The label could not be read here: {e}"))?;
    project.normalize();
    project.validate()?;
    let selected = relay::selection(&job.options)?;
    selected.check_bounds(&project)?;
    print_here(&project, selected, &job.printer, &job.from, printers, profiles, font)
}

/// Prints on one of this PC's own printers with its settings. `from` is who sent it.
fn print_here(
    project: &Project,
    relay::Selection { pages, copies, alignment }: relay::Selection,
    printer: &str,
    from: &str,
    printers: &[PrinterInfo],
    profiles: &BTreeMap<String, Profile>,
    font: &crate::fonts::LabelFont,
) -> Result<String, super::print_dialog::CutShort> {
    let info = printers
        .iter()
        .find(|p| p.name == printer)
        .ok_or_else(|| format!("{printer} is not set up on this PC any more"))?;
    let profile = profiles.get(&info.name).cloned().unwrap_or_default();
    let mut calibration = profile.calibration;
    calibration.x += project.offset_x;
    calibration.y += project.offset_y;
    // This PC counts as a print station of this account's plan, and the print goes into its log.
    let labels = if alignment { 1 } else { crate::print_plan::totals(project, &pages).1 };
    if let Err((used, limit)) =
        super::print_dialog::plan_allows(info, &project.name, labels, copies, Some(from))
    {
        if limit == 0 {
            return Err("The PC with this printer was removed from the plan in the last 30 days, so it cannot print on it yet.".to_string().into());
        }
        return Err(format!("{} ({used} printed in the last 30 days.) The plan's owner can add a print station in LL Studio > Your plan.", super::print_dialog::stations_taken(limit)).into());
    }
    let (tx, _rx) = mpsc::channel();
    super::print_dialog::run_job(
        info,
        &profile,
        project,
        &pages,
        copies,
        font,
        calibration,
        alignment,
        &tx,
        &AtomicBool::new(false),
    )
}

/// Printing on this PC's printers without the print panel, for an edition's own features
/// ([`super::ext::Extension::start`]). It works on any thread, with the printer settings,
/// plan check and print log of every other print.
#[derive(Clone)]
pub struct LocalPrint {
    pub(super) profiles: Arc<Mutex<BTreeMap<String, Profile>>>,
    pub(super) font: crate::fonts::LabelFont,
    pub(super) done: mpsc::Sender<Printed>,
    pub(super) ctx: eframe::egui::Context,
}

impl LocalPrint {
    /// The printers this PC reaches itself. Windows can take seconds to answer.
    pub fn printers() -> Vec<String> {
        print::printers().into_iter().map(|p| p.name).collect()
    }

    /// Draws the window again: something it shows has changed.
    pub fn repaint(&self) {
        self.ctx.request_repaint();
    }

    /// Prints every record of the label. `from` names what sent it, for the log and the
    /// status line. An error says how much went out, when anything did.
    pub fn print(&self, project: &Project, copies: u32, printer: &str, from: &str) -> Result<String, String> {
        let result = self.run(project, copies, printer, from, &print::printers());
        let (ok, message, labels) = match &result {
            Ok(m) => (true, m.clone(), crate::print_plan::totals(project, &every_page(project)).1 * copies as usize),
            Err(cut) => (false, cut.message.clone(), cut.labels),
        };
        let _ = self.done.send(Printed { name: project.name.clone(), from: from.into(), printer: printer.into(), ok, message, labels });
        self.repaint();
        result.map_err(|cut| cut.message)
    }

    fn run(&self, project: &Project, copies: u32, printer: &str, from: &str, printers: &[PrinterInfo]) -> Result<String, super::print_dialog::CutShort> {
        let mut project = project.clone();
        project.normalize();
        project.validate()?;
        let selected = relay::Selection { pages: every_page(&project), copies, alignment: false };
        selected.check_bounds(&project)?;
        if let Some(problem) = crate::print_plan::problem(&project, &selected.pages) {
            return Err(problem.into());
        }
        let profiles = self.profiles.lock().map(|p| p.clone()).unwrap_or_default();
        print_here(&project, selected, printer, from, printers, &profiles, &self.font)
    }
}

fn every_page(project: &Project) -> Vec<usize> {
    (0..project.records().div_ceil(project.grid.count().max(1)).max(1)).collect()
}

/// The account's other devices and their printers, refreshed in the background while
/// the print panel is open.
#[derive(Default)]
pub struct RemoteList {
    devices: Arc<Mutex<Vec<RemoteDevice>>>,
    fetching: Arc<AtomicBool>,
    fetched: Option<Instant>,
}

impl RemoteList {
    /// For screenshots and UI tests: these devices, without the network.
    #[cfg(test)]
    pub fn set_for_test(&mut self, devices: Vec<RemoteDevice>) {
        *self.devices.lock().unwrap() = devices;
        self.fetched = Some(Instant::now() + Duration::from_secs(3600));
    }

    /// Whether a device was online when last asked; None when it is not in the list.
    pub fn known(&self, host: &str) -> Option<bool> {
        self.devices.lock().ok()?.iter().find(|d| d.host == host).map(|d| d.online)
    }

    /// The devices last fetched; fetches again every few seconds when asked for.
    pub fn devices(&mut self, ctx: &eframe::egui::Context) -> Vec<RemoteDevice> {
        let due = self
            .fetched
            .is_none_or(|t| t.elapsed() > Duration::from_secs(8));
        if due && !self.fetching.swap(true, Ordering::Relaxed) {
            self.fetched = Some(Instant::now());
            let (devices, fetching, ctx) =
                (self.devices.clone(), self.fetching.clone(), ctx.clone());
            std::thread::spawn(move || {
                let cloud = Cloud::open(desktop_folder());
                if cloud.signed_in() {
                    if let Ok(list) = cloud.relay_printers(&UreqHttp) {
                        if let Ok(mut d) = devices.lock() {
                            *d = list;
                        }
                        ctx.request_repaint();
                    }
                }
                fetching.store(false, Ordering::Relaxed);
            });
        }
        self.devices.lock().map(|d| d.clone()).unwrap_or_default()
    }
}

/// A printer on another device, as chosen in the print panel.
#[derive(Clone, Debug, PartialEq)]
pub struct RemoteChoice {
    pub host: String,
    pub device: String,
    pub printer: String,
    pub name: String,
    pub dpi: u32,
}

/// Progress of a print sent to another device.
pub enum Step {
    Sending,
    Waiting { online: bool },
    Printing,
    /// No connection to the service; still trying.
    Lost,
}

/// Sends `project` to another device's printer and follows it to the end.
#[allow(clippy::too_many_arguments)]
pub fn send(
    choice: &RemoteChoice,
    project: &Project,
    pages: &[usize],
    copies: u32,
    alignment: bool,
    cancel: &AtomicBool,
    step: &dyn Fn(Step),
) -> Result<String, String> {
    let cloud = Cloud::open(desktop_folder());
    let body = serde_json::to_vec(project).map_err(|e| e.to_string())?;
    let labels = if alignment {
        1
    } else {
        crate::print_plan::totals(project, pages).1 * copies as usize
    };
    let options: Value = json!({ "pages": pages, "copies": copies, "alignment": alignment });
    relay::selection(&options)?.check_bounds(project)?;
    step(Step::Sending);
    // On the same network: straight there, sealed with the account's key.
    if let Some((_, key)) = cloud.lan_identity() {
        let from = std::env::var("COMPUTERNAME")
            .map(|n| format!("PC {n}"))
            .unwrap_or_else(|_| "Windows PC".into());
        match crate::sync::lan::send(
            &choice.host,
            &key,
            &from,
            &choice.printer,
            &project.name,
            labels as u32,
            &options,
            &body,
        ) {
            crate::sync::lan::Sent::Done(Ok(m)) => {
                return Ok(format!(
                    "{m} (on {}, over the local network)",
                    choice.device
                ))
            }
            crate::sync::lan::Sent::Done(Err(e)) => return Err(format!("{}: {e}", choice.device)),
            crate::sync::lan::Sent::NotHere => {}
        }
    }
    let (id, online) = cloud.relay_send(
        &UreqHttp,
        &choice.host,
        &choice.printer,
        &body,
        &project.name,
        labels as u32,
        &options,
    )?;
    step(Step::Waiting { online });
    let unsure = || format!("Stopped waiting. {} did not confirm, so check it before printing again", choice.device);
    // Short requests here, so Stop answers soon even when the network is gone.
    let http = &QuickHttp;
    let started = Instant::now();
    let mut heard = Instant::now();
    let mut told: Option<Instant> = None;
    loop {
        for _ in 0..15 {
            std::thread::sleep(Duration::from_millis(100));
            if cancel.load(Ordering::Relaxed) && told.is_none() {
                break;
            }
        }
        if started.elapsed() > Duration::from_secs(30 * 60) {
            let _ = cloud.relay_cancel(http, &id);
            return Err(format!("{} did not print it in 30 minutes", choice.device));
        }
        if told.is_some_and(|at| at.elapsed() > STOP_WAIT) {
            return Err(unsure());
        }
        if cancel.load(Ordering::Relaxed) && told.is_none() {
            told = Some(Instant::now());
            // The answer below says whether it was in time. Without one, stop waiting anyway.
            if cloud.relay_cancel(http, &id).is_err() {
                return Err(unsure());
            }
        }
        let status = match cloud.relay_status(http, &id) {
            Ok(Some(status)) => status,
            Ok(None) => return Err(format!("{} no longer has this print. Check it before printing again", choice.device)),
            Err(_) => {
                // Asked to stop and then the connection went: nobody will answer.
                if told.is_some() {
                    return Err(unsure());
                }
                if heard.elapsed() > Duration::from_secs(8) {
                    step(Step::Lost);
                }
                continue;
            }
        };
        heard = Instant::now();
        match status.state.as_str() {
            "queued" => step(Step::Waiting {
                online: status.online,
            }),
            "printing" => step(Step::Printing),
            "done" => {
                return Ok(format!(
                    "{} (on {})",
                    status.message.unwrap_or_else(|| "Printed".into()),
                    choice.device
                ))
            }
            "cancelled" => return Err("Cancelled; nothing was printed".into()),
            _ => {
                return Err(format!(
                    "{}: {}",
                    choice.device,
                    status.message.unwrap_or_else(|| "printing failed".into())
                ))
            }
        }
    }
}

/// How long a stopped print waits for the other device to say what happened.
const STOP_WAIT: Duration = Duration::from_secs(20);

/// The service with a short wait, for questions asked again and again.
struct QuickHttp;

impl crate::sync::Http for QuickHttp {
    fn post(&self, url: &str, content_type: &str, body: &[u8]) -> Result<Vec<u8>, String> {
        let mut reply = UreqHttp::agent(8).post(url).header("Content-Type", content_type).send(body).map_err(|e| e.to_string())?;
        reply.body_mut().read_to_vec().map_err(|e| e.to_string())
    }
    fn get(&self, url: &str) -> Result<Vec<u8>, String> {
        UreqHttp.get(url)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn printer(name: &str, driver: &str, port: &str) -> PrinterInfo {
        PrinterInfo {
            name: name.into(),
            driver: driver.into(),
            port: port.into(),
            status: 0,
            jobs: 0,
            is_default: false,
        }
    }

    /// Every row of a table reaches the printer with that printer's settings, and what cannot
    /// print says so before anything is sent.
    #[test]
    fn an_edition_prints_a_table_without_the_print_panel() {
        use crate::model::{Element, Kind};
        use std::io::Read;
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let got = std::thread::spawn(move || {
            let mut bytes = Vec::new();
            server.accept().unwrap().0.read_to_end(&mut bytes).unwrap();
            String::from_utf8_lossy(&bytes).into_owned()
        });
        let profile = Profile { language: print::Language::Tspl, dpi: 203, ..Default::default() };
        let (done, _rx) = mpsc::channel();
        let printing = LocalPrint {
            profiles: Arc::new(Mutex::new([("Shelf".to_string(), profile)].into())),
            font: crate::render::load_font().unwrap(),
            done,
            ctx: Default::default(),
        };
        let printers = [printer("Shelf", "Direct", &format!("tcp://127.0.0.1:{port}"))];
        let mut p = Project { width: 40., height: 20., copies_column: Some("Qty".into()), ..Default::default() };
        p.elements = vec![Element::new(Kind::Text, "{{Name}}", 2., 2., 30., 8.)];
        let mut rows = |csv: &str| p.data = Some(Arc::new(crate::data::parse_csv_bytes("o.csv".into(), csv.as_bytes()).unwrap()));
        rows("Name,Qty\nTea,2\nSalt,0\nRice,1\n");
        let table = p.clone();
        let sent = printing.run(&table, 1, "Shelf", "a dropped file", &printers).unwrap();
        assert!(sent.starts_with("Sent 3 labels to Shelf"), "{sent}");
        assert_eq!(got.join().unwrap().matches("\nPRINT ").count(), 3, "two of the first row, one of the last");
        let mut p = table;
        for (csv, printer, why) in [("Name,Qty\nTea,some\n", "Shelf", "“some”"), ("Title\nTea\n", "Shelf", "Name"), ("Name\nTea\n", "Gone", "Gone is not set up")] {
            p.data = Some(Arc::new(crate::data::parse_csv_bytes("o.csv".into(), csv.as_bytes()).unwrap()));
            let cut = printing.run(&p, 1, printer, "a dropped file", &printers).unwrap_err();
            assert!(cut.labels == 0 && cut.message.contains(why), "{}", cut.message);
        }
    }

    #[test]
    fn real_printers_are_offered_with_how_they_connect() {
        let list = [
            printer(
                "Microsoft Print to PDF",
                "Microsoft Print To PDF",
                "PORTPROMPT:",
            ),
            printer(
                "OneNote (Desktop)",
                "Send to Microsoft OneNote 16 Driver",
                "nul:",
            ),
            printer(
                "\\\\LAPTOP\\4BARCODE 4B-2054N",
                "4BARCODE 4B-2054N",
                "\\\\LAPTOP\\4BARCODE",
            ),
            printer("Shop TSPL", "LL Studio direct", "tcp://192.168.1.50:9100"),
            printer("LD0801", "LL Studio direct", "ble://AA:BB"),
        ];
        let mut profiles = BTreeMap::new();
        profiles.insert(
            "Shop TSPL".to_string(),
            Profile {
                dpi: 300,
                ..Default::default()
            },
        );
        let shared = offered(&list, &profiles);
        let got: Vec<(&str, &str, u32)> = shared
            .iter()
            .map(|s| (s.name.as_str(), s.kind.as_str(), s.dpi))
            .collect();
        assert_eq!(
            got,
            vec![
                ("\\\\LAPTOP\\4BARCODE 4B-2054N", "windows", 203),
                ("Shop TSPL", "network", 300),
                ("LD0801", "bluetooth", 203)
            ]
        );
    }
}
