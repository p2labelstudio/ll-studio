//! One LL Studio at a time. Two copies would write over each other's drafts, settings and
//! labels. A copy started while one is running hands it the label to open, brings its window
//! to the front and ends.
//!
//! The running copy holds a lock on a file in its data folder (the system frees it when the
//! app ends, also after a crash) and listens on this computer only; the address and a secret
//! are in a file next to it, which only this person can read.
use std::{
    fs::{File, TryLockError},
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};

/// What a copy started later asks the running one to do.
#[derive(Debug, PartialEq)]
pub enum Request {
    /// Come to the front, and open this file when one is named.
    Show(Option<PathBuf>),
}

/// Held while the app runs.
pub struct Running {
    _lock: Option<File>,
    pub requests: mpsc::Receiver<Request>,
    waker: std::sync::Arc<std::sync::OnceLock<Box<dyn Fn() + Send + Sync>>>,
    closing: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl Running {
    /// The app is about to end: a copy started from now on (by an update, or by hand) gets no
    /// answer, waits until this one is gone, and then runs itself.
    pub fn close(&self) {
        self.closing.store(true, std::sync::atomic::Ordering::Release);
    }

    /// `wake` runs on another thread whenever a request has arrived.
    pub fn on_request(&self, wake: impl Fn() + Send + Sync + 'static) {
        let _ = self.waker.set(Box::new(wake));
    }
}

pub enum Start {
    /// This is the only copy.
    First(Running),
    /// Another copy runs and has taken over.
    HandedOver,
    /// Another copy runs but does not answer: it hangs, or is the other edition.
    Blocked(String),
}

/// A copy that is closing, or being replaced by an update, gets this long.
const PATIENCE: Duration = Duration::from_secs(12);

/// Makes this the only copy that uses `folder`, or hands over to the one that does. In the
/// `background` (started with Windows) the running copy is left alone.
pub fn start(folder: &Path, edition: &'static str, open: Option<&Path>, background: bool) -> Start {
    start_within(folder, edition, open, background, PATIENCE)
}

fn start_within(folder: &Path, edition: &'static str, open: Option<&Path>, background: bool, patience: Duration) -> Start {
    let _ = std::fs::create_dir_all(folder);
    // Without a writable folder nothing can be shared or spoiled either: just run.
    let Ok(lock) = File::options().create(true).truncate(false).write(true).open(folder.join("running.lock")) else {
        return Start::First(serve(None, folder, edition));
    };
    let until = Instant::now() + patience;
    loop {
        match lock.try_lock() {
            Ok(()) => return Start::First(serve(Some(lock), folder, edition)),
            Err(TryLockError::WouldBlock) => {}
            // A disk that knows no locks (some network drives): better two copies than none.
            Err(TryLockError::Error(_)) => return Start::First(serve(None, folder, edition)),
        }
        if background {
            return Start::HandedOver;
        }
        match hand_over(folder, open) {
            Some(theirs) if theirs == edition => return Start::HandedOver,
            Some(_) => return Start::Blocked("The other edition of LL Studio is open. Close it first; both use the same labels and settings.".into()),
            None if Instant::now() > until => {
                return Start::Blocked("LL Studio is already open but does not answer. Close it, or end it in the task manager, then start it again.".into());
            }
            None => std::thread::sleep(Duration::from_millis(250)),
        }
    }
}

fn address_file(folder: &Path) -> PathBuf {
    folder.join("running.txt")
}

/// Writes a file only this person can read. On Windows the profile folder sees to that.
fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    let _ = std::fs::remove_file(path);
    let mut options = File::options();
    options.create_new(true).write(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(text.as_bytes())
}

/// Listens for copies started later. When that is not possible they wait and then say so.
fn serve(lock: Option<File>, folder: &Path, edition: &'static str) -> Running {
    let (tx, requests) = mpsc::channel();
    let waker: std::sync::Arc<std::sync::OnceLock<Box<dyn Fn() + Send + Sync>>> = Default::default();
    let closing: std::sync::Arc<std::sync::atomic::AtomicBool> = Default::default();
    let running = Running { _lock: lock, requests, waker: waker.clone(), closing: closing.clone() };
    let mut secret = [0u8; 16];
    if running._lock.is_none() || getrandom::getrandom(&mut secret).is_err() {
        return running;
    }
    let secret: String = secret.iter().map(|b| format!("{b:02x}")).collect();
    let Ok(listener) = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)) else { return running };
    let Ok(at) = listener.local_addr() else { return running };
    if write_private(&address_file(folder), &format!("{} {secret} {}", at.port(), std::process::id())).is_err() {
        return running;
    }
    std::thread::spawn(move || {
        for caller in listener.incoming().flatten() {
            if closing.load(std::sync::atomic::Ordering::Acquire) {
                return;
            }
            if let Some(request) = answer(caller, &secret, edition) {
                if tx.send(request).is_err() {
                    return;
                }
                if let Some(wake) = waker.get() {
                    wake();
                }
            }
        }
    });
    running
}

/// Reads one request: the secret, then the file to open (or nothing).
fn answer(mut caller: TcpStream, secret: &str, edition: &str) -> Option<Request> {
    caller.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    let mut lines = BufReader::new(caller.try_clone().ok()?.take(64 * 1024)).lines();
    if lines.next()?.ok()? != secret {
        return None;
    }
    let path = lines.next()?.ok()?;
    writeln!(caller, "{edition}").ok()?;
    Some(Request::Show((!path.is_empty()).then(|| PathBuf::from(path))))
}

/// Asks the running copy to take over; its edition, or None when it does not answer.
fn hand_over(folder: &Path, open: Option<&Path>) -> Option<String> {
    let text = std::fs::read_to_string(address_file(folder)).ok()?;
    let mut parts = text.split_whitespace();
    let (port, secret, pid) = (parts.next()?.parse().ok()?, parts.next()?, parts.next()?.parse().ok()?);
    let mut to = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), Duration::from_millis(500)).ok()?;
    to.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    allow_front(pid);
    // The running copy may have been started in another folder.
    let open = open.map(|p| std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf()));
    let open = open.map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    write!(to, "{secret}\n{open}\n").ok()?;
    let mut edition = String::new();
    BufReader::new(to).read_line(&mut edition).ok()?;
    let edition = edition.trim();
    (!edition.is_empty()).then(|| edition.to_string())
}

/// Windows lets a program come to the front only when the one in front allows it: that is
/// this copy, which the person has just started.
#[cfg(windows)]
fn allow_front(pid: u32) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn AllowSetForegroundWindow(pid: u32) -> i32;
    }
    unsafe { AllowSetForegroundWindow(pid) };
}

#[cfg(not(windows))]
fn allow_front(_: u32) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ll-instance-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn first(start: Start) -> Running {
        match start {
            Start::First(running) => running,
            Start::HandedOver => panic!("handed over"),
            Start::Blocked(why) => panic!("{why}"),
        }
    }

    #[test]
    fn a_second_copy_hands_its_file_to_the_first() {
        let dir = folder("two");
        let running = first(start(&dir, "community", None, false));
        let (woke, wakes) = mpsc::channel();
        running.on_request(move || woke.send(()).unwrap());
        assert!(matches!(start(&dir, "community", Some(Path::new("Käse & Brot.lsp")), false), Start::HandedOver));
        wakes.recv_timeout(Duration::from_secs(5)).unwrap();
        let Request::Show(Some(path)) = running.requests.try_recv().unwrap() else { panic!("a file was named") };
        assert!(path.is_absolute() && path.ends_with("Käse & Brot.lsp"), "{}", path.display());
        assert!(matches!(start(&dir, "community", None, false), Start::HandedOver));
        wakes.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(running.requests.try_recv().unwrap(), Request::Show(None));
        // Started with Windows while it is open: nothing pops up.
        assert!(matches!(start(&dir, "community", None, true), Start::HandedOver));
        assert!(running.requests.try_recv().is_err());
        assert!(matches!(start(&dir, "official", None, false), Start::Blocked(why) if why.contains("other edition")));
        // Closed: the next one is the only copy again.
        drop(running);
        first(start(&dir, "community", None, false));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_copy_that_hangs_is_named_and_a_closing_one_is_waited_for() {
        let dir = folder("hang");
        std::fs::create_dir_all(&dir).unwrap();
        let held = File::create(dir.join("running.lock")).unwrap();
        held.lock().unwrap();
        assert!(matches!(start_within(&dir, "community", None, false, Duration::from_millis(300)), Start::Blocked(_)));
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(600));
            drop(held);
        });
        first(start_within(&dir, "community", None, false, Duration::from_secs(10)));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// An update starts the new version while the old one still winds down.
    #[test]
    fn a_closing_copy_takes_nothing_over() {
        let dir = folder("closing");
        let running = first(start(&dir, "community", None, false));
        running.close();
        let (tx, rx) = mpsc::channel();
        let there = dir.clone();
        std::thread::spawn(move || tx.send(matches!(start(&there, "community", None, false), Start::First(_))));
        assert!(rx.recv_timeout(Duration::from_secs(3)).is_err(), "it waits while the old copy is there");
        assert!(running.requests.try_recv().is_err());
        drop(running);
        assert!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), "then it runs itself");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn strangers_get_no_answer() {
        let dir = folder("secret");
        let running = first(start(&dir, "community", None, false));
        let text = std::fs::read_to_string(address_file(&dir)).unwrap();
        let port: u16 = text.split(' ').next().unwrap().parse().unwrap();
        let mut stranger = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        stranger.write_all(b"guess\nC:\\evil.lsp\n").unwrap();
        let mut reply = String::new();
        let _ = stranger.read_to_string(&mut reply);
        assert!(reply.is_empty() && running.requests.try_recv().is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}
