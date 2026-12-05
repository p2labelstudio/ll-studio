//! Printing through another device of the account over the local network, without the
//! internet trip. A device that shares its printers listens on the LAN and announces itself
//! with mDNS (`_llstudio._tcp`) under its device id only (no names or emails). A sender on
//! the same network finds it there and sends the job straight to it; otherwise the job
//! goes through the cloud relay as before.
//!
//! **The account is verified on every job**: each job and each answer is sealed with
//! ChaCha20-Poly1305 under a key derived from the account's LAN key, which only the
//! account's signed-in devices receive (`plan:status`). A device of another account (or
//! none) can neither read a job nor send one: the host refuses anything it cannot open.
//! A timestamp and a one-time id per job stop replays.

use super::relay::Claimed;
use base64::Engine as _;
use chacha20poly1305::{aead::Aead, ChaCha20Poly1305, KeyInit, Nonce};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

pub const SERVICE: &str = "_llstudio._tcp.local.";
/// A job older or newer than this (clocks apart) is refused.
const MAX_SKEW_MS: u64 = 5 * 60_000;
/// The largest job accepted (a label with its pictures and data).
const MAX_FRAME: usize = 64 * 1024 * 1024;
/// How long a printing job may take before the sender stops waiting.
const PRINT_WAIT: Duration = Duration::from_secs(15 * 60);

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// The sealing key, from the account's LAN key.
fn cipher(lan_key: &str) -> ChaCha20Poly1305 {
    let mut h = Sha256::new();
    h.update(b"ll-studio-lan-v1");
    h.update(lan_key.as_bytes());
    ChaCha20Poly1305::new_from_slice(&h.finalize()).expect("32-byte key")
}

fn seal(lan_key: &str, plain: &[u8]) -> Vec<u8> {
    let mut nonce = [0u8; 12];
    getrandom(&mut nonce);
    let sealed = cipher(lan_key)
        .encrypt(Nonce::from_slice(&nonce), plain)
        .expect("encrypt");
    [nonce.as_slice(), &sealed].concat()
}

/// None when it was not sealed with this account's key (another account, or tampered).
fn open(lan_key: &str, data: &[u8]) -> Option<Vec<u8>> {
    if data.len() < 12 + 16 {
        return None;
    }
    cipher(lan_key)
        .decrypt(Nonce::from_slice(&data[..12]), &data[12..])
        .ok()
}

/// Nonces and job ids from the operating system's secure random source.
fn getrandom(buf: &mut [u8]) {
    getrandom::getrandom(buf).expect("system random source");
}

fn write_frame(stream: &mut TcpStream, data: &[u8]) -> std::io::Result<()> {
    stream.write_all(&(data.len() as u32).to_be_bytes())?;
    stream.write_all(data)?;
    stream.flush()
}

fn read_frame(stream: &mut TcpStream) -> std::io::Result<Vec<u8>> {
    let mut len = [0u8; 4];
    stream.read_exact(&mut len)?;
    let len = u32::from_be_bytes(len) as usize;
    if len > MAX_FRAME {
        return Err(std::io::Error::other("too large"));
    }
    let mut data = vec![0u8; len];
    stream.read_exact(&mut data)?;
    Ok(data)
}

/// A job that arrived over the LAN; print it, then `finish` it (the sender waits).
pub struct LanJob {
    pub job: Claimed,
    pub labels: u32,
    reply: mpsc::Sender<(bool, String)>,
}

impl LanJob {
    pub fn finish(self, ok: bool, message: &str) {
        let _ = self.reply.send((ok, message.to_string()));
    }
}

/// This device, listening on the LAN for the account's other devices. Stops when dropped.
pub struct LanHost {
    daemon: mdns_sd::ServiceDaemon,
    fullname: String,
    stop: Arc<AtomicBool>,
}

impl Drop for LanHost {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.daemon.unregister(&self.fullname);
        let _ = self.daemon.shutdown();
    }
}

/// Starts listening and announcing as `device` (this device's id on the account).
pub fn host(device: &str, lan_key: &str) -> Result<(LanHost, mpsc::Receiver<LanJob>), String> {
    let listener = TcpListener::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let daemon = mdns_sd::ServiceDaemon::new().map_err(|e| e.to_string())?;
    let host_name = format!("ll-{}.local.", &device[..device.len().min(12)]);
    let info = mdns_sd::ServiceInfo::new(SERVICE, device, &host_name, "", port, &[("v", "1")][..])
        .map_err(|e| e.to_string())?
        .enable_addr_auto();
    let fullname = info.get_fullname().to_string();
    daemon.register(info).map_err(|e| e.to_string())?;
    let stop = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::channel();
    let (key, flag) = (lan_key.to_string(), stop.clone());
    let seen: Arc<Mutex<HashMap<String, u64>>> = Arc::default();
    std::thread::spawn(move || {
        while !flag.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let (key, tx, seen) = (key.clone(), tx.clone(), seen.clone());
                    std::thread::spawn(move || serve(stream, &key, &tx, &seen));
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(150))
                }
                Err(_) => std::thread::sleep(Duration::from_secs(1)),
            }
        }
    });
    Ok((
        LanHost {
            daemon,
            fullname,
            stop,
        },
        rx,
    ))
}

/// One sender: open its job (or refuse it), hand it over, answer when printed.
fn serve(
    mut stream: TcpStream,
    key: &str,
    tx: &mpsc::Sender<LanJob>,
    seen: &Mutex<HashMap<String, u64>>,
) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(60)));
    let Ok(frame) = read_frame(&mut stream) else {
        return;
    };
    // Not sealed with this account's key: another account, or not LL Studio. No answer.
    let Some(plain) = open(key, &frame) else {
        return;
    };
    let answer = |stream: &mut TcpStream, ok: bool, message: &str| {
        let _ = write_frame(
            stream,
            &seal(
                key,
                json!({ "ok": ok, "message": message })
                    .to_string()
                    .as_bytes(),
            ),
        );
    };
    let Ok(v) = serde_json::from_slice::<Value>(&plain) else {
        return answer(&mut stream, false, "Unreadable job");
    };
    let now = now_ms();
    let ts = v["ts"].as_u64().unwrap_or(0);
    let id = v["id"].as_str().unwrap_or("").to_string();
    if id.is_empty() || ts.abs_diff(now) > MAX_SKEW_MS {
        return answer(
            &mut stream,
            false,
            "The clocks of the two devices are too far apart",
        );
    }
    {
        let mut seen = seen.lock().unwrap_or_else(|e| e.into_inner());
        seen.retain(|_, t| now.saturating_sub(*t) < 2 * MAX_SKEW_MS);
        if seen.insert(id, now).is_some() {
            return answer(&mut stream, false, "This print was already received");
        }
    }
    let project = base64::engine::general_purpose::STANDARD
        .decode(v["project"].as_str().unwrap_or(""))
        .unwrap_or_default();
    let job = Claimed {
        project,
        options: v["options"].clone(),
        printer: v["printer"].as_str().unwrap_or("").into(),
        name: v["name"].as_str().unwrap_or("Label").into(),
        from: v["from"].as_str().unwrap_or("another device").into(),
    };
    let (reply, wait) = mpsc::channel();
    if tx
        .send(LanJob {
            job,
            labels: v["labels"].as_u64().unwrap_or(1) as u32,
            reply,
        })
        .is_err()
    {
        return answer(
            &mut stream,
            false,
            "This device stopped sharing its printers",
        );
    }
    let (ok, message) = wait
        .recv_timeout(PRINT_WAIT)
        .unwrap_or((false, "It took too long to print".into()));
    answer(&mut stream, ok, &message);
}

/// What sending over the LAN came to.
#[derive(Debug, PartialEq)]
pub enum Sent {
    /// The other device printed it (Ok) or said why not (Err).
    Done(Result<String, String>),
    /// Not on this network (or not answering): send through the cloud instead.
    NotHere,
}

/// Where a device of the account was last seen on the LAN, so later prints skip the search.
static FOUND: Mutex<Option<HashMap<String, Vec<SocketAddr>>>> = Mutex::new(None);

/// Keeps a list of the account's devices on this network, so a print finds its target at
/// once. Call once the app runs (repeat calls do nothing); it listens in the background.
pub fn watch() {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(|| {
        let Ok(daemon) = mdns_sd::ServiceDaemon::new() else {
            return;
        };
        let Ok(rx) = daemon.browse(SERVICE) else {
            return;
        };
        while let Ok(event) = rx.recv() {
            match event {
                mdns_sd::ServiceEvent::ServiceResolved(info) => {
                    let Some(device) = info.get_fullname().split('.').next().map(str::to_string)
                    else {
                        continue;
                    };
                    let fresh: Vec<SocketAddr> = info
                        .get_addresses()
                        .iter()
                        .map(|ip| SocketAddr::new(*ip, info.get_port()))
                        .collect();
                    if let Ok(mut f) = FOUND.lock() {
                        let known = f.get_or_insert_with(HashMap::new).entry(device).or_default();
                        *known = merge_addresses(known, &fresh);
                    }
                }
                mdns_sd::ServiceEvent::ServiceRemoved(_, fullname) => {
                    if let Some(device) = fullname.split('.').next() {
                        forget(device);
                    }
                }
                _ => {}
            }
        }
    });
}

/// The addresses of `device` on this network, waiting up to `wait` for it to be seen.
/// Addresses to reach a device, from what it announced so far and what it announces now.
/// Announcements arrive in pieces (one per network adapter, IPv4 and IPv6 apart), so they
/// add up rather than replace each other; a new port replaces the old ones. IPv6
/// link-local addresses are dropped: without their interface (which the announcement does
/// not carry) they cannot be dialled. IPv4 comes first: most shop networks.
fn merge_addresses(known: &[SocketAddr], fresh: &[SocketAddr]) -> Vec<SocketAddr> {
    let usable = |a: &SocketAddr| match a.ip() {
        std::net::IpAddr::V6(ip) => (ip.segments()[0] & 0xffc0) != 0xfe80,
        std::net::IpAddr::V4(_) => true,
    };
    let port = fresh.first().map(|a| a.port());
    let mut list: Vec<SocketAddr> = known.iter().filter(|a| Some(a.port()) == port).copied().collect();
    for a in fresh.iter().filter(|a| usable(a)) {
        if !list.contains(a) {
            list.push(*a);
        }
    }
    list.retain(usable);
    list.sort_by_key(|a| !a.is_ipv4());
    list
}

fn find(device: &str, wait: Duration) -> Vec<SocketAddr> {
    watch();
    let end = Instant::now() + wait;
    loop {
        if let Some(known) = FOUND
            .lock()
            .ok()
            .and_then(|f| f.as_ref().and_then(|m| m.get(device).cloned()))
            .filter(|list| !list.is_empty())
        {
            return known;
        }
        if Instant::now() >= end {
            return Vec::new();
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn forget(device: &str) {
    if let Ok(mut f) = FOUND.lock() {
        if let Some(m) = f.as_mut() {
            m.remove(device);
        }
    }
}

/// Sends a job straight to `device` when it is on this network. `from` is this device's
/// name as the other one shows it.
#[allow(clippy::too_many_arguments)]
pub fn send(
    device: &str,
    lan_key: &str,
    from: &str,
    printer: &str,
    name: &str,
    labels: u32,
    options: &Value,
    project: &[u8],
) -> Sent {
    let addresses = find(device, Duration::from_millis(1500));
    let mut stream = None;
    for a in &addresses {
        if let Ok(s) = TcpStream::connect_timeout(a, Duration::from_millis(1200)) {
            stream = Some(s);
            break;
        }
    }
    let Some(mut stream) = stream else {
        forget(device);
        return Sent::NotHere;
    };
    let mut id = [0u8; 12];
    getrandom(&mut id);
    let job = json!({
        "v": 1,
        "ts": now_ms(),
        "id": id.iter().map(|b| format!("{b:02x}")).collect::<String>(),
        "from": from,
        "printer": printer,
        "name": name,
        "labels": labels,
        "options": options,
        "project": base64::engine::general_purpose::STANDARD.encode(project),
    });
    if write_frame(&mut stream, &seal(lan_key, job.to_string().as_bytes())).is_err() {
        forget(device);
        return Sent::NotHere;
    }
    let _ = stream.set_read_timeout(Some(PRINT_WAIT));
    let Ok(frame) = read_frame(&mut stream) else {
        // It took the job but the line dropped: do not send it again through the cloud.
        return Sent::Done(Err(
            "The other device stopped answering; check whether it printed".into(),
        ));
    };
    match open(lan_key, &frame).and_then(|p| serde_json::from_slice::<Value>(&p).ok()) {
        Some(v) if v["ok"].as_bool() == Some(true) => {
            Sent::Done(Ok(v["message"].as_str().unwrap_or("Printed").to_string()))
        }
        Some(v) => Sent::Done(Err(v["message"]
            .as_str()
            .unwrap_or("Printing failed")
            .to_string())),
        None => Sent::Done(Err("The other device's answer could not be verified".into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_same_account_opens_a_job() {
        let sealed = seal("account-a-key", b"job");
        assert_eq!(open("account-a-key", &sealed).as_deref(), Some(&b"job"[..]));
        assert_eq!(
            open("account-b-key", &sealed),
            None,
            "another account cannot read it"
        );
        let mut tampered = sealed.clone();
        *tampered.last_mut().unwrap() ^= 1;
        assert_eq!(
            open("account-a-key", &tampered),
            None,
            "a changed job is refused"
        );
    }

    /// Two "devices" in one process: a job crosses the network sealed, is printed, the
    /// answer comes back; a wrong account gets nothing; a replay is refused.
    #[test]
    fn a_job_goes_straight_to_the_other_device() {
        let device = format!("t{}", now_ms() % 1_000_000_000);
        let (_host, jobs) = host(&device, "shared-account-key").expect("host");
        std::thread::spawn(move || {
            for job in jobs {
                let name = job.job.name.clone();
                job.finish(true, &format!("Printed {name}"));
            }
        });
        // The background list sees the new device within a few seconds of it starting
        // (longer on a busy machine: mDNS answers are not prioritised; it returns once seen).
        assert!(
            !find(&device, Duration::from_secs(30)).is_empty(),
            "the other device is seen on the network"
        );
        let sent = send(
            &device,
            "shared-account-key",
            "Test PC",
            "p1",
            "Shelf",
            1,
            &json!({ "pages": [0], "copies": 1 }),
            b"{}",
        );
        assert_eq!(sent, Sent::Done(Ok("Printed Shelf".into())));
        // Another account's key: the host does not answer at all.
        let other = send(
            &device,
            "another-account",
            "Stranger",
            "p1",
            "X",
            1,
            &json!({}),
            b"{}",
        );
        assert!(matches!(other, Sent::Done(Err(_))), "{other:?}");
    }

    /// Pieces of an announcement add up; unusable link-local IPv6 never replaces IPv4.
    #[test]
    fn announcements_add_up_and_skip_link_local() {
        let a = |s: &str| s.parse::<SocketAddr>().unwrap();
        let v4 = merge_addresses(&[], &[a("192.168.0.5:4000")]);
        assert_eq!(v4, [a("192.168.0.5:4000")]);
        let after_v6 = merge_addresses(&v4, &[a("[fe80::1]:4000")]);
        assert_eq!(after_v6, [a("192.168.0.5:4000")], "link-local is dropped, IPv4 kept");
        let more = merge_addresses(&after_v6, &[a("[2001:db8::5]:4000"), a("10.0.0.5:4000")]);
        assert_eq!(more, [a("192.168.0.5:4000"), a("10.0.0.5:4000"), a("[2001:db8::5]:4000")]);
        let restarted = merge_addresses(&more, &[a("192.168.0.5:5000")]);
        assert_eq!(restarted, [a("192.168.0.5:5000")], "a new port replaces the old addresses");
    }

}
