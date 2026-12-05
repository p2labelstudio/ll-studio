//! Windows spooler access: printer discovery with driver/port/status, RAW job submission
//! for printer command languages, and job progress tracking.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct PrinterInfo {
    pub name: String,
    pub driver: String,
    pub port: String,
    pub status: u32,
    pub jobs: u32,
    pub is_default: bool,
}

/// Human-readable printer status from `PRINTER_STATUS_*` flags; `None` when ready.
pub fn status_text(status: u32) -> Option<&'static str> {
    const FLAGS: &[(u32, &str)] = &[
        (0x0000_0080, "Offline"),
        (0x0000_0010, "Out of paper"),
        (0x0000_0008, "Paper jam"),
        (0x0040_0000, "Door open"),
        (0x0010_0000, "Needs attention"),
        (0x0000_0002, "Error"),
        (0x0000_0001, "Paused"),
        (0x0000_1000, "Not available"),
        (0x0002_0000, "Out of toner/ribbon"),
        (0x0000_0400, "Printing"),
        (0x0000_0200, "Busy"),
    ];
    FLAGS.iter().find(|(f, _)| status & f != 0).map(|(_, t)| *t)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobState {
    Queued,
    Printing,
    Done,
    Failed(&'static str),
}

#[cfg(windows)]
mod native {
    use super::*;
    use std::{ffi::c_void, ptr};
    type Handle = *mut c_void;

    #[repr(C)]
    struct PrinterInfo2 {
        server: *const u16,
        name: *const u16,
        share: *const u16,
        port: *const u16,
        driver: *const u16,
        comment: *const u16,
        location: *const u16,
        devmode: *const c_void,
        sep_file: *const u16,
        processor: *const u16,
        datatype: *const u16,
        parameters: *const u16,
        security: *const c_void,
        attributes: u32,
        priority: u32,
        default_priority: u32,
        start_time: u32,
        until_time: u32,
        status: u32,
        jobs: u32,
        average_ppm: u32,
    }
    #[repr(C)]
    struct DocInfo1 {
        name: *const u16,
        output: *const u16,
        datatype: *const u16,
    }
    #[repr(C)]
    struct SystemTime([u16; 8]);
    #[repr(C)]
    struct JobInfo1 {
        id: u32,
        printer: *const u16,
        machine: *const u16,
        user: *const u16,
        document: *const u16,
        datatype: *const u16,
        status_text: *const u16,
        status: u32,
        priority: u32,
        position: u32,
        total_pages: u32,
        pages_printed: u32,
        submitted: SystemTime,
    }
    #[link(name = "winspool")]
    unsafe extern "system" {
        fn EnumPrintersW(
            flags: u32,
            name: *const u16,
            level: u32,
            buffer: *mut u8,
            size: u32,
            needed: *mut u32,
            count: *mut u32,
        ) -> i32;
        fn OpenPrinterW(name: *const u16, handle: *mut Handle, defaults: *const c_void) -> i32;
        fn ClosePrinter(handle: Handle) -> i32;
        fn StartDocPrinterW(handle: Handle, level: u32, info: *const DocInfo1) -> u32;
        fn StartPagePrinter(handle: Handle) -> i32;
        fn WritePrinter(handle: Handle, buf: *const c_void, len: u32, written: *mut u32) -> i32;
        fn EndPagePrinter(handle: Handle) -> i32;
        fn EndDocPrinter(handle: Handle) -> i32;
        fn GetJobW(
            handle: Handle,
            job: u32,
            level: u32,
            buf: *mut u8,
            size: u32,
            needed: *mut u32,
        ) -> i32;
        fn GetDefaultPrinterW(buf: *mut u16, size: *mut u32) -> i32;
    }
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }
    unsafe fn from_wide(p: *const u16) -> String {
        if p.is_null() {
            return String::new();
        }
        let mut n = 0;
        while unsafe { *p.add(n) } != 0 {
            n += 1;
        }
        String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, n) })
    }
    fn error(context: &str) -> String {
        format!("{context}: {}", std::io::Error::last_os_error())
    }
    struct Printer(Handle);
    impl Drop for Printer {
        fn drop(&mut self) {
            unsafe { ClosePrinter(self.0) };
        }
    }
    fn open(name: &str) -> Result<Printer, String> {
        if name.is_empty() || name.contains('\0') {
            return Err("Select a printer".into());
        }
        let wname = wide(name);
        let mut handle = ptr::null_mut();
        if unsafe { OpenPrinterW(wname.as_ptr(), &mut handle, ptr::null()) } == 0 {
            return Err(error(&format!("Open printer {name}")));
        }
        Ok(Printer(handle))
    }

    fn default_printer() -> String {
        let mut size = 0u32;
        unsafe { GetDefaultPrinterW(ptr::null_mut(), &mut size) };
        if size == 0 {
            return String::new();
        }
        let mut buf = vec![0u16; size as usize];
        if unsafe { GetDefaultPrinterW(buf.as_mut_ptr(), &mut size) } == 0 {
            return String::new();
        }
        unsafe { from_wide(buf.as_ptr()) }
    }

    pub fn printers() -> Result<Vec<PrinterInfo>, String> {
        // Local and connected (network) printers.
        let flags = 0x2 | 0x4;
        let (mut needed, mut count) = (0, 0);
        unsafe {
            EnumPrintersW(
                flags,
                ptr::null(),
                2,
                ptr::null_mut(),
                0,
                &mut needed,
                &mut count,
            )
        };
        if needed == 0 {
            return Ok(Vec::new());
        }
        let mut storage = vec![0usize; (needed as usize).div_ceil(std::mem::size_of::<usize>())];
        if unsafe {
            EnumPrintersW(
                flags,
                ptr::null(),
                2,
                storage.as_mut_ptr().cast(),
                needed,
                &mut needed,
                &mut count,
            )
        } == 0
        {
            return Err(error("Discover printers"));
        }
        let records = unsafe {
            std::slice::from_raw_parts(storage.as_ptr().cast::<PrinterInfo2>(), count as usize)
        };
        let default = default_printer();
        let mut out: Vec<PrinterInfo> = records
            .iter()
            .map(|r| unsafe {
                let name = from_wide(r.name);
                PrinterInfo {
                    is_default: name == default,
                    name,
                    driver: from_wide(r.driver),
                    port: from_wide(r.port),
                    status: r.status,
                    jobs: r.jobs,
                }
            })
            .collect();
        out.sort_by_key(|a| a.name.to_lowercase());
        out.dedup_by(|a, b| a.name == b.name);
        Ok(out)
    }

    /// Sends a ready-made printer-language job. Returns the spooler job id.
    pub fn write_raw(printer: &str, document: &str, bytes: &[u8]) -> Result<u32, String> {
        let handle = open(printer)?;
        let name = wide(document);
        let datatype = wide("RAW");
        let info = DocInfo1 {
            name: name.as_ptr(),
            output: ptr::null(),
            datatype: datatype.as_ptr(),
        };
        let job = unsafe { StartDocPrinterW(handle.0, 1, &info) };
        if job == 0 {
            return Err(error("Start print job"));
        }
        let result = (|| {
            if unsafe { StartPagePrinter(handle.0) } == 0 {
                return Err(error("Start page"));
            }
            for chunk in bytes.chunks(64 * 1024) {
                let mut written = 0u32;
                if unsafe {
                    WritePrinter(
                        handle.0,
                        chunk.as_ptr().cast(),
                        chunk.len() as u32,
                        &mut written,
                    )
                } == 0
                    || written as usize != chunk.len()
                {
                    return Err(error("Send data to printer"));
                }
            }
            if unsafe { EndPagePrinter(handle.0) } == 0 {
                return Err(error("Finish page"));
            }
            Ok(())
        })();
        if unsafe { EndDocPrinter(handle.0) } == 0 && result.is_ok() {
            return Err(error("Finish print job"));
        }
        result.map(|_| job)
    }

    pub fn job_state(printer: &str, job: u32) -> Result<JobState, String> {
        let handle = open(printer)?;
        let mut needed = 0;
        unsafe { GetJobW(handle.0, job, 1, ptr::null_mut(), 0, &mut needed) };
        if needed == 0 {
            // The job left the queue: the spooler handed it to the printer.
            return Ok(JobState::Done);
        }
        let mut storage = vec![0usize; (needed as usize).div_ceil(std::mem::size_of::<usize>())];
        if unsafe {
            GetJobW(
                handle.0,
                job,
                1,
                storage.as_mut_ptr().cast(),
                needed,
                &mut needed,
            )
        } == 0
        {
            return Ok(JobState::Done);
        }
        let info = unsafe { &*storage.as_ptr().cast::<JobInfo1>() };
        let s = info.status;
        Ok(if s & 0x40 != 0 {
            JobState::Failed("Printer is out of paper")
        } else if s & 0x20 != 0 {
            JobState::Failed("Printer is offline")
        } else if s & 0x400 != 0 {
            JobState::Failed("Printer needs attention")
        } else if s & 0x2 != 0 {
            JobState::Failed("Printer reported an error")
        } else if s & 0x100 != 0 {
            JobState::Failed("Job was deleted")
        } else if s & 0x80 != 0 {
            JobState::Done
        } else if s & 0x10 != 0 {
            JobState::Printing
        } else {
            JobState::Queued
        })
    }
}

#[cfg(windows)]
pub use native::{job_state, printers, write_raw};

#[cfg(not(windows))]
pub fn printers() -> Result<Vec<PrinterInfo>, String> {
    Ok(Vec::new())
}
#[cfg(not(windows))]
pub fn write_raw(_: &str, _: &str, _: &[u8]) -> Result<u32, String> {
    Err("Printing requires Windows".into())
}
#[cfg(not(windows))]
pub fn job_state(_: &str, _: u32) -> Result<JobState, String> {
    Ok(JobState::Done)
}

/// Waits until a job leaves the queue or fails, up to `timeout`.
pub fn wait_for_job(printer: &str, job: u32, timeout: std::time::Duration) -> JobState {
    // Direct printers (no Windows queue) report job 0 once everything was sent.
    if job == 0 {
        return JobState::Done;
    }
    let start = std::time::Instant::now();
    let mut last = JobState::Queued;
    while start.elapsed() < timeout {
        match job_state(printer, job) {
            Ok(JobState::Done) => return JobState::Done,
            Ok(JobState::Failed(why)) => return JobState::Failed(why),
            Ok(state) => last = state,
            Err(_) => return last,
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    last
}

#[cfg(test)]
mod tests {
    #[test]
    fn status_flags_are_described() {
        assert_eq!(super::status_text(0), None);
        assert_eq!(super::status_text(0x80), Some("Offline"));
        assert_eq!(super::status_text(0x10 | 0x80), Some("Offline"));
    }
    #[test]
    fn discovery_lists_printers_with_drivers() {
        // Read-only: enumerating printers never submits a job.
        let printers = super::printers().unwrap();
        assert!(printers.iter().all(|p| !p.name.is_empty()));
    }
}
