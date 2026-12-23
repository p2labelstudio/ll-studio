//! The date and time printed on labels. A run keeps the moment it started: its last label
//! carries the same date as its first, also past midnight, and copies are identical.
use chrono::{DateTime, Local};
use std::cell::Cell;

thread_local! {
    static STOPPED: Cell<Option<DateTime<Local>>> = const { Cell::new(None) };
}

pub type Moment = DateTime<Local>;

/// The moment labels show: the one set by [`stop_at`] on this thread, else now.
pub fn now() -> DateTime<Local> {
    STOPPED.get().unwrap_or_else(Local::now)
}

/// Keeps the clock at `moment` on this thread until the guard goes.
#[must_use]
pub fn stop_at(moment: DateTime<Local>) -> Stopped {
    Stopped(STOPPED.replace(Some(moment)))
}

pub struct Stopped(Option<DateTime<Local>>);

impl Drop for Stopped {
    fn drop(&mut self) {
        STOPPED.set(self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Calibration, Element, Kind, Project};
    use chrono::TimeZone;

    #[test]
    fn a_run_past_midnight_keeps_its_date() {
        let evening = Local.with_ymd_and_hms(2026, 12, 31, 23, 59, 59).unwrap();
        let render = || {
            let mut p = Project { width: 40., height: 20., ..Default::default() };
            p.elements = vec![
                Element::new(Kind::Time, "%d.%m.%Y %H:%M:%S", 1., 1., 38., 6.),
                Element::new(Kind::Text, "{{date+1d:%d.%m.%Y}} {{time:%H:%M:%S}}", 1., 10., 38., 6.),
            ];
            // Pages are drawn on several threads.
            crate::render::render_pages(&p, Calibration::default(), 203., &crate::render::load_font().unwrap(), false, &[0, 0, 0], &|_| {}).unwrap()
        };
        let stopped = {
            let _clock = stop_at(evening);
            assert_eq!(crate::data::resolve_template("{{date+1d:%d.%m.%Y}} {{time}}", None, 0).unwrap(), "01.01.2027 23:59");
            let first = render();
            std::thread::sleep(std::time::Duration::from_millis(1100));
            assert_eq!(first, render(), "a second later the labels are the same");
            first
        };
        assert_ne!(now(), evening, "the clock goes on after the run");
        assert_ne!(stopped, render());
    }
}
