//! What a network label printer says about itself: Zebra printers answer `~HS` (host
//! status), TSPL printers `<ESC>!?` (one status byte). Asked in the background and kept for
//! 15 seconds, so the print panel never waits on the network.
use super::Language;
use std::io::{Read, Write};
use std::time::{Duration, Instant};

/// The printer's answer, in words.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    /// Problems that stop printing ("Out of paper", "Head open"…); empty when ready.
    pub problems: Vec<&'static str>,
    /// Paused (a press of the pause key, or a ^PP / pause command).
    pub paused: bool,
    /// Labels still to print in the current job (Zebra only).
    pub remaining: Option<u32>,
}

impl Status {
    pub fn ready(&self) -> bool {
        self.problems.is_empty() && !self.paused
    }
    /// One line for a chip: "Ready", "Out of paper", "Paused · 12 labels left"…
    pub fn text(&self) -> String {
        let mut parts: Vec<String> = self.problems.iter().map(|p| p.to_string()).collect();
        if self.paused {
            parts.push("Paused".into());
        }
        if parts.is_empty() {
            parts.push("Ready".into());
        }
        if let Some(n) = self.remaining.filter(|n| *n > 0) {
            parts.push(format!("{n} label{} left", if n == 1 { "" } else { "s" }));
        }
        parts.join(" · ")
    }
}

/// Reads a Zebra `~HS` answer: three STX…ETX strings of comma-separated flags.
pub fn parse_zpl(answer: &str) -> Result<Status, String> {
    let strings: Vec<Vec<&str>> = answer
        .split('\u{2}')
        .filter_map(|s| s.split('\u{3}').next())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.split(',').map(str::trim).collect())
        .collect();
    let (Some(one), Some(two)) = (strings.first(), strings.get(1)) else {
        return Err("The printer gave no status".into());
    };
    if one.len() < 12 || two.len() < 9 {
        return Err("The printer's status could not be read".into());
    }
    let on = |v: &str| v == "1";
    let mut problems = Vec::new();
    if on(one[1]) {
        problems.push("Out of paper");
    }
    if on(one[5]) {
        problems.push("Buffer full");
    }
    if on(one[9]) {
        problems.push("Memory error");
    }
    if on(one[10]) {
        problems.push("Head too cold");
    }
    if on(one[11]) {
        problems.push("Head too hot");
    }
    if on(two[2]) {
        problems.push("Head open");
    }
    // Ribbon out only matters when printing with a ribbon (thermal transfer).
    if on(two[3]) && on(two[4]) {
        problems.push("Out of ribbon");
    }
    Ok(Status { problems, paused: on(one[2]), remaining: two[8].parse().ok() })
}

/// Reads a TSPL `<ESC>!?` status byte.
pub fn parse_tspl(byte: u8) -> Status {
    const FLAGS: [(u8, &str); 6] = [
        (0x01, "Head open"),
        (0x02, "Paper jam"),
        (0x04, "Out of paper"),
        (0x08, "Out of ribbon"),
        (0x40, "Cover open"),
        (0x80, "Printer error"),
    ];
    Status {
        problems: FLAGS.iter().filter(|(bit, _)| byte & bit != 0).map(|(_, p)| *p).collect(),
        paused: byte & 0x10 != 0,
        remaining: None,
    }
}

/// Asks a network printer (`tcp://host[:port]`) now; blocks for up to about three seconds.
pub fn ask(address: &str, language: Language) -> Result<Status, String> {
    let rest = address.strip_prefix("tcp://").ok_or("Status is read from network printers only")?;
    let target = if rest.contains(':') { rest.to_string() } else { format!("{rest}:9100") };
    let addr = std::net::ToSocketAddrs::to_socket_addrs(&target)
        .map_err(|e| format!("{target}: {e}"))?
        .next()
        .ok_or("Printer address not found")?;
    let mut s = std::net::TcpStream::connect_timeout(&addr, Duration::from_secs(2))
        .map_err(|_| format!("No printer answered at {target}"))?;
    s.set_read_timeout(Some(Duration::from_millis(400))).map_err(|e| e.to_string())?;
    let query: &[u8] = match language {
        Language::Zpl => b"~HS\r\n",
        Language::Tspl => b"\x1b!?",
        _ => return Err("This printer's language has no status query".into()),
    };
    s.write_all(query).map_err(|e| e.to_string())?;
    let started = Instant::now();
    let mut answer = Vec::new();
    let mut buf = [0u8; 256];
    while started.elapsed() < Duration::from_secs(2) {
        match s.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => answer.extend_from_slice(&buf[..n]),
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {
                if !answer.is_empty() {
                    break;
                }
            }
            Err(e) => return Err(e.to_string()),
        }
        let done = match language {
            Language::Zpl => answer.iter().filter(|b| **b == 3).count() >= 3,
            _ => !answer.is_empty(),
        };
        if done {
            break;
        }
    }
    match language {
        Language::Zpl => parse_zpl(&String::from_utf8_lossy(&answer)),
        _ => answer.first().map(|b| parse_tspl(*b)).ok_or_else(|| "The printer gave no status".to_string()),
    }
}

struct Cached {
    result: Option<Result<Status, String>>,
    at: Instant,
    running: bool,
}

fn cache() -> &'static std::sync::Mutex<std::collections::HashMap<String, Cached>> {
    static C: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, Cached>>> = std::sync::OnceLock::new();
    C.get_or_init(Default::default)
}

/// The last answer from the printer (None while the first one is on its way); asks again in
/// the background when it is older than 15 seconds. Never blocks.
pub fn latest(address: &str, language: Language) -> Option<Result<Status, String>> {
    let key = format!("{address}|{language:?}");
    let mut map = cache().lock().unwrap_or_else(|e| e.into_inner());
    let stale = map.get(&key).is_none_or(|c| !c.running && c.at.elapsed() > Duration::from_secs(15));
    if stale {
        let result = map.get(&key).and_then(|c| c.result.clone());
        map.insert(key.clone(), Cached { result, at: Instant::now(), running: true });
        let addr = address.to_string();
        std::thread::spawn(move || {
            let answer = ask(&addr, language);
            let mut map = cache().lock().unwrap_or_else(|e| e.into_inner());
            map.insert(key, Cached { result: Some(answer), at: Instant::now(), running: false });
        });
    }
    map.get(&format!("{address}|{language:?}")).and_then(|c| c.result.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zebra_host_status_is_read() {
        let ready = "\u{2}030,0,0,1245,000,0,0,0,000,0,0,0\u{3}\r\n\u{2}001,0,0,0,1,2,6,0,00000000,1,000\u{3}\r\n\u{2}1234,0\u{3}\r\n";
        let s = parse_zpl(ready).unwrap();
        assert!(s.ready());
        assert_eq!(s.text(), "Ready");
        let trouble = "\u{2}030,1,1,1245,000,0,0,0,000,0,0,0\u{3}\r\n\u{2}001,0,1,1,1,2,6,0,00000012,1,000\u{3}\r\n\u{2}1234,0\u{3}\r\n";
        let s = parse_zpl(trouble).unwrap();
        assert_eq!(s.problems, vec!["Out of paper", "Head open", "Out of ribbon"]);
        assert_eq!(s.text(), "Out of paper · Head open · Out of ribbon · Paused · 12 labels left");
        assert!(parse_zpl("nonsense").is_err());
    }

    #[test]
    fn tspl_status_byte_is_read() {
        assert!(parse_tspl(0).ready());
        let s = parse_tspl(0x05 | 0x10);
        assert_eq!(s.problems, vec!["Head open", "Out of paper"]);
        assert!(s.paused);
    }
}
