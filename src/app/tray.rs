//! Running in the background: an icon in the notification area (system tray). Closing
//! the window hides it there, so LL Studio keeps printing for the account's other devices
//! and keeps syncing; the icon's menu opens it again, turns sharing on or off, starts it
//! with Windows, or quits.
//!
//! Windows only for now; on other systems `Tray::new` returns None and closing quits.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Startup {
    Off,
    Window,
    Tray,
}

impl Startup {
    #[cfg_attr(not(windows), allow(dead_code))]
    const MODES: [Self; 3] = [Self::Off, Self::Window, Self::Tray];

    #[cfg_attr(not(windows), allow(dead_code))]
    fn from_command(command: &str) -> Self {
        if command.split_whitespace().any(|s| s == "--background") {
            Self::Tray
        } else if command.trim().is_empty() {
            Self::Off
        } else {
            Self::Window
        }
    }

    fn command(self, exe: &std::path::Path) -> Option<String> {
        let arg = match self {
            Self::Off => return None,
            Self::Window => "",
            Self::Tray => " --background",
        };
        Some(format!("\"{}\"{arg}", exe.display()))
    }
}

/// What the tray menu asked for.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    Open,
    Share(bool),
    Startup(Startup),
    /// Ask "keep running or quit?" each time the window closes.
    AskOnClose(bool),
    Quit,
}

#[cfg(windows)]
mod imp {
    use super::{Startup, TrayEvent};
    use std::sync::{
        atomic::{AtomicIsize, Ordering},
        mpsc, Arc,
    };
    use tray_icon::{
        menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu},
        Icon, MouseButton, TrayIcon, TrayIconBuilder, TrayIconEvent,
    };

    #[allow(non_snake_case)]
    unsafe extern "system" {
        fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
        fn IsWindowVisible(hwnd: isize) -> i32;
        fn IsIconic(hwnd: isize) -> i32;
        fn GetWindowLongW(hwnd: isize, index: i32) -> i32;
        fn SetWindowLongW(hwnd: isize, index: i32, value: i32) -> i32;
        fn SetForegroundWindow(hwnd: isize) -> i32;
    }
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(hwnd: isize, attribute: u32, value: &i32, size: u32) -> i32;
    }
    const DWMWA_CLOAK: u32 = 13;
    const GWL_EXSTYLE: i32 = -20;
    const WS_EX_TOOLWINDOW: i32 = 0x80;
    const WS_EX_APPWINDOW: i32 = 0x40000;
    const SW_HIDE: i32 = 0;
    const SW_SHOWMINNOACTIVE: i32 = 7;
    const SW_RESTORE: i32 = 9;

    /// The main window can be restored directly from the tray's Win32 callbacks.
    pub struct Window(Arc<AtomicIsize>);

    impl Window {
        pub fn set(&self, hwnd: isize) {
            self.0.store(hwnd, Ordering::Relaxed);
        }
        /// Brings the window back from any thread.
        pub fn shower(&self) -> impl Fn() + Send + Sync + 'static {
            let window = self.0.clone();
            move || show(window.load(Ordering::Relaxed))
        }
        pub fn hidden(&self) -> bool {
            let h = self.0.load(Ordering::Relaxed);
            h != 0 && unsafe { IsWindowVisible(h) == 0 || IsIconic(h) != 0 }
        }
        pub fn hide(&self) {
            let h = self.0.load(Ordering::Relaxed);
            if h == 0 {
                return;
            }
            // A permanently SW_HIDE'd HWND cannot receive the WM_PAINT that
            // lets eframe leave ControlFlow::Poll. Keep an iconic, no-taskbar
            // window so the loop sleeps between actual events. Cloak the small
            // minimized tool window too on Windows versions that support it.
            unsafe {
                let style = GetWindowLongW(h, GWL_EXSTYLE);
                ShowWindow(h, SW_HIDE);
                SetWindowLongW(h, GWL_EXSTYLE, (style | WS_EX_TOOLWINDOW) & !WS_EX_APPWINDOW);
                DwmSetWindowAttribute(h, DWMWA_CLOAK, &1, 4);
                ShowWindow(h, SW_SHOWMINNOACTIVE);
            }
        }
    }

    fn show(hwnd: isize) {
        if hwnd != 0 {
            unsafe {
                let style = GetWindowLongW(hwnd, GWL_EXSTYLE);
                let in_tray = style & WS_EX_TOOLWINDOW != 0;
                // Restoring a window that is on screen would take it out of full size.
                if in_tray || IsIconic(hwnd) != 0 || IsWindowVisible(hwnd) == 0 {
                    if in_tray {
                        ShowWindow(hwnd, SW_HIDE);
                        SetWindowLongW(hwnd, GWL_EXSTYLE, (style & !WS_EX_TOOLWINDOW) | WS_EX_APPWINDOW);
                    }
                    DwmSetWindowAttribute(hwnd, DWMWA_CLOAK, &0, 4);
                    ShowWindow(hwnd, SW_RESTORE);
                }
                SetForegroundWindow(hwnd);
            }
        }
    }

    pub struct Tray {
        _icon: TrayIcon,
        share: CheckMenuItem,
        startup: [CheckMenuItem; 3],
        tooltip: std::cell::Cell<&'static str>,
        ask: CheckMenuItem,
        rx: mpsc::Receiver<TrayEvent>,
        pub window: Window,
    }

    impl Tray {
        pub fn new(ctx: &eframe::egui::Context, sharing: bool) -> Option<Self> {
            let image = image::load_from_memory(include_bytes!("../../assets/app-icon.png"))
                .ok()?
                .to_rgba8();
            let image =
                image::imageops::resize(&image, 32, 32, image::imageops::FilterType::Lanczos3);
            let icon = Icon::from_rgba(image.into_raw(), 32, 32).ok()?;
            let open = MenuItem::new("Open LL Studio", true, None);
            let share = CheckMenuItem::new("Print for my other devices", true, sharing, None);
            let start_menu = Submenu::new("Start with Windows", true);
            let selected = super::startup_mode();
            let startup = Startup::MODES.map(|mode| {
                let label = match mode {
                    Startup::Off => "Off",
                    Startup::Window => "Open window",
                    Startup::Tray => "Minimized to tray",
                };
                CheckMenuItem::new(label, true, selected == mode, None)
            });
            for item in &startup {
                start_menu.append(item).ok()?;
            }
            let ask = CheckMenuItem::new("Ask when closing the window", true, true, None);
            let quit = MenuItem::new("Quit LL Studio", true, None);
            let menu = Menu::new();
            menu.append_items(&[
                &open,
                &PredefinedMenuItem::separator(),
                &share,
                &start_menu,
                &ask,
                &PredefinedMenuItem::separator(),
                &quit,
            ])
            .ok()?;
            let tray = TrayIconBuilder::new()
                .with_icon(icon)
                .with_tooltip("LL Studio")
                .with_menu(Box::new(menu))
                .with_menu_on_left_click(false)
                .build()
                .ok()?;
            let hwnd = Arc::new(AtomicIsize::new(0));
            let (tx, rx) = mpsc::channel();
            // Menu and icon events arrive on the UI thread's message loop; the window is
            // shown straight away (a hidden window draws no frames to handle it in).
            let (ids, h, c, t) = (
                (
                    open.id().clone(),
                    share.id().clone(),
                    startup.each_ref().map(|item| item.id().clone()),
                    quit.id().clone(),
                    ask.id().clone(),
                ),
                hwnd.clone(),
                ctx.clone(),
                tx.clone(),
            );
            // The checkmarks are read on the UI thread (menu items cannot cross threads).
            MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
                let event = if e.id == ids.0 {
                    show(h.load(Ordering::Relaxed));
                    TrayEvent::Open
                } else if e.id == ids.1 {
                    TrayEvent::Share(true)
                } else if let Some(i) = ids.2.iter().position(|id| e.id == *id) {
                    TrayEvent::Startup(Startup::MODES[i])
                } else if e.id == ids.4 {
                    TrayEvent::AskOnClose(true)
                } else if e.id == ids.3 {
                    show(h.load(Ordering::Relaxed));
                    TrayEvent::Quit
                } else {
                    return;
                };
                let _ = t.send(event);
                c.request_repaint();
            }));
            let (h, c) = (hwnd.clone(), ctx.clone());
            TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
                if let TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                }
                | TrayIconEvent::Click {
                    button: MouseButton::Left,
                    ..
                } = e
                {
                    show(h.load(Ordering::Relaxed));
                    let _ = tx.send(TrayEvent::Open);
                    c.request_repaint();
                }
            }));
            Some(Self {
                _icon: tray,
                share,
                startup,
                tooltip: std::cell::Cell::new("LL Studio"),
                ask,
                rx,
                window: Window(hwnd),
            })
        }

        pub fn events(&self) -> Vec<TrayEvent> {
            self.rx
                .try_iter()
                .map(|e| match e {
                    TrayEvent::Share(_) => TrayEvent::Share(self.share.is_checked()),
                    TrayEvent::AskOnClose(_) => TrayEvent::AskOnClose(self.ask.is_checked()),
                    other => other,
                })
                .collect()
        }

        pub fn set_sharing(&self, on: bool) {
            if self.share.is_checked() != on {
                self.share.set_checked(on);
            }
        }

        pub fn set_startup(&self, selected: Startup) {
            for (item, mode) in self.startup.iter().zip(Startup::MODES) {
                item.set_checked(mode == selected);
            }
        }

        pub fn set_ask_on_close(&self, on: bool) {
            if self.ask.is_checked() != on {
                self.ask.set_checked(on);
            }
        }

        pub fn set_tooltip(&self, text: &'static str) {
            // Avoid a synchronous Shell_NotifyIcon round-trip on every frame.
            if self.tooltip.get() != text && self._icon.set_tooltip(Some(text)).is_ok() {
                self.tooltip.set(text);
            }
        }
    }
}

#[cfg(windows)]
pub use imp::Tray;

/// Stand-in where there is no tray yet: closing the window quits.
#[cfg(not(windows))]
pub struct Tray {
    pub window: NoWindow,
}
#[cfg(not(windows))]
pub struct NoWindow;
#[cfg(not(windows))]
impl NoWindow {
    pub fn shower(&self) -> impl Fn() + Send + Sync + 'static { || {} }
    pub fn hidden(&self) -> bool { false }
    pub fn set(&self, _: isize) {}
    pub fn hide(&self) {}
}
#[cfg(not(windows))]
impl Tray {
    pub fn new(_: &eframe::egui::Context, _: bool) -> Option<Self> {
        None
    }
    pub fn events(&self) -> Vec<TrayEvent> {
        Vec::new()
    }
    pub fn set_sharing(&self, _: bool) {}
    pub fn set_startup(&self, _: Startup) {}
    pub fn set_ask_on_close(&self, _: bool) {}
    pub fn set_tooltip(&self, _: &str) {}
}

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "LL Studio";

/// Read straight from the registry: this runs while the app starts, and a console tool
/// would hold up the window.
#[cfg(windows)]
pub fn startup_mode() -> Startup {
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(key: isize, sub: *const u16, name: *const u16, flags: u32, kind: *mut u32, data: *mut u16, bytes: *mut u32) -> i32;
    }
    const CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
    const TEXT: u32 = 2;
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (key, name) = (wide(RUN_KEY.trim_start_matches(r"HKCU\")), wide(RUN_NAME));
    let mut text = [0u16; 1024];
    let mut bytes = std::mem::size_of_val(&text) as u32;
    let found = unsafe { RegGetValueW(CURRENT_USER, key.as_ptr(), name.as_ptr(), TEXT, std::ptr::null_mut(), text.as_mut_ptr(), &mut bytes) } == 0;
    if !found {
        return Startup::Off;
    }
    let end = text.iter().position(|c| *c == 0).unwrap_or(text.len());
    Startup::from_command(&String::from_utf16_lossy(&text[..end]))
}

#[cfg(not(windows))]
pub fn startup_mode() -> Startup {
    Startup::Off
}

pub fn set_startup(mode: Startup) -> Result<(), String> {
    if !cfg!(windows) {
        return Err("Starting with the system is not available here yet".into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let out = if let Some(value) = mode.command(&exe) {
        hidden_command("reg", &["add", RUN_KEY, "/v", RUN_NAME, "/t", "REG_SZ", "/d", &value, "/f"])
    } else {
        if startup_mode() == Startup::Off {
            return Ok(());
        }
        hidden_command("reg", &["delete", RUN_KEY, "/v", RUN_NAME, "/f"])
    }.map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

#[test]
fn windows_startup_modes_round_trip_without_changing_the_registry() {
    let exe = std::path::Path::new(r"C:\Program Files\LL Studio.exe");
    assert_eq!(Startup::Tray.command(exe).unwrap(), r#""C:\Program Files\LL Studio.exe" --background"#);
    for mode in Startup::MODES {
        let value = mode.command(exe).unwrap_or_default();
        assert_eq!(Startup::from_command(&value), mode);
    }
    assert_eq!(Startup::from_command("LL Studio    REG_SZ    \"LL Studio.exe\" --background\r\n"), Startup::Tray);
}

/// Runs a console tool without flashing a console window.
fn hidden_command(program: &str, args: &[&str]) -> std::io::Result<std::process::Output> {
    let mut command = std::process::Command::new(program);
    command.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command.output()
}
