//! Printers reached directly, without a Windows printer queue or driver: network (raw
//! port 9100), serial/COM ports (including paired Bluetooth serial), USB printer-class
//! devices, Bluetooth LE and IPP/AirPrint. A direct printer is identified by an address
//! with a scheme, e.g. `tcp://192.168.1.50:9100`, `com://COM5?baud=9600`, `usb://…`,
//! `ble://AA:BB:CC:DD:EE:FF`, `ipp://host:631/ipp/print`.
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct DirectPrinter {
    pub name: String,
    pub address: String,
}

/// A printer found by [`discover`].
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub name: String,
    pub address: String,
    pub detail: String,
}

pub fn is_direct(address: &str) -> bool {
    address.contains("://")
}

/// What kind of link an address uses, for display.
pub fn kind(address: &str) -> &'static str {
    match address.split("://").next().unwrap_or("") {
        "tcp" => "Network",
        "com" => "Serial port",
        "usb" => "USB",
        "ble" => "Bluetooth LE",
        "ipp" => "AirPrint / IPP",
        _ => "Direct",
    }
}

fn store_path() -> PathBuf {
    if let Some(p) = std::env::var_os("LABEL_STUDIO_PRINTERS") {
        return PathBuf::from(p);
    }
    crate::paths::local_data_or_temp()
        .join("Label Studio")
        .join("printers.json")
}

/// Direct printers the user has added.
pub fn saved() -> Vec<DirectPrinter> {
    std::fs::read(store_path())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save(list: &[DirectPrinter]) -> Result<(), String> {
    let path = store_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_vec_pretty(list).map_err(|e| e.to_string())?;
    crate::formats::write_atomic(&path, &json)
}

/// Adds or renames a direct printer (keyed by address). Names stay unique, since jobs
/// and settings refer to printers by name.
pub fn add(name: &str, address: &str) -> Result<String, String> {
    let mut list = saved();
    list.retain(|p| p.address != address);
    let mut unique = name.trim().to_string();
    if unique.is_empty() {
        unique = address.to_string();
    }
    let taken = |n: &str| {
        list.iter().any(|p| p.name == n)
            || super::spool::printers()
                .unwrap_or_default()
                .iter()
                .any(|p| p.name == n)
    };
    let base = unique.clone();
    let mut i = 2;
    while taken(&unique) {
        unique = format!("{base} ({i})");
        i += 1;
    }
    list.push(DirectPrinter {
        name: unique.clone(),
        address: address.to_string(),
    });
    save(&list)?;
    Ok(unique)
}

pub fn remove(address: &str) -> Result<(), String> {
    let mut list = saved();
    list.retain(|p| p.address != address);
    save(&list)
}

/// Sends a finished job (printer-language bytes) to a direct printer.
pub fn send(address: &str, bytes: &[u8], paced: bool) -> Result<(), String> {
    let (scheme, rest) = address
        .split_once("://")
        .ok_or("Not a direct printer address")?;
    match scheme {
        "tcp" => {
            let target = if rest.contains(':') {
                rest.to_string()
            } else {
                format!("{rest}:9100")
            };
            let addr = std::net::ToSocketAddrs::to_socket_addrs(&target)
                .map_err(|e| format!("{target}: {e}"))?
                .next()
                .ok_or("Printer address not found")?;
            let mut s = std::net::TcpStream::connect_timeout(&addr, Duration::from_secs(5))
                .map_err(|_| format!("No printer answered at {target}"))?;
            // In pieces: Windows takes a whole job at once and would not tell that the printer
            // had gone in the middle of it.
            let lost = |e: std::io::Error| format!("The connection to {target} broke off ({e})");
            for piece in bytes.chunks(16 * 1024) {
                s.write_all(piece).map_err(lost)?;
            }
            s.flush().map_err(lost)?;
            // Let the printer read everything before the connection closes.
            std::thread::sleep(Duration::from_millis(300));
            match s.take_error() {
                Ok(None) => Ok(()),
                Ok(Some(e)) | Err(e) => Err(lost(e)),
            }
        }
        "com" => {
            let (port, query) = rest.split_once('?').unwrap_or((rest, ""));
            let baud = query
                .split('&')
                .find_map(|kv| kv.strip_prefix("baud="))
                .and_then(|b| b.parse().ok())
                .unwrap_or(9600);
            native::serial_write(port, baud, bytes, paced)
        }
        "usb" => native::usb_write(rest, bytes),
        #[cfg(feature = "desktop")]
        "ble" => super::ble::send(rest, bytes, paced),
        "ipp" => Err("IPP printers take pages, not printer-language jobs".into()),
        _ => Err(format!("Unknown printer address {address}")),
    }
}

/// Whether a direct printer can be reached right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Checking,
    Yes,
    No,
}

struct Check {
    result: Option<bool>,
    at: std::time::Instant,
    running: bool,
}

fn checks() -> &'static std::sync::Mutex<std::collections::HashMap<String, Check>> {
    static C: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, Check>>> =
        std::sync::OnceLock::new();
    C.get_or_init(Default::default)
}

/// Whether a direct printer answers, from a check made in the background (never blocks).
/// A check older than 30 seconds starts again; the last answer shows meanwhile.
pub fn reach(address: &str) -> Reach {
    let mut map = checks().lock().unwrap_or_else(|e| e.into_inner());
    let stale = map
        .get(address)
        .is_none_or(|c| !c.running && c.at.elapsed() > Duration::from_secs(30));
    if stale {
        let result = map.get(address).and_then(|c| c.result);
        map.insert(
            address.to_string(),
            Check { result, at: std::time::Instant::now(), running: true },
        );
        let addr = address.to_string();
        std::thread::spawn(move || {
            let ok = in_reach(&addr);
            let mut map = checks().lock().unwrap_or_else(|e| e.into_inner());
            map.insert(addr, Check { result: Some(ok), at: std::time::Instant::now(), running: false });
        });
    }
    match map.get(address) {
        Some(Check { result: Some(true), .. }) => Reach::Yes,
        Some(Check { result: Some(false), .. }) => Reach::No,
        // Nobody waits longer than this for a first answer (a Bluetooth scan takes 6 seconds).
        Some(c) if c.at.elapsed() > Duration::from_secs(20) => Reach::No,
        _ => Reach::Checking,
    }
}

/// Forgets earlier checks, so the next [`reach`] asks the printers again.
pub fn recheck() {
    checks()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .retain(|_, c| c.running);
}

/// Asks the printer itself: a network connection, the port being present, or the
/// Bluetooth printer advertising nearby.
fn in_reach(address: &str) -> bool {
    let Some((scheme, rest)) = address.split_once("://") else {
        return false;
    };
    let connect = |target: String| {
        std::net::ToSocketAddrs::to_socket_addrs(&target)
            .ok()
            .and_then(|mut a| a.next())
            .is_some_and(|a| {
                std::net::TcpStream::connect_timeout(&a, Duration::from_secs(2)).is_ok()
            })
    };
    match scheme {
        "tcp" => connect(if rest.contains(':') { rest.to_string() } else { format!("{rest}:9100") }),
        "ipp" => {
            let host = rest.split('/').next().unwrap_or(rest);
            connect(if host.contains(':') { host.to_string() } else { format!("{host}:631") })
        }
        "com" => {
            let port = rest.split('?').next().unwrap_or(rest);
            native::serial_ports().iter().any(|f| {
                f.address
                    .trim_start_matches("com://")
                    .split('?')
                    .next()
                    .is_some_and(|p| p.eq_ignore_ascii_case(port))
            })
        }
        "usb" => native::usb_printers().iter().any(|f| f.address.eq_ignore_ascii_case(address)),
        #[cfg(feature = "desktop")]
        "ble" => {
            // One Bluetooth scan at a time.
            static SCAN: std::sync::Mutex<()> = std::sync::Mutex::new(());
            let _one = SCAN.lock().unwrap_or_else(|e| e.into_inner());
            super::ble::nearby(rest, 6)
        }
        _ => false,
    }
}

/// Printers that can be added: serial ports, USB printers and (when built for the
/// desktop) Bluetooth LE devices and IPP printers on the network.
pub fn discover_local() -> Vec<Found> {
    let mut out = native::serial_ports();
    out.extend(native::usb_printers());
    out
}

#[cfg(windows)]
mod native {
    use super::{device_id_field, usb_name, Found};
    use std::ffi::c_void;
    use std::io::Write;
    use std::os::windows::io::AsRawHandle;

    type Handle = *mut c_void;

    #[repr(C)]
    #[derive(Default)]
    struct Dcb {
        len: u32,
        baud: u32,
        flags: u32,
        reserved: u16,
        xon_lim: u16,
        xoff_lim: u16,
        byte_size: u8,
        parity: u8,
        stop_bits: u8,
        xon: i8,
        xoff: i8,
        error: i8,
        eof: i8,
        evt: i8,
        reserved1: u16,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCommState(file: Handle, dcb: *mut Dcb) -> i32;
        fn SetCommState(file: Handle, dcb: *const Dcb) -> i32;
        fn DeviceIoControl(
            file: Handle,
            code: u32,
            input: *const c_void,
            in_len: u32,
            output: *mut c_void,
            out_len: u32,
            returned: *mut u32,
            overlapped: *mut c_void,
        ) -> i32;
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegOpenKeyExW(key: isize, sub: *const u16, opts: u32, sam: u32, out: *mut isize) -> i32;
        fn RegEnumValueW(
            key: isize,
            index: u32,
            name: *mut u16,
            name_len: *mut u32,
            reserved: *mut u32,
            kind: *mut u32,
            data: *mut u8,
            data_len: *mut u32,
        ) -> i32;
        fn RegCloseKey(key: isize) -> i32;
    }

    #[repr(C)]
    struct Guid(u32, u16, u16, [u8; 8]);
    #[repr(C)]
    struct InterfaceData {
        size: u32,
        class: Guid,
        flags: u32,
        reserved: usize,
    }

    #[link(name = "setupapi")]
    unsafe extern "system" {
        fn SetupDiGetClassDevsW(
            class: *const Guid,
            enumerator: *const u16,
            parent: Handle,
            flags: u32,
        ) -> Handle;
        fn SetupDiEnumDeviceInterfaces(
            set: Handle,
            info: *const c_void,
            class: *const Guid,
            index: u32,
            data: *mut InterfaceData,
        ) -> i32;
        fn SetupDiGetDeviceInterfaceDetailW(
            set: Handle,
            data: *const InterfaceData,
            detail: *mut u8,
            size: u32,
            required: *mut u32,
            info: *mut c_void,
        ) -> i32;
        fn SetupDiDestroyDeviceInfoList(set: Handle) -> i32;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    pub fn serial_write(port: &str, baud: u32, bytes: &[u8], paced: bool) -> Result<(), String> {
        let path = format!(r"\\.\{}", port.trim());
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .map_err(|e| format!("{port}: {e}. Is another program using it?"))?;
        unsafe {
            let h = file.as_raw_handle() as Handle;
            let mut dcb = Dcb {
                len: std::mem::size_of::<Dcb>() as u32,
                ..Default::default()
            };
            if GetCommState(h, &mut dcb) != 0 {
                dcb.baud = baud;
                dcb.byte_size = 8;
                dcb.parity = 0;
                dcb.stop_bits = 0;
                dcb.flags |= 1; // fBinary
                SetCommState(h, &dcb);
            }
        }
        // Paced: small blocks for Bluetooth serial links with tiny buffers.
        let chunk = if paced { 180 } else { 4096 };
        for part in bytes.chunks(chunk) {
            file.write_all(part).map_err(|e| e.to_string())?;
            if paced {
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
        }
        file.flush().map_err(|e| e.to_string())
    }

    /// COM ports from the registry (HARDWARE\DEVICEMAP\SERIALCOMM).
    pub fn serial_ports() -> Vec<Found> {
        const HKLM: isize = 0x80000002u32 as i32 as isize;
        let mut out = Vec::new();
        unsafe {
            let mut key = 0isize;
            if RegOpenKeyExW(
                HKLM,
                wide(r"HARDWARE\DEVICEMAP\SERIALCOMM").as_ptr(),
                0,
                0x20019,
                &mut key,
            ) != 0
            {
                return out;
            }
            for i in 0.. {
                let mut name = [0u16; 256];
                let mut name_len = name.len() as u32;
                let mut data = [0u8; 256];
                let mut data_len = data.len() as u32;
                let mut kind = 0u32;
                if RegEnumValueW(
                    key,
                    i,
                    name.as_mut_ptr(),
                    &mut name_len,
                    std::ptr::null_mut(),
                    &mut kind,
                    data.as_mut_ptr(),
                    &mut data_len,
                ) != 0
                {
                    break;
                }
                let device = String::from_utf16_lossy(&name[..name_len as usize]);
                let words: Vec<u16> = data[..data_len as usize]
                    .chunks(2)
                    .map(|c| u16::from_le_bytes([c[0], c.get(1).copied().unwrap_or(0)]))
                    .collect();
                let port = String::from_utf16_lossy(&words)
                    .trim_end_matches('\0')
                    .to_string();
                let lower = device.to_lowercase();
                let what = if lower.contains("bthmodem") || lower.contains("bth") {
                    "Bluetooth serial (paired)"
                } else if lower.contains("usb")
                    || lower.contains("vcp")
                    || lower.contains("silab")
                    || lower.contains("ch34")
                {
                    "USB serial"
                } else {
                    "Serial port"
                };
                out.push(Found {
                    name: format!("{port} – {what}"),
                    address: format!("com://{port}?baud=9600"),
                    detail: device,
                });
            }
            RegCloseKey(key);
        }
        out.sort_by(|a, b| a.address.cmp(&b.address));
        out
    }

    const USBPRINT: Guid = Guid(
        0x28d78fad,
        0x5a12,
        0x11d1,
        [0xae, 0x5b, 0x00, 0x00, 0xf8, 0x03, 0xa8, 0xc2],
    );

    /// USB printer-class devices (served by Windows' usbprint driver, no vendor driver).
    pub fn usb_printers() -> Vec<Found> {
        let mut out = Vec::new();
        unsafe {
            let set = SetupDiGetClassDevsW(&USBPRINT, std::ptr::null(), std::ptr::null_mut(), 0x12); // PRESENT | DEVICEINTERFACE
            if set.is_null() || set as isize == -1 {
                return out;
            }
            for i in 0.. {
                let mut data = InterfaceData {
                    size: std::mem::size_of::<InterfaceData>() as u32,
                    class: Guid(0, 0, 0, [0; 8]),
                    flags: 0,
                    reserved: 0,
                };
                if SetupDiEnumDeviceInterfaces(set, std::ptr::null(), &USBPRINT, i, &mut data) == 0
                {
                    break;
                }
                let mut required = 0u32;
                SetupDiGetDeviceInterfaceDetailW(
                    set,
                    &data,
                    std::ptr::null_mut(),
                    0,
                    &mut required,
                    std::ptr::null_mut(),
                );
                let mut buf = vec![0u8; required.max(8) as usize];
                // cbSize of SP_DEVICE_INTERFACE_DETAIL_DATA_W: 8 on 64-bit, 6 on 32-bit.
                let cb: u32 = if cfg!(target_pointer_width = "64") {
                    8
                } else {
                    6
                };
                buf[..4].copy_from_slice(&cb.to_le_bytes());
                if SetupDiGetDeviceInterfaceDetailW(
                    set,
                    &data,
                    buf.as_mut_ptr(),
                    required,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                ) == 0
                {
                    continue;
                }
                let words: Vec<u16> = buf[4..]
                    .chunks(2)
                    .map(|c| u16::from_le_bytes([c[0], c.get(1).copied().unwrap_or(0)]))
                    .take_while(|w| *w != 0)
                    .collect();
                let path = String::from_utf16_lossy(&words);
                let id = ieee1284(&path);
                let name = usb_name(
                    id.as_deref().and_then(|s| device_id_field(s, &["MFG", "MANUFACTURER"])),
                    id.as_deref().and_then(|s| device_id_field(s, &["MDL", "MODEL"])),
                );
                out.push(Found {
                    name,
                    address: format!("usb://{path}"),
                    detail: "USB".into(),
                });
            }
            SetupDiDestroyDeviceInfoList(set);
        }
        out
    }

    /// The printer's IEEE 1284 device id ("MFG:…;MDL:…;").
    fn ieee1284(path: &str) -> Option<String> {
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .ok()?;
        let mut buf = [0u8; 1024];
        let mut got = 0u32;
        let ok = unsafe {
            DeviceIoControl(
                file.as_raw_handle() as Handle,
                0x220034,
                std::ptr::null(),
                0,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                &mut got,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 || got < 2 {
            return None;
        }
        let len = (u16::from_be_bytes([buf[0], buf[1]]) as usize).min(got as usize);
        Some(String::from_utf8_lossy(&buf[2..len.max(2)]).into_owned())
    }

    pub fn usb_write(path: &str, bytes: &[u8]) -> Result<(), String> {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .open(path)
            .map_err(|e| format!("USB printer: {e}. Is it switched on and connected?"))?;
        for part in bytes.chunks(16384) {
            file.write_all(part)
                .map_err(|e| format!("USB printer: {e}"))?;
        }
        file.flush().map_err(|e| e.to_string())
    }
}

#[cfg(not(windows))]
mod native {
    use super::{device_id_field, usb_name, Found};
    use std::io::Write;
    use std::path::{Path, PathBuf};

    pub fn serial_write(_: &str, _: u32, _: &[u8], _: bool) -> Result<(), String> {
        Err("Serial printing is available on Windows".into())
    }
    pub fn serial_ports() -> Vec<Found> {
        Vec::new()
    }

    /// A USB printer the Linux kernel's own printer driver (usblp) serves.
    pub(super) struct UsbPrinter {
        pub found: Found,
        /// The device it is written to, such as `/dev/usb/lp0`. Its number changes with the
        /// order printers are switched on in, so it is looked up for every job.
        pub node: PathBuf,
    }

    /// Reads the kernel's list of USB devices. Every printer has a folder for its printer
    /// interface with the IEEE 1284 id and the device's name in it.
    pub(super) fn usb_list(devices: &Path) -> Vec<UsbPrinter> {
        let mut out = Vec::new();
        for entry in std::fs::read_dir(devices).into_iter().flatten().flatten() {
            let folder = entry.path();
            let interface = entry.file_name().to_string_lossy().into_owned();
            // "1-2:1.0" is interface 1.0 of the device in port 1-2.
            let Some((port, _)) = interface.split_once(':') else { continue };
            let Some(node) = std::fs::read_dir(folder.join("usbmisc"))
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.file_name())
                .find(|n| n.to_string_lossy().starts_with("lp"))
            else {
                continue;
            };
            let read = |path: PathBuf| std::fs::read_to_string(path).ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
            let device = |name: &str| read(devices.join(port).join(name));
            let (Some(vendor), Some(product)) = (device("idVendor"), device("idProduct")) else { continue };
            let id = read(folder.join("ieee1284_id")).unwrap_or_default();
            // Without a serial number, the port tells two printers of one model apart.
            let which = device("serial").map_or(format!("@{port}"), |serial| format!("/{serial}"));
            out.push(UsbPrinter {
                found: Found {
                    name: usb_name(
                        device_id_field(&id, &["MFG", "MANUFACTURER"]).or_else(|| device("manufacturer")),
                        device_id_field(&id, &["MDL", "MODEL"]).or_else(|| device("product")),
                    ),
                    address: format!("usb://{vendor}:{product}{which}"),
                    detail: "USB".into(),
                },
                node: Path::new("/dev/usb").join(node),
            });
        }
        out.sort_by(|a, b| a.found.address.cmp(&b.found.address));
        out
    }

    fn connected() -> Vec<UsbPrinter> {
        usb_list(Path::new("/sys/bus/usb/devices"))
    }

    pub fn usb_printers() -> Vec<Found> {
        connected().into_iter().map(|p| p.found).collect()
    }

    pub fn usb_write(which: &str, bytes: &[u8]) -> Result<(), String> {
        let printer = connected()
            .into_iter()
            .find(|p| p.found.address.trim_start_matches("usb://").eq_ignore_ascii_case(which))
            .ok_or("The USB printer is not connected. Is it switched on?")?;
        write_to(&printer.node, bytes)
    }

    pub(super) fn write_to(node: &Path, bytes: &[u8]) -> Result<(), String> {
        let mut file = std::fs::OpenOptions::new().write(true).open(node).map_err(|e| match e.kind() {
            std::io::ErrorKind::PermissionDenied => no_access(crate::paths::snap().as_deref()),
            std::io::ErrorKind::ResourceBusy => "Another program is using the USB printer. Close it and print again.".to_string(),
            _ => format!("USB printer: {e}. Is it switched on and connected?"),
        })?;
        for part in bytes.chunks(16384) {
            file.write_all(part).map_err(|e| format!("USB printer: {e}"))?;
        }
        file.flush().map_err(|e| e.to_string())
    }

    /// Linux lets only members of the "lp" group write to a USB printer; the Snap Store's
    /// sandbox asks for a permission as well.
    pub(super) fn no_access(snap: Option<&str>) -> String {
        let group = "run \"sudo usermod -aG lp $USER\" in a terminal, then sign out and in again";
        if let Some(snap) = snap {
            format!("LL Studio may not use USB printers yet. Run \"sudo snap connect {snap}:raw-usb\" in a terminal. If that is not enough, {group}.")
        } else {
            format!("Linux does not let you use USB printers yet: {group}.")
        }
    }
}

/// One field of an IEEE 1284 device id ("MFG:…;MDL:…;").
fn device_id_field(id: &str, keys: &[&str]) -> Option<String> {
    id.split(';').find_map(|kv| {
        let (k, v) = kv.split_once(':')?;
        (keys.iter().any(|w| k.trim().eq_ignore_ascii_case(w)) && !v.trim().is_empty()).then(|| v.trim().to_string())
    })
}

/// The maker and model as one name, without the maker twice.
fn usb_name(make: Option<String>, model: Option<String>) -> String {
    match (make, model) {
        (Some(a), Some(b)) if !b.to_lowercase().starts_with(&a.to_lowercase()) => format!("{a} {b}"),
        (_, Some(b)) => b,
        _ => "USB printer".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_and_sends_over_tcp() {
        let file = std::env::temp_dir().join(format!("ls-printers-{}.json", std::process::id()));
        unsafe { std::env::set_var("LABEL_STUDIO_PRINTERS", &file) };
        let _ = std::fs::remove_file(&file);
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let address = format!("tcp://127.0.0.1:{port}");
        let name = add("Shop printer", &address).unwrap();
        assert_eq!(
            saved(),
            vec![DirectPrinter {
                name: name.clone(),
                address: address.clone()
            }]
        );
        let reader = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut got = Vec::new();
            std::io::Read::read_to_end(&mut s, &mut got).unwrap();
            got
        });
        send(&address, b"SIZE 50 mm,15 mm\r\n", false).unwrap();
        assert_eq!(reader.join().unwrap(), b"SIZE 50 mm,15 mm\r\n");
        assert_eq!(kind(&address), "Network");
        remove(&address).unwrap();
        assert!(saved().is_empty());
    }

    #[test]
    fn a_usb_printer_is_named_after_its_maker_and_model() {
        let id = "MFG:Xprinter;CMD:TSPL;MDL:XP-420B;CLS:PRINTER;";
        let name = |id: &str| usb_name(device_id_field(id, &["MFG"]), device_id_field(id, &["MDL"]));
        assert_eq!(name(id), "Xprinter XP-420B");
        assert_eq!(name("MFG:Zebra;MDL:Zebra ZD421;"), "Zebra ZD421");
        assert_eq!(name("MFG:;MDL:;"), "USB printer");
    }

    /// The kernel's device list as Linux 6 shows it, with a printer that has a serial number,
    /// one without, and a keyboard.
    #[test]
    #[cfg(target_os = "linux")]
    fn linux_usb_printers_keep_their_address_when_the_number_changes() {
        let root = std::env::temp_dir().join(format!("ll-usb-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let put = |path: &str, text: &str| {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        put("1-2/idVendor", "2d37\n");
        put("1-2/idProduct", "83d7\n");
        put("1-2/serial", "A1 77\n");
        put("1-2:1.0/ieee1284_id", "MFG:Xprinter;CMD:TSPL;MDL:XP-420B;\n");
        put("1-2:1.0/usbmisc/lp0/dev", "180:0\n");
        put("3-1.4/idVendor", "0fe6\n");
        put("3-1.4/idProduct", "811e\n");
        put("3-1.4/product", "Label printer\n");
        put("3-1.4:1.0/usbmisc/lp1/dev", "180:1\n");
        put("1-5/idVendor", "046d\n");
        put("1-5:1.0/bInterfaceClass", "03\n");
        let seen = || {
            native::usb_list(&root)
                .into_iter()
                .map(|p| (p.found.name, p.found.address, p.node.to_string_lossy().into_owned()))
                .collect::<Vec<_>>()
        };
        let row = |a: &str, b: &str, c: &str| (a.to_string(), b.to_string(), c.to_string());
        assert_eq!(
            seen(),
            [
                row("Label printer", "usb://0fe6:811e@3-1.4", "/dev/usb/lp1"),
                row("Xprinter XP-420B", "usb://2d37:83d7/A1 77", "/dev/usb/lp0"),
            ]
        );
        std::fs::rename(root.join("1-2:1.0/usbmisc/lp0"), root.join("1-2:1.0/usbmisc/lp4")).unwrap();
        assert_eq!(seen()[1], row("Xprinter XP-420B", "usb://2d37:83d7/A1 77", "/dev/usb/lp4"));
        assert!(native::usb_list(&root.join("none")).is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn a_linux_usb_job_arrives_whole_and_a_refusal_says_what_to_do() {
        let file = std::env::temp_dir().join(format!("ll-usb-job-{}", std::process::id()));
        std::fs::write(&file, b"").unwrap();
        let job: Vec<u8> = (0..40_000u32).map(|n| n as u8).collect();
        native::write_to(&file, &job).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), job);
        std::fs::remove_file(&file).unwrap();
        assert!(native::write_to(&file, &job).unwrap_err().contains("switched on"));
        assert!(send("usb://ffff:ffff/none", &job, false).unwrap_err().contains("not connected"));
        assert!(native::no_access(None).contains("usermod -aG lp"));
        assert!(native::no_access(Some("ll-studio")).contains("snap connect ll-studio:raw-usb"));
    }

    #[test]
    fn lists_local_ports_without_crashing() {
        let _ = discover_local();
    }
}

#[cfg(test)]
#[test]
#[ignore]
fn show_local_printers() {
    for f in discover_local() {
        println!("{} | {} | {}", f.name, f.address, f.detail);
    }
}

#[cfg(all(test, feature = "desktop"))]
#[test]
#[ignore]
fn show_ble_and_ipp() {
    for f in super::ble::scan(6).unwrap_or_default() {
        println!("BLE {} | {} | {}", f.name, f.address, f.detail);
    }
    for f in super::ipp::discover(4) {
        println!("IPP {} | {} | {}", f.name, f.address, f.detail);
    }
}
