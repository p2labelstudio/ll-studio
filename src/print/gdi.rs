//! Driver-negotiated Windows GDI printing. No printer-specific command language.
#[derive(Clone, Debug)]
pub struct DeviceInfo {
    pub dpi_x: i32,
    pub dpi_y: i32,
    pub width_mm: f32,
    pub height_mm: f32,
    pub margin_x_mm: f32,
    pub margin_y_mm: f32,
    pub printable_width_mm: f32,
    pub printable_height_mm: f32,
}

#[cfg(windows)]
mod native {
    use super::DeviceInfo;
    use std::{ffi::c_void, ptr};
    type Handle = *mut c_void;
    #[repr(C)]
    struct DocInfo {
        size: i32,
        name: *const u16,
        output: *const u16,
        datatype: *const u16,
        flags: u32,
    }
    #[repr(C)]
    struct BitmapHeader {
        size: u32,
        width: i32,
        height: i32,
        planes: u16,
        bits: u16,
        compression: u32,
        image_size: u32,
        x: i32,
        y: i32,
        used: u32,
        important: u32,
    }
    #[link(name = "winspool")]
    unsafe extern "system" {
        fn OpenPrinterW(name: *const u16, handle: *mut Handle, defaults: *const c_void) -> i32;
        fn ClosePrinter(handle: Handle) -> i32;
        fn DocumentPropertiesW(
            window: Handle,
            printer: Handle,
            name: *const u16,
            output: *mut c_void,
            input: *const c_void,
            mode: u32,
        ) -> i32;
    }
    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateDCW(
            driver: *const u16,
            device: *const u16,
            output: *const u16,
            mode: *const c_void,
        ) -> Handle;
        fn DeleteDC(dc: Handle) -> i32;
        fn GetDeviceCaps(dc: Handle, index: i32) -> i32;
        fn StartDocW(dc: Handle, info: *const DocInfo) -> i32;
        fn StartPage(dc: Handle) -> i32;
        fn EndPage(dc: Handle) -> i32;
        fn EndDoc(dc: Handle) -> i32;
        fn AbortDoc(dc: Handle) -> i32;
        fn StretchDIBits(
            dc: Handle,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            sx: i32,
            sy: i32,
            sw: i32,
            sh: i32,
            bits: *const c_void,
            info: *const BitmapHeader,
            usage: u32,
            operation: u32,
        ) -> i32;
    }
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }
    fn error(context: &str) -> String {
        format!("{context}: {}", std::io::Error::last_os_error())
    }
    struct Printer(Handle);
    impl Drop for Printer {
        fn drop(&mut self) {
            unsafe {
                ClosePrinter(self.0);
            }
        }
    }
    struct Dc(Handle);
    impl Drop for Dc {
        fn drop(&mut self) {
            unsafe {
                DeleteDC(self.0);
            }
        }
    }
    struct Job {
        dc: Handle,
        complete: bool,
    }
    impl Drop for Job {
        fn drop(&mut self) {
            if !self.complete {
                unsafe {
                    AbortDoc(self.dc);
                }
            }
        }
    }
    fn read16(bytes: &[u8], offset: usize) -> u16 {
        u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
    }
    fn write16(bytes: &mut [u8], offset: usize, value: u16) {
        bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
    }
    fn configured(printer: &str, width: f32, height: f32) -> Result<(Dc, DeviceInfo), String> {
        if printer.contains('\0') || printer.is_empty() {
            return Err("Select a valid printer name".into());
        }
        if !width.is_finite()
            || !height.is_finite()
            || width < 1.0
            || height < 1.0
            || width > 3276.7
            || height > 3276.7
        {
            return Err("Paper dimensions must be between 1 and 3276.7 mm".into());
        }
        let name = wide(printer);
        unsafe {
            let mut handle = ptr::null_mut();
            if OpenPrinterW(name.as_ptr(), &mut handle, ptr::null()) == 0 {
                return Err(error("Open printer"));
            }
            let handle = Printer(handle);
            let size = DocumentPropertiesW(
                ptr::null_mut(),
                handle.0,
                name.as_ptr(),
                ptr::null_mut(),
                ptr::null(),
                0,
            );
            if size < 92 {
                return Err("Driver did not provide a valid DEVMODE".into());
            }
            let mut words = vec![0u32; (size as usize).div_ceil(4)];
            if DocumentPropertiesW(
                ptr::null_mut(),
                handle.0,
                name.as_ptr(),
                words.as_mut_ptr().cast(),
                ptr::null(),
                2,
            ) != 1
            {
                return Err("Cannot obtain printer defaults".into());
            }
            let bytes =
                std::slice::from_raw_parts_mut(words.as_mut_ptr().cast::<u8>(), size as usize);
            if read16(bytes, 68) < 92 {
                return Err("Unsupported driver DEVMODE layout".into());
            }
            // Public DEVMODEW offsets are fixed by the Windows ABI; preserve driver-private bytes.
            let mut fields = u32::from_le_bytes(bytes[72..76].try_into().unwrap());
            fields |= 0x1 | 0x2 | 0x4 | 0x8 | 0x10 | 0x100;
            bytes[72..76].copy_from_slice(&fields.to_le_bytes());
            write16(bytes, 76, 1);
            write16(bytes, 78, 0); // portrait; explicit dimensions require dmPaperSize = 0
            write16(bytes, 80, (height * 10.0).round() as u16);
            write16(bytes, 82, (width * 10.0).round() as u16);
            write16(bytes, 84, 100);
            write16(bytes, 86, 1);
            let mut accepted = vec![0u32; words.len()];
            if DocumentPropertiesW(
                ptr::null_mut(),
                handle.0,
                name.as_ptr(),
                accepted.as_mut_ptr().cast(),
                words.as_ptr().cast(),
                10,
            ) != 1
            {
                return Err("Driver rejected paper configuration".into());
            }
            let accepted_bytes =
                std::slice::from_raw_parts(accepted.as_ptr().cast::<u8>(), size as usize);
            let tolerance = 1.0f32;
            if ((read16(accepted_bytes, 82) as i16 as f32) / 10.0 - width).abs() > tolerance
                || ((read16(accepted_bytes, 80) as i16 as f32) / 10.0 - height).abs() > tolerance
            {
                return Err("Printer driver substituted a different paper size. Configure this size in the printer's Windows preferences.".into());
            }
            let driver = wide("WINSPOOL");
            let dc = CreateDCW(
                driver.as_ptr(),
                name.as_ptr(),
                ptr::null(),
                accepted.as_ptr().cast(),
            );
            if dc.is_null() {
                return Err(error("Create printer device"));
            }
            let dc = Dc(dc);
            let (dx, dy) = (GetDeviceCaps(dc.0, 88), GetDeviceCaps(dc.0, 90));
            if dx <= 0 || dy <= 0 {
                return Err("Driver returned invalid resolution".into());
            }
            let mmx = |v: i32| v as f32 * 25.4 / dx as f32;
            let mmy = |v: i32| v as f32 * 25.4 / dy as f32;
            let info = DeviceInfo {
                dpi_x: dx,
                dpi_y: dy,
                width_mm: mmx(GetDeviceCaps(dc.0, 110)),
                height_mm: mmy(GetDeviceCaps(dc.0, 111)),
                margin_x_mm: mmx(GetDeviceCaps(dc.0, 112)),
                margin_y_mm: mmy(GetDeviceCaps(dc.0, 113)),
                printable_width_mm: mmx(GetDeviceCaps(dc.0, 8)),
                printable_height_mm: mmy(GetDeviceCaps(dc.0, 10)),
            };
            if (info.width_mm - width).abs() > tolerance
                || (info.height_mm - height).abs() > tolerance
            {
                return Err(format!(
                    "Driver reports {:.1} × {:.1} mm instead of {width:.1} × {height:.1} mm",
                    info.width_mm, info.height_mm
                ));
            }
            Ok((dc, info))
        }
    }
    pub fn inspect(printer: &str, width: f32, height: f32) -> Result<DeviceInfo, String> {
        configured(printer, width, height).map(|(_, info)| info)
    }
    /// Prints each page `copies` times in one spooler job; returns the job id.
    /// Prints pages through the driver. With `output`, the driver's bytes go to that file
    /// instead of the printer (used to inspect what a vendor driver sends).
    pub fn print(
        printer: &str,
        width: f32,
        height: f32,
        pages: &[image::RgbaImage],
        copies: u32,
        output: Option<&std::path::Path>,
    ) -> Result<u32, String> {
        if pages.is_empty() || copies == 0 || copies > 999 {
            return Err("Nothing to print, or copies outside 1–999".into());
        }
        let (dc, _) = configured(printer, width, height)?;
        let rasters: Vec<(Vec<u8>, BitmapHeader)> = pages
            .iter()
            .map(|page| {
                let mut bgra = Vec::with_capacity(page.as_raw().len());
                for p in page.as_raw().as_chunks::<4>().0 {
                    let a = p[3] as u32;
                    let flatten = |c: u8| ((c as u32 * a + 255 * (255 - a) + 127) / 255) as u8;
                    bgra.extend_from_slice(&[flatten(p[2]), flatten(p[1]), flatten(p[0]), 0]);
                }
                let header = BitmapHeader {
                    size: 40,
                    width: page.width() as i32,
                    height: -(page.height() as i32),
                    planes: 1,
                    bits: 32,
                    compression: 0,
                    image_size: 0,
                    x: 0,
                    y: 0,
                    used: 0,
                    important: 0,
                };
                (bgra, header)
            })
            .collect();
        let title = wide("LL Studio print");
        let output = output.map(|p| wide(&p.to_string_lossy()));
        let doc = DocInfo {
            size: std::mem::size_of::<DocInfo>() as i32,
            name: title.as_ptr(),
            output: output.as_ref().map_or(ptr::null(), |o| o.as_ptr()),
            datatype: ptr::null(),
            flags: 0,
        };
        unsafe {
            let id = StartDocW(dc.0, &doc);
            if id <= 0 {
                return Err(error("Start print job"));
            }
            let mut job = Job {
                dc: dc.0,
                complete: false,
            };
            for (bgra, header) in &rasters {
                for _ in 0..copies {
                    if StartPage(dc.0) <= 0 {
                        return Err(error("Start print page"));
                    }
                    let result = StretchDIBits(
                        dc.0,
                        -GetDeviceCaps(dc.0, 112),
                        -GetDeviceCaps(dc.0, 113),
                        GetDeviceCaps(dc.0, 110),
                        GetDeviceCaps(dc.0, 111),
                        0,
                        0,
                        header.width,
                        -header.height,
                        bgra.as_ptr().cast(),
                        header,
                        0,
                        0x00CC0020,
                    );
                    if result == 0 || result == -1 {
                        return Err(error("Render print page"));
                    }
                    if EndPage(dc.0) <= 0 {
                        return Err(error("Finish print page"));
                    }
                }
            }
            if EndDoc(dc.0) <= 0 {
                return Err(error("Finish print job"));
            }
            job.complete = true;
            Ok(id as u32)
        }
    }
}
#[cfg(windows)]
pub use native::{inspect, print};
#[cfg(not(windows))]
pub fn inspect(_: &str, _: f32, _: f32) -> Result<DeviceInfo, String> {
    Err("Native printing requires Windows".into())
}
#[cfg(not(windows))]
pub fn print(
    _: &str,
    _: f32,
    _: f32,
    _: &[image::RgbaImage],
    _: u32,
    _: Option<&std::path::Path>,
) -> Result<u32, String> {
    Err("Native printing requires Windows".into())
}
