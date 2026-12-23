//! Brand-specific protocols of consumer Bluetooth label and mini printers. These were
//! written from the protocol descriptions published by open-source projects (niimprint,
//! phomemo-tools, the "cat printer" community), not tested on hardware here, so they are
//! offered as experimental.
//!
//! Every encoder takes 1-bit pages from [`super::lang::pack_threshold`]-style packing
//! (set bit = printed dot) already sized to the printer's head.
use image::RgbaImage;

/// Rows of a page as packed bits (MSB first, set = dot) with a plain threshold.
fn rows(page: &RgbaImage) -> (Vec<u8>, usize) {
    super::lang::pack_threshold(page, 160)
}

// ---------------------------------------------------------------- Niimbot

/// Niimbot packet: `55 55 cmd len data xor AA AA`, the checksum XORs cmd, len and data.
fn niimbot_packet(out: &mut Vec<u8>, cmd: u8, data: &[u8]) {
    let mut sum = cmd ^ data.len() as u8;
    for b in data {
        sum ^= b;
    }
    out.extend([0x55, 0x55, cmd, data.len() as u8]);
    out.extend_from_slice(data);
    out.extend([sum, 0xAA, 0xAA]);
}

/// Niimbot job (D11, D110, B21, B1, B18…): density 1–5, label type 1 (gap), start print,
/// start page, dimensions (rows, columns), one 0x85 packet per row, end page, end print.
/// Pages must already be turned so rows run across the head (≤ 96 dots on D11, 384 on B21).
pub fn niimbot(pages: &[RgbaImage], copies: u32, density: u8) -> Vec<Vec<u8>> {
    // Returned as separate packets: the printer answers each, so senders pace them.
    let mut packets = Vec::new();
    let push = |packets: &mut Vec<Vec<u8>>, cmd: u8, data: &[u8]| {
        let mut p = Vec::new();
        niimbot_packet(&mut p, cmd, data);
        packets.push(p);
    };
    push(&mut packets, 0x21, &[density.clamp(1, 5)]);
    push(&mut packets, 0x23, &[1]);
    push(&mut packets, 0x01, &[1]);
    for page in pages {
        for _ in 0..copies.max(1) {
            push(&mut packets, 0x03, &[1]);
            let (h, w) = (page.height() as u16, page.width() as u16);
            push(
                &mut packets,
                0x13,
                &[(h >> 8) as u8, h as u8, (w >> 8) as u8, w as u8],
            );
            let (bits, row_bytes) = rows(page);
            for y in 0..page.height() as usize {
                let line = &bits[y * row_bytes..(y + 1) * row_bytes];
                // Row header: y (u16), three dot-count bytes (left 0 like niimprint), repeat 1.
                let mut data = vec![(y >> 8) as u8, y as u8, 0, 0, 0, 1];
                data.extend_from_slice(line);
                push(&mut packets, 0x85, &data);
            }
            push(&mut packets, 0xE3, &[1]);
        }
    }
    push(&mut packets, 0xF3, &[1]);
    packets
}

// ---------------------------------------------------------------- Phomemo

/// ESC/POS raster block (`GS v 0`) for up to 255 rows.
fn raster(out: &mut Vec<u8>, bits: &[u8], row_bytes: usize, rows: usize) {
    out.extend([0x1D, 0x76, 0x30, 0x00]);
    out.extend((row_bytes as u16).to_le_bytes());
    out.extend((rows as u16).to_le_bytes());
    out.extend_from_slice(&bits[..row_bytes * rows]);
}

/// Phomemo M02 / M02S / M02 Pro / T02 / M03 (continuous mini printers, 384 dots).
pub fn phomemo_mini(pages: &[RgbaImage], copies: u32, more: bool) -> Vec<u8> {
    let mut out = vec![0x1B, 0x40, 0x1B, 0x61, 0x01, 0x1F, 0x11, 0x02, 0x04];
    for page in pages {
        let (bits, row_bytes) = rows(page);
        for _ in 0..copies.max(1) {
            for chunk in bits.chunks(row_bytes * 255) {
                raster(&mut out, chunk, row_bytes, chunk.len() / row_bytes);
            }
            out.extend([0x1B, 0x64, 0x02]);
        }
    }
    // The paper is pushed out once, after the last part.
    if more {
        return out;
    }
    out.extend([
        0x1B, 0x64, 0x02, 0x1F, 0x11, 0x08, 0x1F, 0x11, 0x0E, 0x1F, 0x11, 0x07, 0x1F, 0x11, 0x09,
    ]);
    out
}

/// Phomemo M110 / M120 / M200 / M220 / Q30 (gap labels): speed, density 1–15, gap media,
/// one raster per label, then the label-end commands.
pub fn phomemo_label(pages: &[RgbaImage], copies: u32, density: u8) -> Vec<u8> {
    let mut out = Vec::new();
    for page in pages {
        let (bits, row_bytes) = rows(page);
        for _ in 0..copies.max(1) {
            out.extend([0x1B, 0x4E, 0x0D, 0x05]); // speed
            out.extend([0x1B, 0x4E, 0x04, density.clamp(1, 15)]);
            out.extend([0x1F, 0x11, 0x0A]); // label with gaps
            for chunk in bits.chunks(row_bytes * 255) {
                raster(&mut out, chunk, row_bytes, chunk.len() / row_bytes);
            }
            out.extend([0x1F, 0xF0, 0x05, 0x00, 0x1F, 0xF0, 0x03, 0x00]);
        }
    }
    out
}

// ---------------------------------------------------------------- "Cat" printers

fn crc8(data: &[u8]) -> u8 {
    let mut crc = 0u8;
    for b in data {
        crc ^= b;
        for _ in 0..8 {
            crc = if crc & 0x80 != 0 {
                (crc << 1) ^ 0x07
            } else {
                crc << 1
            };
        }
    }
    crc
}

/// Cat-printer packet: `51 78 cmd 00 len 00 data crc8 FF`.
fn cat_packet(out: &mut Vec<u8>, cmd: u8, data: &[u8]) {
    out.extend([0x51, 0x78, cmd, 0x00, data.len() as u8, 0x00]);
    out.extend_from_slice(data);
    out.extend([crc8(data), 0xFF]);
}

/// "Cat" thermal printers (GB01/GB02/GB03, MX05/MX06/MX10…, 384 dots): quality, lattice
/// start, energy from darkness, one bitmap row per line (bits LSB first), feed, lattice end.
pub fn cat(pages: &[RgbaImage], copies: u32, darkness: u8) -> Vec<u8> {
    let mut out = Vec::new();
    cat_packet(&mut out, 0xA4, &[0x33]);
    cat_packet(
        &mut out,
        0xA6,
        &[
            0xAA, 0x55, 0x17, 0x38, 0x44, 0x5F, 0x5F, 0x5F, 0x44, 0x38, 0x2C,
        ],
    );
    let energy = 0x2000 + darkness.clamp(1, 15) as u16 * 0x0800;
    cat_packet(&mut out, 0xAF, &energy.to_le_bytes());
    for page in pages {
        let (bits, row_bytes) = rows(page);
        for _ in 0..copies.max(1) {
            for y in 0..page.height() as usize {
                let line: Vec<u8> = bits[y * row_bytes..(y + 1) * row_bytes]
                    .iter()
                    .map(|b| b.reverse_bits())
                    .collect();
                cat_packet(&mut out, 0xA2, &line);
            }
            cat_packet(&mut out, 0xA1, &[0x30, 0x00]);
        }
    }
    cat_packet(
        &mut out,
        0xA6,
        &[
            0xAA, 0x55, 0x17, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x17,
        ],
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn page(w: u32, h: u32) -> RgbaImage {
        let mut img = RgbaImage::from_pixel(w, h, Rgba([255; 4]));
        img.put_pixel(0, 0, Rgba([0, 0, 0, 255]));
        img
    }

    #[test]
    fn niimbot_packets_have_checksum_and_rows() {
        let packets = niimbot(&[page(16, 2)], 1, 3);
        assert_eq!(
            packets[0],
            vec![0x55, 0x55, 0x21, 0x01, 0x03, 0x21 ^ 0x01 ^ 0x03, 0xAA, 0xAA]
        );
        let dims = &packets[4];
        assert_eq!(&dims[2..8], &[0x13, 4, 0, 2, 0, 16]);
        let row0 = &packets[5];
        assert_eq!(row0[2], 0x85);
        assert_eq!(&row0[4..10], &[0, 0, 0, 0, 0, 1]);
        assert_eq!(&row0[10..12], &[0x80, 0x00]);
        assert_eq!(packets.last().unwrap()[2], 0xF3);
    }

    #[test]
    fn phomemo_uses_raster_blocks() {
        let job = phomemo_label(&[page(16, 2)], 1, 10);
        assert!(job
            .windows(8)
            .any(|w| w == [0x1D, 0x76, 0x30, 0x00, 2, 0, 2, 0]));
        assert!(job.ends_with(&[0x1F, 0xF0, 0x03, 0x00]));
        let mini = phomemo_mini(&[page(16, 2)], 1, false);
        assert!(phomemo_mini(&[page(16, 2)], 1, true).len() < mini.len());
        assert!(mini.starts_with(&[0x1B, 0x40]));
    }

    #[test]
    fn cat_packets_carry_crc_and_lsb_first_rows() {
        let job = cat(&[page(16, 1)], 1, 8);
        let row = job
            .windows(3)
            .position(|w| w == [0x51, 0x78, 0xA2])
            .unwrap();
        // Dot at x=0 becomes bit 0 (LSB first).
        assert_eq!(&job[row + 6..row + 8], &[0x01, 0x00]);
        assert_eq!(job[row + 8], crc8(&[0x01, 0x00]));
        assert_eq!(crc8(&[0x33]), 0x99);
    }
}
