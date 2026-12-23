//! How often the window is drawn. Waiting for the screen's own signal after each frame
//! (vsync) stops the whole app when no screen is on: a laptop with its lid closed, a PC
//! without a monitor used from afar, on Linux also a window on another workspace. So the app
//! never waits for that signal and keeps to the screen's rhythm by the clock.
use std::time::{Duration, Instant};

/// Asked again now and then: the window may have moved to another screen.
const ASK_EVERY: Duration = Duration::from_secs(20);

#[derive(Default)]
pub struct Pace {
    last: Option<Instant>,
    frame: Duration,
    asked: Option<Instant>,
}

/// The time one picture stays on a screen that shows `hertz` of them a second. Zero and one
/// mean "the default" to Windows; without a screen it is anything.
fn frame_time(hertz: u32) -> Duration {
    let hertz = if hertz < 24 { 60 } else { hertz.min(165) };
    // A little less than the screen takes, so no picture is missed.
    Duration::from_secs_f64(0.97 / f64::from(hertz))
}

impl Pace {
    /// Call when a frame begins: waits when the one before began only just now. An app that
    /// draws nothing new is not touched; after a pause there is no wait at all.
    pub fn frame(&mut self) {
        if self.asked.is_none_or(|at| at.elapsed() > ASK_EVERY) {
            self.asked = Some(Instant::now());
            self.frame = frame_time(screen_hertz());
        }
        if let Some(left) = self.last.and_then(|last| self.frame.checked_sub(last.elapsed())) {
            std::thread::sleep(left);
        }
        self.last = Some(Instant::now());
    }
}

#[cfg(windows)]
fn screen_hertz() -> u32 {
    use std::{ffi::c_void, ptr::null_mut};
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetDC(window: *mut c_void) -> *mut c_void;
        fn ReleaseDC(window: *mut c_void, dc: *mut c_void) -> i32;
    }
    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn GetDeviceCaps(dc: *mut c_void, index: i32) -> i32;
    }
    const VREFRESH: i32 = 116;
    unsafe {
        let dc = GetDC(null_mut());
        if dc.is_null() {
            return 0;
        }
        let hertz = GetDeviceCaps(dc, VREFRESH);
        ReleaseDC(null_mut(), dc);
        hertz.max(0) as u32
    }
}

#[cfg(not(windows))]
fn screen_hertz() -> u32 {
    60
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_keep_the_rhythm_of_the_screen_and_never_wait_after_a_pause() {
        assert!(frame_time(0) == frame_time(60) && frame_time(1) == frame_time(60));
        assert!(frame_time(144) < frame_time(60) && frame_time(500) == frame_time(165));
        let mut pace = Pace { frame: Duration::from_millis(20), asked: Some(Instant::now()), ..Default::default() };
        let began = Instant::now();
        for _ in 0..6 {
            pace.frame();
        }
        assert!(began.elapsed() >= Duration::from_millis(98), "five waits: {:?}", began.elapsed());
        std::thread::sleep(Duration::from_millis(30));
        let began = Instant::now();
        pace.frame();
        assert!(began.elapsed() < Duration::from_millis(15));
    }
}
