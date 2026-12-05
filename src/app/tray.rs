//! Running in the background: an icon in the notification area (system tray). Closing
//! the window hides it there, so LL Studio keeps printing for the account's other devices
//! and keeps syncing; the icon's menu opens it again, turns sharing on or off, starts it
//! with Windows, or quits.
//!
//! Windows only for now; on other systems `Tray::new` returns None and closing quits.

/// What the tray menu asked for.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    Open,
    Share(bool),
    Startup(bool),
    /// Ask "keep running or quit?" each time the window closes.
    AskOnClose(bool),
    Quit,
}

#[cfg(windows)]
mod imp {
    use super::TrayEvent;
    use std::sync::{
        atomic::{AtomicIsize, Ordering},
        mpsc, Arc,
    };
    use tray_icon::{
        menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem},
        Icon, MouseButton, TrayIcon, TrayIconBuilder, TrayIconEvent,
    };

    #[allow(non_snake_case)]
    unsafe extern "system" {
        fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
        fn SetForegroundWindow(hwnd: isize) -> i32;
    }
    const SW_HIDE: i32 = 0;
    const SW_SHOW: i32 = 5;
    const SW_RESTORE: i32 = 9;

    /// The main window, shown and hidden with Win32 directly: egui stops drawing a hidden
    /// window, so the tray must be able to bring it back without it.
    pub struct Window(Arc<AtomicIsize>);

    impl Window {
        pub fn set(&self, hwnd: isize) {
            self.0.store(hwnd, Ordering::Relaxed);
        }
        pub fn hide(&self) {
            let h = self.0.load(Ordering::Relaxed);
            if h != 0 {
                unsafe { ShowWindow(h, SW_HIDE) };
            }
        }
    }

    fn show(hwnd: isize) {
        if hwnd != 0 {
            unsafe {
                ShowWindow(hwnd, SW_SHOW);
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
            }
        }
    }

    pub struct Tray {
        _icon: TrayIcon,
        share: CheckMenuItem,
        startup: CheckMenuItem,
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
            let startup =
                CheckMenuItem::new("Start with Windows", true, super::startup_enabled(), None);
            let ask = CheckMenuItem::new("Ask when closing the window", true, true, None);
            let quit = MenuItem::new("Quit LL Studio", true, None);
            let menu = Menu::new();
            menu.append_items(&[
                &open,
                &PredefinedMenuItem::separator(),
                &share,
                &startup,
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
                    startup.id().clone(),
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
                } else if e.id == ids.2 {
                    TrayEvent::Startup(true)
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
                    TrayEvent::Startup(_) => TrayEvent::Startup(self.startup.is_checked()),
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

        pub fn set_startup(&self, on: bool) {
            self.startup.set_checked(on);
        }

        pub fn set_ask_on_close(&self, on: bool) {
            if self.ask.is_checked() != on {
                self.ask.set_checked(on);
            }
        }

        pub fn set_tooltip(&self, text: &str) {
            let _ = self._icon.set_tooltip(Some(text));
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
    pub fn set_startup(&self, _: bool) {}
    pub fn set_ask_on_close(&self, _: bool) {}
    pub fn set_tooltip(&self, _: &str) {}
}

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "LL Studio";

/// Whether LL Studio starts (in the tray) when the user signs in to Windows.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn startup_enabled() -> bool {
    if !cfg!(windows) {
        return false;
    }
    hidden_command("reg", &["query", RUN_KEY, "/v", RUN_NAME]).is_ok_and(|o| o.status.success())
}

/// Starts LL Studio with Windows, hidden in the tray (`--background`), or stops that.
pub fn set_startup(on: bool) -> Result<(), String> {
    if !cfg!(windows) {
        return Err("Starting with the system is not available here yet".into());
    }
    let out = if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let value = format!("\"{}\" --background", exe.display());
        hidden_command(
            "reg",
            &[
                "add", RUN_KEY, "/v", RUN_NAME, "/t", "REG_SZ", "/d", &value, "/f",
            ],
        )
    } else {
        hidden_command("reg", &["delete", RUN_KEY, "/v", RUN_NAME, "/f"])
    }
    .map_err(|e| e.to_string())?;
    if out.status.success() || !on {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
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
