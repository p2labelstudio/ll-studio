//! Bluetooth LE printers from Windows (no pairing, no driver), with the same channel
//! choice, pacing and Dothantech credit handling as the Android app.
use btleplug::api::{
    Central, CharPropFlags, Characteristic, Manager as _, Peripheral as _, ScanFilter, WriteType,
};
use btleplug::platform::{Adapter, Manager, Peripheral};
use futures::StreamExt;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use uuid::Uuid;

use super::direct::Found;

fn uuid(s: &str) -> Uuid {
    Uuid::parse_str(s).expect("valid uuid")
}
fn short(n: u16) -> Uuid {
    uuid(&format!("0000{n:04x}-0000-1000-8000-00805f9b34fb"))
}

/// (service, write characteristic) used by common printer modules, preferred in order.
fn known() -> Vec<(Uuid, Uuid)> {
    vec![
        (short(0xff00), short(0xff02)), // Dothantech, Xprinter, Gprinter…
        (
            uuid("49535343-fe7d-4ae5-8fa9-9fafd205e455"),
            uuid("49535343-8841-43f4-a8d4-ecbe34729bb3"),
        ),
        (short(0x18f0), short(0x2af1)),
        (
            uuid("e7810a71-73ae-499d-8c15-faa9aef0c3f2"),
            uuid("bef8d6c9-9c21-4c9e-b632-bd58c1009f9f"),
        ),
        (
            uuid("6e400001-b5a3-f393-e0a9-e50e24dcca9e"),
            uuid("6e400002-b5a3-f393-e0a9-e50e24dcca9e"),
        ),
        (short(0xffe0), short(0xffe1)),
        (short(0xae30), short(0xae01)), // cat printers
    ]
}

/// Keeps Windows' Bluetooth libraries loaded until the app ends. They are released when the
/// last thread using them ends, but the objects made from them are kept for the whole
/// program: the next check for a printer nearby then called into a library that was gone.
#[cfg(windows)]
fn keep_windows_runtime() {
    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoIncrementMTAUsage(cookie: *mut *mut std::ffi::c_void) -> i32;
    }
    let mut cookie = std::ptr::null_mut();
    // Never given back on purpose. If it fails, Bluetooth works as before.
    unsafe { CoIncrementMTAUsage(&mut cookie) };
}
#[cfg(not(windows))]
fn keep_windows_runtime() {}

fn runtime() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        keep_windows_runtime();
        tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .expect("tokio runtime")
    })
}

/// Why Bluetooth cannot be used. As a Snap the app needs a permission, and without it the
/// system only says "access denied".
fn unavailable(e: impl std::fmt::Display) -> String {
    match crate::paths::snap() {
        Some(snap) => format!("Bluetooth: {e}. Run \"sudo snap connect {snap}:bluez\" in a terminal to allow Bluetooth printers."),
        None => format!("Bluetooth: {e}"),
    }
}

async fn adapter() -> Result<Adapter, String> {
    let manager = Manager::new().await.map_err(unavailable)?;
    manager
        .adapters()
        .await
        .map_err(unavailable)?
        .into_iter()
        .next()
        .ok_or_else(|| "No Bluetooth adapter found".to_string())
}

/// Nearby Bluetooth LE devices (scans for `seconds`). Printer-like ones come first.
pub fn scan(seconds: u64) -> Result<Vec<Found>, String> {
    runtime().block_on(async {
        let adapter = adapter().await?;
        adapter
            .start_scan(ScanFilter::default())
            .await
            .map_err(|e| format!("Bluetooth scan: {e}"))?;
        tokio::time::sleep(Duration::from_secs(seconds)).await;
        let _ = adapter.stop_scan().await;
        let services: Vec<Uuid> = known().into_iter().map(|(s, _)| s).collect();
        let mut out = Vec::new();
        for p in adapter.peripherals().await.map_err(|e| e.to_string())? {
            let Ok(Some(props)) = p.properties().await else {
                continue;
            };
            let Some(name) = props.local_name.filter(|n| !n.trim().is_empty()) else {
                continue;
            };
            let printer = props.services.iter().any(|s| services.contains(s));
            out.push((
                printer,
                props.rssi.unwrap_or(-127),
                Found {
                    name,
                    address: format!("ble://{}", props.address),
                    detail: format!(
                        "{}{}",
                        if printer { "Printer · " } else { "" },
                        props
                            .rssi
                            .map_or(String::new(), |r| format!("signal {r} dBm"))
                    ),
                },
            ));
        }
        out.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
        Ok(out.into_iter().map(|(_, _, f)| f).collect())
    })
}

/// An open connection, kept between jobs so printing one by one stays fast.
struct Link {
    address: String,
    peripheral: Peripheral,
    write: Characteristic,
    credits: Option<Arc<AtomicI32>>,
    replies: Arc<Mutex<Vec<u8>>>,
    alive: Arc<AtomicBool>,
}

fn open() -> &'static Mutex<Option<Link>> {
    static OPEN: OnceLock<Mutex<Option<Link>>> = OnceLock::new();
    OPEN.get_or_init(|| Mutex::new(None))
}

async fn connect(address: &str) -> Result<Link, String> {
    let adapter = adapter().await?;
    let find = |list: Vec<Peripheral>| {
        list.into_iter()
            .find(|p| p.address().to_string().eq_ignore_ascii_case(address))
    };
    let mut found = find(adapter.peripherals().await.unwrap_or_default());
    if found.is_none() {
        // Unknown to Windows yet: scan briefly until it shows up.
        adapter
            .start_scan(ScanFilter::default())
            .await
            .map_err(|e| e.to_string())?;
        for _ in 0..16 {
            tokio::time::sleep(Duration::from_millis(500)).await;
            found = find(adapter.peripherals().await.unwrap_or_default());
            if found.is_some() {
                break;
            }
        }
        let _ = adapter.stop_scan().await;
    }
    let peripheral = found.ok_or("Printer not found. Is it on and close by?")?;
    if !peripheral.is_connected().await.unwrap_or(false) {
        tokio::time::timeout(Duration::from_secs(15), peripheral.connect())
            .await
            .map_err(|_| "The printer did not answer the connection".to_string())?
            .map_err(|e| format!("Could not connect: {e}"))?;
    }
    peripheral
        .discover_services()
        .await
        .map_err(|e| format!("Could not read the printer's services: {e}"))?;
    let chars = peripheral.characteristics();
    let writable = |c: &Characteristic| {
        c.properties
            .intersects(CharPropFlags::WRITE | CharPropFlags::WRITE_WITHOUT_RESPONSE)
    };
    let generic = [short(0x1800), short(0x1801), short(0x180a), short(0x180f)];
    let write = known()
        .into_iter()
        .find_map(|(s, w)| {
            chars
                .iter()
                .find(|c| c.service_uuid == s && c.uuid == w)
                .cloned()
        })
        .or_else(|| {
            let mut c: Vec<_> = chars
                .iter()
                .filter(|c| !generic.contains(&c.service_uuid) && writable(c))
                .cloned()
                .collect();
            c.sort_by_key(|c| !c.properties.contains(CharPropFlags::WRITE_WITHOUT_RESPONSE));
            c.into_iter().next()
        })
        .ok_or("This device has no printer data channel")?;
    // Listen to the data service's notifications: replies, and credits on FF03.
    let credits_uuid = short(0xff03);
    let mut credits = None;
    for c in chars.iter().filter(|c| {
        c.service_uuid == write.service_uuid
            && c.properties
                .intersects(CharPropFlags::NOTIFY | CharPropFlags::INDICATE)
    }) {
        let _ = peripheral.subscribe(c).await;
        if c.uuid == credits_uuid {
            credits = Some(Arc::new(AtomicI32::new(0)));
        }
    }
    let replies = Arc::new(Mutex::new(Vec::new()));
    let alive = Arc::new(AtomicBool::new(true));
    if let Ok(mut stream) = peripheral.notifications().await {
        let (credits, replies, alive) = (credits.clone(), replies.clone(), alive.clone());
        runtime().spawn(async move {
            while let Some(n) = stream.next().await {
                if n.uuid == credits_uuid {
                    if let (Some(c), [1, k, ..]) = (&credits, n.value.as_slice()) {
                        c.fetch_add(*k as i32, Ordering::SeqCst);
                    }
                } else if let Ok(mut r) = replies.lock() {
                    r.extend_from_slice(&n.value);
                }
            }
            alive.store(false, Ordering::SeqCst);
        });
    }
    Ok(Link {
        address: address.to_string(),
        peripheral,
        write,
        credits,
        replies,
        alive,
    })
}

async fn write_all(link: &Link, bytes: &[u8], paced: bool) -> Result<(), String> {
    let no_response = link
        .write
        .properties
        .contains(CharPropFlags::WRITE_WITHOUT_RESPONSE);
    let kind = if no_response {
        WriteType::WithoutResponse
    } else {
        WriteType::WithResponse
    };
    // Windows negotiates the MTU itself; 180 bytes fits the common 185+ MTUs.
    let chunk = if paced { 180 } else { 180 };
    let mut credit_mode = link.credits.is_some();
    if let Some(c) = &link.credits {
        if c.load(Ordering::SeqCst) <= 0 {
            for _ in 0..30 {
                tokio::time::sleep(Duration::from_millis(50)).await;
                if c.load(Ordering::SeqCst) > 0 {
                    break;
                }
            }
            credit_mode = c.load(Ordering::SeqCst) > 0;
        }
    }
    for part in bytes.chunks(chunk) {
        if credit_mode {
            let c = link.credits.as_ref().unwrap();
            let mut waited = 0;
            while c.load(Ordering::SeqCst) <= 0 {
                tokio::time::sleep(Duration::from_millis(2)).await;
                waited += 2;
                if waited > 15_000 {
                    return Err("The printer stopped accepting data".into());
                }
            }
            c.fetch_sub(1, Ordering::SeqCst);
        }
        link.peripheral
            .write(&link.write, part, kind)
            .await
            .map_err(|e| format!("Bluetooth write failed: {e}"))?;
        if paced {
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
    }
    Ok(())
}

fn with_link<T>(
    address: &str,
    f: impl AsyncFnOnce(&Link) -> Result<T, String>,
) -> Result<T, String> {
    let mut slot = open().lock().unwrap_or_else(|e| e.into_inner());
    runtime().block_on(async {
        let reuse = match slot.as_ref() {
            Some(l) => {
                l.address.eq_ignore_ascii_case(address)
                    && l.alive.load(Ordering::SeqCst)
                    && l.peripheral.is_connected().await.unwrap_or(false)
            }
            None => false,
        };
        if !reuse {
            if let Some(old) = slot.take() {
                let _ = old.peripheral.disconnect().await;
            }
            *slot = Some(connect(address).await?);
        }
        let result = f(slot.as_ref().unwrap()).await;
        if result.is_err() {
            if let Some(old) = slot.take() {
                let _ = old.peripheral.disconnect().await;
            }
        }
        result
    })
}

/// Whether the printer is in reach: connected now (or printing), or advertising nearby
/// during a scan of up to `seconds`.
pub fn nearby(address: &str, seconds: u64) -> bool {
    match open().try_lock() {
        Ok(slot) => {
            if slot.as_ref().is_some_and(|l| {
                l.address.eq_ignore_ascii_case(address) && l.alive.load(Ordering::SeqCst)
            }) {
                return true;
            }
        }
        // A job is being sent right now.
        Err(_) => return true,
    }
    runtime().block_on(async {
        let Ok(adapter) = adapter().await else {
            return false;
        };
        if adapter.start_scan(ScanFilter::default()).await.is_err() {
            return false;
        }
        let mut seen = false;
        for _ in 0..seconds * 2 {
            tokio::time::sleep(Duration::from_millis(500)).await;
            seen = adapter
                .peripherals()
                .await
                .unwrap_or_default()
                .iter()
                .any(|p| p.address().to_string().eq_ignore_ascii_case(address));
            if seen {
                break;
            }
        }
        let _ = adapter.stop_scan().await;
        seen
    })
}

/// Sends a job; `paced` uses Dothantech's write pacing.
pub fn send(address: &str, bytes: &[u8], paced: bool) -> Result<(), String> {
    with_link(address, async |link| write_all(link, bytes, paced).await)
}

/// Asks a Dothantech printer for its head width (dots), dpi and darkness levels.
pub fn head_info(address: &str) -> Option<(u32, u32, u8)> {
    with_link(address, async |link| {
        async fn query(link: &Link, cmd: u8) -> Option<Vec<u8>> {
            link.replies.lock().ok()?.clear();
            let packet = [0x1F, cmd, 0x00, !cmd];
            write_all(link, &packet, false).await.ok()?;
            for _ in 0..30 {
                tokio::time::sleep(Duration::from_millis(50)).await;
                let r = link.replies.lock().ok()?.clone();
                if let Some(i) = r.windows(2).position(|w| w[0] == 0x1F && w[1] == cmd) {
                    let len = *r.get(i + 2)? as usize;
                    if r.len() >= i + 3 + len {
                        return Some(r[i + 3..i + 3 + len].to_vec());
                    }
                }
            }
            None
        }
        let num = |d: &[u8]| match d.len() {
            0 => None,
            1 => Some(d[0] as u32),
            _ => Some(((d[0] as u32) << 8) | d[1] as u32),
        };
        let width = query(link, 0x72)
            .await
            .as_deref()
            .and_then(num)
            .ok_or("no answer")?;
        let dpi = query(link, 0x71)
            .await
            .as_deref()
            .and_then(num)
            .filter(|d| (100..=1200).contains(d))
            .unwrap_or(203);
        let levels = query(link, 0x43)
            .await
            .and_then(|d| d.get(1).copied())
            .filter(|l| (2..=32).contains(l))
            .unwrap_or(15);
        Ok((width, dpi, levels))
    })
    .ok()
}
