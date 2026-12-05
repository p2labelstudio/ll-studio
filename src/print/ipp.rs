//! IPP printing (AirPrint, IPP Everywhere, Mopria and most network printers): a small
//! IPP/1.1-2.0 client over plain HTTP, with PWG raster or PDF documents made from the
//! rendered pages. No printer driver involved.
use image::RgbaImage;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

/// Where a printer listens: `ipp://host[:port]/path`, `http://…` or a bare host.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub host: String,
    pub port: u16,
    pub path: String,
}

impl Target {
    pub fn parse(text: &str) -> Result<Self, String> {
        let t = text.trim();
        let rest = t
            .strip_prefix("ipp://")
            .or_else(|| t.strip_prefix("http://"))
            .unwrap_or(t);
        if t.starts_with("ipps://") || t.starts_with("https://") {
            return Err(
                "Secure IPP (ipps) is not supported yet; use the printer's ipp:// address".into(),
            );
        }
        let (hostport, path) = match rest.find('/') {
            Some(i) => (&rest[..i], rest[i..].to_string()),
            None => (rest, "/ipp/print".to_string()),
        };
        let (host, port) = match hostport.rsplit_once(':') {
            Some((h, p)) if !h.contains(':') || h.starts_with('[') => (
                h.trim_matches(['[', ']']).to_string(),
                p.parse().map_err(|_| "Bad port")?,
            ),
            _ => (hostport.trim_matches(['[', ']']).to_string(), 631),
        };
        if host.is_empty() {
            return Err("Enter the printer's address".into());
        }
        Ok(Self { host, port, path })
    }

    pub fn uri(&self) -> String {
        format!("ipp://{}:{}{}", self.host, self.port, self.path)
    }
}

// ---------------------------------------------------------------- IPP encoding

const TAG_OPERATION: u8 = 0x01;
const TAG_JOB: u8 = 0x02;
const TAG_END: u8 = 0x03;
const TAG_INTEGER: u8 = 0x21;
const TAG_KEYWORD: u8 = 0x44;
const TAG_URI: u8 = 0x45;
const TAG_CHARSET: u8 = 0x47;
const TAG_LANGUAGE: u8 = 0x48;
const TAG_MIME: u8 = 0x49;
const TAG_NAME: u8 = 0x42;

fn attr(out: &mut Vec<u8>, tag: u8, name: &str, value: &[u8]) {
    out.push(tag);
    out.extend((name.len() as u16).to_be_bytes());
    out.extend(name.as_bytes());
    out.extend((value.len() as u16).to_be_bytes());
    out.extend(value);
}

fn request(op: u16, id: u32, target: &Target) -> Vec<u8> {
    let mut out = vec![0x02, 0x00];
    out.extend(op.to_be_bytes());
    out.extend(id.to_be_bytes());
    out.push(TAG_OPERATION);
    attr(&mut out, TAG_CHARSET, "attributes-charset", b"utf-8");
    attr(&mut out, TAG_LANGUAGE, "attributes-natural-language", b"en");
    attr(&mut out, TAG_URI, "printer-uri", target.uri().as_bytes());
    attr(&mut out, TAG_NAME, "requesting-user-name", b"LL Studio");
    out
}

/// Attributes of an IPP response, by name (values as text, integers in decimal).
pub type Attributes = HashMap<String, Vec<String>>;

fn parse(body: &[u8]) -> Result<(u16, Attributes), String> {
    if body.len() < 8 {
        return Err("Short IPP answer".into());
    }
    let status = u16::from_be_bytes([body[2], body[3]]);
    let mut attrs: Attributes = HashMap::new();
    let mut i = 8;
    let mut last = String::new();
    while i < body.len() {
        let tag = body[i];
        i += 1;
        if tag == TAG_END {
            break;
        }
        if tag < 0x10 {
            continue; // group delimiter
        }
        let get = |i: &mut usize, n: usize| -> Result<&[u8], String> {
            let s = body.get(*i..*i + n).ok_or("Malformed IPP answer")?;
            *i += n;
            Ok(s)
        };
        let n = u16::from_be_bytes(get(&mut i, 2)?.try_into().unwrap()) as usize;
        let name = String::from_utf8_lossy(get(&mut i, n)?).into_owned();
        let v = u16::from_be_bytes(get(&mut i, 2)?.try_into().unwrap()) as usize;
        let value = get(&mut i, v)?;
        let text = match tag {
            0x21 | 0x23 if value.len() == 4 => {
                i32::from_be_bytes(value.try_into().unwrap()).to_string()
            }
            0x22 => (value.first() == Some(&1)).to_string(),
            _ => String::from_utf8_lossy(value).into_owned(),
        };
        if !name.is_empty() {
            last = name;
        }
        attrs.entry(last.clone()).or_default().push(text);
    }
    Ok((status, attrs))
}

fn status_text(status: u16) -> String {
    match status {
        0x0400 => "The printer rejected the request".into(),
        0x040A => "The printer does not accept this document format".into(),
        0x0503 => "The printer is busy; try again".into(),
        0x0507 => "The printer is not accepting jobs".into(),
        s => format!("Printer error 0x{s:04x}"),
    }
}

/// One HTTP POST of an IPP message; returns the IPP answer.
fn post(target: &Target, body: &[u8]) -> Result<Vec<u8>, String> {
    let addr = (target.host.as_str(), target.port)
        .to_socket_addrs()
        .map_err(|e| format!("{}: {e}", target.host))?
        .next()
        .ok_or("Printer address not found")?;
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(5))
        .map_err(|_| format!("No printer answered at {}:{}", target.host, target.port))?;
    s.set_read_timeout(Some(Duration::from_secs(60))).ok();
    let head = format!(
        "POST {} HTTP/1.1\r\nHost: {}:{}\r\nContent-Type: application/ipp\r\nContent-Length: {}\r\nConnection: close\r\nUser-Agent: LL Studio\r\n\r\n",
        target.path, target.host, target.port, body.len()
    );
    s.write_all(head.as_bytes())
        .and_then(|_| s.write_all(body))
        .map_err(|e| e.to_string())?;
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).map_err(|e| e.to_string())?;
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or("Bad HTTP answer")?;
    let head = String::from_utf8_lossy(&raw[..split]).to_lowercase();
    let code: u16 = head
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    if code != 200 {
        return Err(format!("Printer answered HTTP {code}"));
    }
    let mut data = raw[split + 4..].to_vec();
    if head.contains("transfer-encoding: chunked") {
        let mut out = Vec::new();
        let mut i = 0;
        while let Some(end) = data[i..].windows(2).position(|w| w == b"\r\n") {
            let size = usize::from_str_radix(String::from_utf8_lossy(&data[i..i + end]).trim(), 16)
                .unwrap_or(0);
            i += end + 2;
            if size == 0 || i + size > data.len() {
                break;
            }
            out.extend_from_slice(&data[i..i + size]);
            i += size + 2;
        }
        data = out;
    }
    Ok(data)
}

/// The printer's capabilities (document formats, media, state…).
pub fn attributes(target: &Target) -> Result<Attributes, String> {
    let mut msg = request(0x000B, 1, target);
    for name in [
        "document-format-supported",
        "printer-make-and-model",
        "printer-state",
        "printer-resolution-default",
        "media-ready",
        "media-default",
    ] {
        attr(
            &mut msg,
            TAG_KEYWORD,
            if name == "document-format-supported" {
                "requested-attributes"
            } else {
                ""
            },
            name.as_bytes(),
        );
    }
    msg.push(TAG_END);
    let (status, attrs) = parse(&post(target, &msg)?)?;
    if status >= 0x0100 {
        return Err(status_text(status));
    }
    Ok(attrs)
}

/// Prints rendered pages. Uses PWG raster when the printer takes it, else PDF.
/// Returns the printer's job id.
pub fn print(target: &Target, pages: &[RgbaImage], dpi: u32, copies: u32) -> Result<i32, String> {
    let formats = attributes(target)
        .map(|a| {
            a.get("document-format-supported")
                .cloned()
                .unwrap_or_default()
        })
        .unwrap_or_default();
    let (format, document) = if formats.iter().any(|f| f == "image/pwg-raster") {
        ("image/pwg-raster", pwg_raster(pages, dpi))
    } else if formats.is_empty() || formats.iter().any(|f| f == "application/pdf") {
        ("application/pdf", pdf(pages, dpi))
    } else {
        return Err(format!(
            "The printer takes none of the formats LL Studio sends ({})",
            formats.join(", ")
        ));
    };
    let mut msg = request(0x0002, 2, target);
    attr(&mut msg, TAG_NAME, "job-name", b"LL Studio label");
    attr(&mut msg, TAG_MIME, "document-format", format.as_bytes());
    msg.push(TAG_JOB);
    if copies > 1 {
        attr(
            &mut msg,
            TAG_INTEGER,
            "copies",
            &(copies as i32).to_be_bytes(),
        );
    }
    msg.push(TAG_END);
    msg.extend(document);
    let (status, attrs) = parse(&post(target, &msg)?)?;
    if status >= 0x0100 {
        return Err(status_text(status));
    }
    Ok(attrs
        .get("job-id")
        .and_then(|v| v.first())
        .and_then(|v| v.parse().ok())
        .unwrap_or(0))
}

/// AirPrint / IPP printers announced on the network (Bonjour, `_ipp._tcp`).
#[cfg(feature = "desktop")]
pub fn discover(seconds: u64) -> Vec<super::direct::Found> {
    use mdns_sd::{ServiceDaemon, ServiceEvent};
    use std::time::Instant;
    let Ok(daemon) = ServiceDaemon::new() else {
        return Vec::new();
    };
    let mut out: Vec<super::direct::Found> = Vec::new();
    if let Ok(rx) = daemon.browse("_ipp._tcp.local.") {
        let end = Instant::now() + Duration::from_secs(seconds);
        while let Ok(event) = rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
            let ServiceEvent::ServiceResolved(info) = event else {
                continue;
            };
            let host = info
                .get_addresses()
                .iter()
                .find(|a| a.is_ipv4())
                .map(|a| a.to_string())
                .unwrap_or_else(|| info.get_hostname().trim_end_matches('.').to_string());
            let path = info
                .get_property_val_str("rp")
                .unwrap_or("ipp/print")
                .trim_start_matches('/')
                .to_string();
            let name = info
                .get_property_val_str("ty")
                .map(str::to_string)
                .unwrap_or_else(|| {
                    info.get_fullname()
                        .split("._ipp")
                        .next()
                        .unwrap_or("IPP printer")
                        .to_string()
                });
            let address = format!("ipp://{host}:{}/{path}", info.get_port());
            if !out.iter().any(|f| f.address == address) {
                out.push(super::direct::Found {
                    name,
                    address,
                    detail: "AirPrint / IPP".into(),
                });
            }
        }
    }
    let _ = daemon.shutdown();
    out
}

// ---------------------------------------------------------------- documents

fn gray(page: &RgbaImage) -> Vec<u8> {
    page.pixels()
        .map(|p| {
            let a = p[3] as u32;
            let lum = (p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114) / 1000;
            ((lum * a + 255 * (255 - a)) / 255) as u8
        })
        .collect()
}

/// PWG raster (`image/pwg-raster`), 8-bit sGray, one page per image at `dpi`.
pub fn pwg_raster(pages: &[RgbaImage], dpi: u32) -> Vec<u8> {
    let mut out = b"RaS2".to_vec();
    for page in pages {
        let (w, h) = (page.width(), page.height());
        let mut hdr = vec![0u8; 1796];
        let put =
            |hdr: &mut [u8], at: usize, v: u32| hdr[at..at + 4].copy_from_slice(&v.to_be_bytes());
        hdr[..9].copy_from_slice(b"PwgRaster");
        put(&mut hdr, 276, dpi);
        put(&mut hdr, 280, dpi);
        put(&mut hdr, 340, 1); // NumCopies
        let points = |px: u32| (px as f32 * 72. / dpi as f32).round() as u32;
        put(&mut hdr, 352, points(w));
        put(&mut hdr, 356, points(h));
        put(&mut hdr, 372, w);
        put(&mut hdr, 376, h);
        put(&mut hdr, 384, 8); // bits per color
        put(&mut hdr, 388, 8); // bits per pixel
        put(&mut hdr, 392, w); // bytes per line
        put(&mut hdr, 400, 18); // sGray
        put(&mut hdr, 420, 1); // colors
        put(&mut hdr, 452, pages.len() as u32); // TotalPageCount
        put(&mut hdr, 456, 1); // CrossFeedTransform
        put(&mut hdr, 460, 1); // FeedTransform
        put(&mut hdr, 480, 0x00FF_FFFF); // AlternatePrimary
        out.extend(hdr);
        let px = gray(page);
        let rows: Vec<&[u8]> = px.chunks(w as usize).collect();
        let mut y = 0;
        while y < rows.len() {
            let mut repeat = 0;
            while y + repeat + 1 < rows.len() && repeat < 255 && rows[y + repeat + 1] == rows[y] {
                repeat += 1;
            }
            out.push(repeat as u8);
            encode_row(&mut out, rows[y]);
            y += repeat + 1;
        }
    }
    out
}

/// PWG/CUPS row compression: `n` (0–127) repeats the next pixel n+1 times; 257-n (129–255)
/// is followed by n literal pixels.
fn encode_row(out: &mut Vec<u8>, row: &[u8]) {
    let mut i = 0;
    while i < row.len() {
        let mut run = 1;
        while i + run < row.len() && row[i + run] == row[i] && run < 128 {
            run += 1;
        }
        if run > 1 || i + 1 == row.len() {
            out.push((run - 1) as u8);
            out.push(row[i]);
            i += run;
            continue;
        }
        let start = i;
        while i < row.len() && i - start < 128 && (i + 1 >= row.len() || row[i + 1] != row[i]) {
            i += 1;
        }
        let n = i - start;
        if n == 1 {
            out.push(0);
            out.push(row[start]);
        } else {
            out.push((257 - n) as u8);
            out.extend_from_slice(&row[start..i]);
        }
    }
}

/// A raster PDF (8-bit gray, Flate) with each page at its physical size.
pub fn pdf(pages: &[RgbaImage], dpi: u32) -> Vec<u8> {
    use flate2::{write::ZlibEncoder, Compression};
    let mut out = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::new();
    let mut obj = |out: &mut Vec<u8>, body: Vec<u8>| {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", offsets.len()).as_bytes());
        out.extend(body);
        out.extend(b"\nendobj\n");
    };
    let kids: Vec<String> = (0..pages.len())
        .map(|i| format!("{} 0 R", 3 + i * 3))
        .collect();
    obj(&mut out, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    obj(
        &mut out,
        format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            kids.join(" "),
            pages.len()
        )
        .into_bytes(),
    );
    for (i, page) in pages.iter().enumerate() {
        let (w, h) = (page.width(), page.height());
        let (pw, ph) = (w as f32 * 72. / dpi as f32, h as f32 * 72. / dpi as f32);
        let image_id = 4 + i * 3;
        let content_id = 5 + i * 3;
        obj(&mut out, format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw:.2} {ph:.2}] /Resources << /XObject << /Im0 {image_id} 0 R >> >> /Contents {content_id} 0 R >>").into_bytes());
        let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
        let _ = z.write_all(&gray(page));
        let data = z.finish().unwrap_or_default();
        let mut body = format!("<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>\nstream\n", data.len()).into_bytes();
        body.extend(data);
        body.extend(b"\nendstream");
        obj(&mut out, body);
        let draw = format!("q {pw:.2} 0 0 {ph:.2} 0 0 cm /Im0 Do Q");
        obj(
            &mut out,
            format!("<< /Length {} >>\nstream\n{draw}\nendstream", draw.len()).into_bytes(),
        );
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).as_bytes());
    for o in &offsets {
        out.extend(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            offsets.len() + 1
        )
        .as_bytes(),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn parses_targets() {
        let t = Target::parse("ipp://192.168.1.20/ipp/print").unwrap();
        assert_eq!(
            (t.host.as_str(), t.port, t.path.as_str()),
            ("192.168.1.20", 631, "/ipp/print")
        );
        let t = Target::parse("printer.local:8631").unwrap();
        assert_eq!((t.port, t.path.as_str()), (8631, "/ipp/print"));
        assert!(Target::parse("ipps://x").is_err());
    }

    #[test]
    fn row_compression_round_trips() {
        let row = [9u8, 9, 9, 1, 2, 3, 3, 7];
        let mut enc = Vec::new();
        encode_row(&mut enc, &row);
        // Decode.
        let mut dec = Vec::new();
        let mut i = 0;
        while i < enc.len() {
            let c = enc[i];
            i += 1;
            if c <= 127 {
                dec.extend(std::iter::repeat_n(enc[i], c as usize + 1));
                i += 1;
            } else {
                let n = 257 - c as usize;
                dec.extend_from_slice(&enc[i..i + n]);
                i += n;
            }
        }
        assert_eq!(dec, row);
    }

    #[test]
    fn pwg_header_and_pdf() {
        let page = RgbaImage::from_pixel(10, 4, Rgba([255; 4]));
        let r = pwg_raster(&[page.clone()], 300);
        assert!(r.starts_with(b"RaS2PwgRaster"));
        assert_eq!(
            u32::from_be_bytes(r[4 + 372..4 + 376].try_into().unwrap()),
            10
        );
        // One line-repeat byte covering all 4 identical rows.
        assert_eq!(r[4 + 1796], 3);
        let p = pdf(&[page], 300);
        assert!(String::from_utf8_lossy(&p).contains("/Count 1"));
    }

    #[test]
    fn parses_ipp_answers() {
        let mut body = vec![0x02, 0x00, 0x00, 0x00, 0, 0, 0, 1, TAG_OPERATION];
        attr(&mut body, TAG_CHARSET, "attributes-charset", b"utf-8");
        body.push(0x04);
        attr(
            &mut body,
            TAG_MIME,
            "document-format-supported",
            b"application/pdf",
        );
        attr(&mut body, TAG_MIME, "", b"image/pwg-raster");
        attr(&mut body, TAG_INTEGER, "job-id", &42i32.to_be_bytes());
        body.push(TAG_END);
        let (status, attrs) = parse(&body).unwrap();
        assert_eq!(status, 0);
        assert_eq!(
            attrs["document-format-supported"],
            vec!["application/pdf", "image/pwg-raster"]
        );
        assert_eq!(attrs["job-id"], vec!["42"]);
    }
}
