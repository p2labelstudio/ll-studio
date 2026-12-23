//! Weida `.wdfx` templates: UTF-8 XML with an `LPAPI` root, one `Page`, embedded
//! base64 images (`ext*****data`) and an embedded CSV data file.
//!
//! Weida's own fields are mapped to typed element fields. Label Studio-only settings are
//! written as `labelStudio*` extension fields, which Weida ignores. Unrecognised Weida
//! fields are carried in `wdfx_meta` and written back unchanged.
use crate::{data, model::*};
use base64::{engine::general_purpose::STANDARD, Engine};
use roxmltree::Node;
use std::{collections::BTreeMap, path::Path};

/// Weida sizes text by line height; Label Studio by em size (as BarTender and Word do).
const LINE_HEIGHT_PER_EM: f32 = 1.12;

pub struct Imported {
    pub project: Project,
    pub name: String,
    pub offset_x: f32,
    pub offset_y: f32,
}

fn field(node: Node<'_, '_>, name: &str) -> String {
    node.children()
        .find(|child| child.is_element() && child.tag_name().name() == name)
        .and_then(|child| child.text())
        .unwrap_or("")
        .to_owned()
}

fn required_number(node: Node<'_, '_>, name: &str) -> Result<f32, String> {
    field(node, name)
        .parse::<f32>()
        .map_err(|_| format!("WDFX has invalid {name}"))
}

/// Fields mapped to typed values; everything else round-trips through `wdfx_meta`.
const MAPPED_ELEMENT_FIELDS: &[&str] = &[
    "x",
    "y",
    "width",
    "height",
    "content",
    "contentType",
    "dataColumn",
    "dataColumnName",
    "fontHeight",
    "fontName",
    "fontStyle",
    "horAlignment",
    "autoReturn",
    "orientation",
    "printing",
    "lockMovement",
    "zoneSize",
    "eccLevel",
];
const MAPPED_ROOT_FIELDS: &[&str] = &[
    "labelName",
    "labelWidth",
    "labelHeight",
    "printHorOffset",
    "printVerOffset",
    "printDarkness",
    "printSpeed",
    "gapLength",
    "dataFile",
    "currPageNo",
    "version",
];

fn foreign_fields(node: Node<'_, '_>, mapped: &[&str]) -> BTreeMap<String, String> {
    node.children()
        .filter(|child| {
            let name = child.tag_name().name();
            child.is_element()
                && !mapped.contains(&name)
                && !name.starts_with("labelStudio")
                && !child.children().any(|c| c.is_element())
        })
        .map(|child| {
            (
                child.tag_name().name().to_owned(),
                child.text().unwrap_or("").to_owned(),
            )
        })
        .collect()
}

pub fn load(path: &Path) -> Result<Imported, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    if bytes.len() > 50_000_000 {
        return Err("WDFX template exceeds 50 MB".into());
    }
    let xml = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
    parse(xml.trim_start_matches('\u{feff}'))
}

fn yes(v: &str) -> bool {
    v.eq_ignore_ascii_case("yes") || v == "1" || v.eq_ignore_ascii_case("true")
}

pub fn parse(xml: &str) -> Result<Imported, String> {
    let document = roxmltree::Document::parse(xml).map_err(|e| format!("WDFX XML: {e}"))?;
    let root = document.root_element();
    if root.tag_name().name() != "LPAPI" {
        return Err("This file is not a Weida LPAPI template".into());
    }
    let pages: Vec<_> = root
        .children()
        .filter(|node| node.is_element() && node.tag_name().name() == "Page")
        .collect();
    if pages.len() != 1 {
        return Err(format!(
            "WDFX has {} template pages; this importer expects one",
            pages.len()
        ));
    }
    let speed: u8 = field(root, "printSpeed").parse().unwrap_or(255);
    let mut project = Project {
        version: 1,
        name: field(root, "labelName"),
        tag: field(root, "labelStudioTag"),
        width: required_number(root, "labelWidth")?,
        height: required_number(root, "labelHeight")?,
        offset_x: field(root, "printHorOffset").parse().unwrap_or(0.),
        offset_y: field(root, "printVerOffset").parse().unwrap_or(0.),
        grid: LabelGrid {
            columns: field(root, "labelStudioGridColumns").parse().unwrap_or(1),
            rows: field(root, "labelStudioGridRows").parse().unwrap_or(1),
            gap_x: field(root, "labelStudioGridGapX").parse().unwrap_or(0.),
            gap_y: field(root, "labelStudioGridGapY").parse().unwrap_or(0.),
            show_guides: field(root, "labelStudioShowGrid") != "false",
        },
        // Weida stores darkness one below the number it shows; 255 = printer default.
        print_darkness: field(root, "printDarkness")
            .parse::<u8>()
            .ok()
            .filter(|value| *value <= 14)
            .map_or(8, |value| value + 1),
        print_speed: if speed == 255 { 0 } else { speed.min(14) },
        gap_mm: field(root, "gapLength").parse().unwrap_or(3.),
        print_flip: false,
        print_rotate: -1,
        corner_radius_mm: field(root, "labelStudioCornerRadius").parse().unwrap_or(0.),
        elements: Vec::new(),
        series: field(root, "labelStudioSeries").parse().unwrap_or(0),
        copies_column: Some(field(root, "labelStudioCopiesColumn")).filter(|c| !c.is_empty()).map(|c| c.to_string()),
        edit_each: field(root, "labelStudioEditEach") == "true",
        data: None,
        wdfx_meta: foreign_fields(root, MAPPED_ROOT_FIELDS),
    };
    let data_file = field(root, "dataFile");
    if let Some((name, encoded)) = data_file.split_once("*****") {
        let raw = STANDARD
            .decode(encoded.trim())
            .map_err(|e| format!("WDFX data: {e}"))?;
        let mut table = data::parse_csv_bytes(name.to_owned(), &raw)?;
        table.exact = serde_json::from_str(&field(root, "labelStudioExactNumbers")).unwrap_or_default();
        project.data = Some(std::sync::Arc::new(table));
    }
    for (index, node) in pages[0]
        .children()
        .filter(|node| node.is_element())
        .enumerate()
    {
        let kind = match node.tag_name().name().to_ascii_lowercase().as_str() {
            "text" => Kind::Text,
            "qrcode" => Kind::Qr,
            "barcode" => Kind::Barcode,
            "image" => Kind::Image,
            "logo" => Kind::Logo,
            "line" => Kind::Line,
            "rect" | "rectangle" => Kind::Rectangle,
            "table" => Kind::Table,
            "time" => Kind::Time,
            "arctext" => Kind::ArcText,
            other => return Err(format!("Unsupported WDFX element: {other}")),
        };
        let mut e = Element::new(
            kind.clone(),
            "",
            required_number(node, "x")?,
            required_number(node, "y")?,
            required_number(node, "width")?,
            required_number(node, "height")?,
        );
        let mut content = field(node, "labelStudioExpression");
        if content.is_empty() {
            content = field(node, "content");
        }
        if matches!(kind, Kind::Image | Kind::Logo) {
            if let Some((extension, encoded)) = content.split_once("*****") {
                if !matches!(extension, "png" | "jpg" | "jpeg" | "bmp") {
                    return Err(format!("Unsupported embedded image: {extension}"));
                }
                let raw = STANDARD
                    .decode(encoded.trim())
                    .map_err(|e| format!("WDFX image {index}: {e}"))?;
                if raw.len() > 20_000_000 || image::load_from_memory(&raw).is_err() {
                    return Err(format!("WDFX image {index} is invalid or too large"));
                }
                let source = field(node, "labelStudioImageName");
                let source = if source.is_empty() {
                    format!("image-{}.{extension}", index + 1)
                } else {
                    source
                };
                e.image = Some(EmbeddedImage {
                    source: source.clone(),
                    bytes: raw,
                });
                content = source;
            }
        } else if field(node, "contentType") == "2" {
            let name = field(node, "dataColumnName");
            if !name.is_empty()
                && project
                    .data
                    .as_ref()
                    .is_some_and(|d| d.headers.contains(&name))
            {
                content = format!("{{{{{name}}}}}");
            }
        }
        e.content = content;
        let font_height: Option<f32> = field(node, "fontHeight").parse().ok();
        e.font_mm = field(node, "labelStudioFontEm")
            .parse()
            .ok()
            .or(font_height.map(|h| h / LINE_HEIGHT_PER_EM))
            .unwrap_or(3.)
            .max(0.3);
        let style_bits =
            u32::from_str_radix(field(node, "fontStyle").trim_start_matches("0x"), 16).unwrap_or(0);
        e.style = TextStyle {
            family: field(node, "fontName"),
            bold: style_bits & 1 != 0,
            italic: style_bits & 2 != 0,
            align: match field(node, "horAlignment").as_str() {
                "1" => Align::Center,
                "2" => Align::Right,
                _ => Align::Left,
            },
            wrap: field(node, "autoReturn") == "1",
            fit: field(node, "labelStudioFit") != "false",
            width_scale: field(node, "labelStudioWidthScale")
                .parse()
                .ok()
                .filter(|v| (0.2..=5.).contains(v))
                .unwrap_or(1.),
            ..Default::default()
        };
        e.qr_ecc = match field(node, "eccLevel").as_str() {
            "1" => QrEcc::M,
            "2" => QrEcc::Q,
            "3" => QrEcc::H,
            _ => QrEcc::L,
        };
        e.qr_margin = field(node, "zoneSize").parse().unwrap_or(4);
        e.qr_version = field(node, "labelStudioQrVersion").parse().unwrap_or(0);
        e.barcode_format =
            serde_json::from_str(&field(node, "labelStudioBarcodeFormat")).unwrap_or_default();
        e.human_readable = field(node, "labelStudioHumanReadable") == "true";
        e.arc_degrees = field(node, "labelStudioArcDegrees")
            .parse()
            .ok()
            .filter(|v| (20.0..=300.).contains(v))
            .unwrap_or(120.);
        e.shape = serde_json::from_str(&field(node, "labelStudioShape")).unwrap_or_default();
        e.stroke_mm = field(node, "labelStudioStroke").parse().unwrap_or(0.2);
        e.fill = field(node, "labelStudioFill") == "true";
        e.rotation = field(node, "orientation").parse::<u16>().unwrap_or(0) / 90 * 90 % 360;
        e.visible = field(node, "labelStudioVisible") != "false";
        e.printable = !matches!(field(node, "printing").as_str(), "no" | "0");
        e.locked = yes(&field(node, "lockMovement"));
        let group = field(node, "labelStudioGroup");
        e.group = (!group.is_empty()).then_some(group);
        e.name = field(node, "labelStudioName");
        e.wdfx_meta = foreign_fields(node, MAPPED_ELEMENT_FIELDS);
        project.elements.push(e);
    }
    project.validate()?;
    let name = project.name.clone();
    let (offset_x, offset_y) = (project.offset_x, project.offset_y);
    Ok(Imported {
        project,
        name,
        offset_x,
        offset_y,
    })
}

fn escape_xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
fn write_field(out: &mut String, key: &str, value: &str) {
    if key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
        out.push_str(&format!("<{key}>{}</{key}>\n", escape_xml(value)));
    }
}
/// Writes fields in alphabetical order, as Weida itself does.
fn write_fields(out: &mut String, fields: &BTreeMap<String, String>) {
    for (key, value) in fields {
        write_field(out, key, value);
    }
}
fn set(fields: &mut BTreeMap<String, String>, key: &str, value: impl ToString) {
    fields.insert(key.to_owned(), value.to_string());
}
fn field_binding<'a>(content: &'a str, data: &'a data::DataSource) -> Option<(&'a str, usize)> {
    let name = content.strip_prefix("{{")?.strip_suffix("}}")?.trim();
    data.headers
        .iter()
        .position(|header| header == name)
        .map(|index| (name, index))
}
fn mm(v: f32) -> String {
    format!("{v:.3}")
}

pub fn to_xml(project: &Project, label_name: &str) -> Result<String, String> {
    project.validate()?;
    let mut root = project.wdfx_meta.clone();
    root.retain(|k, _| !k.starts_with("bt"));
    for (key, value) in [
        ("antiColor", "no"),
        ("drawColorHex", "000000"),
        ("gapType", "2"),
        ("horFlip", "no"),
        ("mirrorMode", "0"),
        ("printOrientation", "0"),
        ("dataSheet", "1"),
        ("repeatRemind", "no"),
        ("isFlagLabel", "no"),
        ("tailDirection", "3"),
        ("tailLength", "0.000"),
        ("labelType", "0"),
    ] {
        root.entry(key.to_owned())
            .or_insert_with(|| value.to_owned());
    }
    set(&mut root, "version", "1.3");
    let name = if project.name.trim().is_empty() {
        label_name
    } else {
        project.name.trim()
    };
    set(&mut root, "labelName", name);
    root.entry("internationalName".into())
        .or_insert_with(|| format!("en={name}"));
    if project.tag.trim().is_empty() {
        root.remove("labelStudioTag");
    } else {
        set(&mut root, "labelStudioTag", project.tag.trim());
    }
    set(&mut root, "labelWidth", mm(project.width));
    set(&mut root, "labelHeight", mm(project.height));
    if project.grid.count() > 1 {
        set(&mut root, "labelStudioGridColumns", project.grid.columns);
        set(&mut root, "labelStudioGridRows", project.grid.rows);
        set(&mut root, "labelStudioGridGapX", mm(project.grid.gap_x));
        set(&mut root, "labelStudioGridGapY", mm(project.grid.gap_y));
    }
    set(&mut root, "labelStudioShowGrid", project.grid.show_guides);
    if project.series > 0 {
        set(&mut root, "labelStudioSeries", project.series);
    }
    if let Some(column) = &project.copies_column {
        set(&mut root, "labelStudioCopiesColumn", column);
    }
    if let Some(exact) = project.data.as_ref().map(|d| d.exact_numbers()).filter(|e| !e.is_empty()) {
        set(&mut root, "labelStudioExactNumbers", serde_json::to_string(&exact).map_err(|e| e.to_string())?);
    }
    if project.edit_each {
        set(&mut root, "labelStudioEditEach", true);
    }
    if project.corner_radius_mm > 0. {
        set(
            &mut root,
            "labelStudioCornerRadius",
            mm(project.corner_radius_mm),
        );
    }
    // Weida stores darkness one below the number it shows (shown 8 = stored 7).
    set(
        &mut root,
        "printDarkness",
        project.print_darkness.clamp(1, 15) - 1,
    );
    set(
        &mut root,
        "printSpeed",
        if project.print_speed == 0 {
            255
        } else {
            project.print_speed
        },
    );
    set(&mut root, "gapLength", mm(project.gap_mm));
    set(&mut root, "printHorOffset", mm(project.offset_x));
    set(&mut root, "printVerOffset", mm(project.offset_y));
    set(
        &mut root,
        "currPageNo",
        project
            .data
            .as_ref()
            .map_or(1, |d| d.count().div_ceil(project.grid.count())),
    );
    if !root.contains_key("templateID") {
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        let hex = format!("{id:032X}");
        set(
            &mut root,
            "templateID",
            format!(
                "{}-{}-{}-{}-{}",
                &hex[0..8],
                &hex[8..12],
                &hex[12..16],
                &hex[16..20],
                &hex[20..32]
            ),
        );
    }
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<LPAPI>\n");
    write_fields(&mut out, &root);
    out.push_str("<Page>\n");
    for element in &project.elements {
        let tag = match element.kind {
            Kind::Text => "Text",
            Kind::Qr => "Qrcode",
            Kind::Barcode => "Barcode",
            Kind::Image => "Image",
            Kind::Logo => "Logo",
            Kind::Line => "Line",
            Kind::Rectangle => "Rect",
            Kind::Table => "Table",
            Kind::Time => "Time",
            Kind::ArcText => "ArcText",
        };
        let mut f = element.wdfx_meta.clone();
        for (key, value) in [
            ("antiColor", "no"),
            ("degreeLength", "3"),
            ("degreeOffset", "1"),
        ] {
            f.entry(key.to_owned()).or_insert_with(|| value.to_owned());
        }
        set(&mut f, "x", mm(element.x));
        set(&mut f, "y", mm(element.y));
        set(&mut f, "width", mm(element.width));
        set(&mut f, "height", mm(element.height));
        set(&mut f, "orientation", element.rotation % 360);
        set(
            &mut f,
            "printing",
            if element.printable { "yes" } else { "no" },
        );
        set(
            &mut f,
            "lockMovement",
            if element.locked { "yes" } else { "no" },
        );
        set(
            &mut f,
            "fontHeight",
            mm(element.font_mm * LINE_HEIGHT_PER_EM),
        );
        set(&mut f, "labelStudioFontEm", mm(element.font_mm));
        if element.kind.is_text() || element.kind == Kind::Table || element.human_readable {
            if !element.style.family.is_empty() {
                set(&mut f, "fontName", &element.style.family);
            }
            let bits = element.style.bold as u32 | (element.style.italic as u32) << 1;
            set(&mut f, "fontStyle", format!("0x{bits:x}"));
            set(
                &mut f,
                "horAlignment",
                match element.style.align {
                    Align::Left => 0,
                    Align::Center => 1,
                    Align::Right => 2,
                },
            );
            set(&mut f, "autoReturn", element.style.wrap as u8);
            if !element.style.fit {
                set(&mut f, "labelStudioFit", "false");
            }
            if (element.style.width_scale - 1.).abs() > 0.001 {
                set(
                    &mut f,
                    "labelStudioWidthScale",
                    format!("{:.3}", element.style.width_scale),
                );
            }
        }
        if !element.visible {
            set(&mut f, "labelStudioVisible", "false");
        }
        if let Some(group) = &element.group {
            set(&mut f, "labelStudioGroup", group);
        }
        if !element.name.is_empty() {
            set(&mut f, "labelStudioName", &element.name);
        }
        match element.kind {
            Kind::Barcode => {
                set(
                    &mut f,
                    "labelStudioBarcodeFormat",
                    serde_json::to_string(&element.barcode_format).map_err(|e| e.to_string())?,
                );
                if element.human_readable {
                    set(&mut f, "labelStudioHumanReadable", "true");
                }
            }
            Kind::Qr => {
                set(&mut f, "zoneSize", element.qr_margin);
                set(
                    &mut f,
                    "eccLevel",
                    match element.qr_ecc {
                        QrEcc::L => 0,
                        QrEcc::M => 1,
                        QrEcc::Q => 2,
                        QrEcc::H => 3,
                    },
                );
                if element.qr_version > 0 {
                    set(&mut f, "labelStudioQrVersion", element.qr_version);
                }
            }
            Kind::ArcText => set(&mut f, "labelStudioArcDegrees", element.arc_degrees),
            Kind::Rectangle | Kind::Line | Kind::Table => {
                set(&mut f, "labelStudioStroke", mm(element.stroke_mm));
                if element.kind == Kind::Rectangle {
                    if element.shape != ShapeKind::Rectangle {
                        set(
                            &mut f,
                            "labelStudioShape",
                            serde_json::to_string(&element.shape).map_err(|e| e.to_string())?,
                        );
                    }
                    if element.fill {
                        set(&mut f, "labelStudioFill", "true");
                    }
                }
            }
            _ => {}
        }
        if matches!(element.kind, Kind::Image | Kind::Logo) {
            let bytes = match element.embedded_image(&element.content) {
                Some(bytes) => bytes.to_vec(),
                None => std::fs::read(&element.content)
                    .map_err(|e| format!("Image {}: {e}", element.content))?,
            };
            if bytes.len() > 20_000_000 || image::load_from_memory(&bytes).is_err() {
                return Err(format!(
                    "Image {} is invalid or exceeds 20 MB",
                    element.content
                ));
            }
            let ext = match image::guess_format(&bytes).map_err(|e| e.to_string())? {
                image::ImageFormat::Png => "png",
                image::ImageFormat::Jpeg => "jpg",
                image::ImageFormat::Bmp => "bmp",
                _ => return Err("Unsupported embedded image format".into()),
            };
            set(
                &mut f,
                "content",
                format!("{ext}*****{}", STANDARD.encode(&bytes)),
            );
            set(&mut f, "contentType", 0);
            let name = Path::new(&element.content)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if !name.is_empty() {
                set(&mut f, "labelStudioImageName", name);
            }
        } else if let Some((column, index)) = project
            .data
            .as_ref()
            .and_then(|data| field_binding(&element.content, data))
        {
            let data = project.data.as_ref().expect("binding implies data");
            let first = data
                .rows
                .first()
                .and_then(|row| row.get(index))
                .cloned()
                .unwrap_or_default();
            set(&mut f, "content", first);
            set(&mut f, "contentType", 2);
            set(&mut f, "dataColumn", index + 1);
            set(&mut f, "dataColumnName", column);
        } else {
            set(&mut f, "content", &element.content);
            set(&mut f, "contentType", 0);
            if element.content.contains("{{") {
                set(&mut f, "labelStudioExpression", &element.content);
            }
        }
        out.push_str(&format!("<{tag}>\n"));
        write_fields(&mut out, &f);
        out.push_str(&format!("</{tag}>\n"));
    }
    out.push_str("</Page>\n");
    if let Some(data) = &project.data {
        let mut writer = csv::Writer::from_writer(Vec::new());
        writer
            .write_record(&data.headers)
            .map_err(|e| e.to_string())?;
        for row in &data.rows {
            writer.write_record(row).map_err(|e| e.to_string())?;
        }
        let bytes = writer.into_inner().map_err(|e| e.to_string())?;
        let name = if data.name.to_ascii_lowercase().ends_with(".csv") {
            data.name.clone()
        } else {
            format!("{}.csv", data.name)
        };
        out.push_str(&format!(
            "<dataFile>{}</dataFile>\n",
            escape_xml(&format!("{name}*****{}", STANDARD.encode(bytes)))
        ));
    }
    out.push_str("</LPAPI>\n");
    Ok(out)
}

pub fn save(path: &Path, project: &Project, label_name: &str) -> Result<(), String> {
    let xml = to_xml(project, label_name)?;
    crate::formats::write_atomic(path, xml.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn png() -> Vec<u8> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(3, 3, image::Rgba([10, 100, 220, 255]))
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        bytes.into_inner()
    }
    #[test]
    fn imports_supplied_weida_sample() {
        let Some(path) = crate::fixtures::path("wdfx/x2-50x15-batch.wdfx") else { return };
        let imported = load(&path).unwrap();
        let p = imported.project;
        assert_eq!((p.width, p.height), (50., 15.));
        assert_eq!(p.elements.len(), 5);
        assert_eq!(p.data.as_ref().unwrap().count(), 500);
        assert_eq!(p.elements[0].content, "{{URL}}");
        assert!(p.elements[1].style.bold);
        assert!(p.elements[2].image.is_some());
        // Text boxes sized by Weida line height keep descenders inside the box.
        let text = &p.elements[1];
        assert!(text.font_mm * LINE_HEIGHT_PER_EM <= text.height + 0.01);
    }
    #[test]
    fn imports_embedded_csv_and_field_binding() {
        let csv = STANDARD.encode("Code\nABC-1\nABC-2\n");
        let xml = format!("<LPAPI><labelName>Demo</labelName><labelWidth>50</labelWidth><labelHeight>15</labelHeight><Page><Qrcode><x>1</x><y>2</y><width>10</width><height>10</height><content>ABC-1</content><contentType>2</contentType><dataColumnName>Code</dataColumnName></Qrcode></Page><dataFile>demo.csv*****{csv}</dataFile></LPAPI>");
        let imported = parse(&xml).unwrap();
        assert_eq!(imported.project.width, 50.);
        assert_eq!(imported.project.elements[0].content, "{{Code}}");
        assert_eq!(imported.project.data.as_ref().unwrap().count(), 2);
    }
    #[test]
    fn roundtrip_preserves_every_typed_setting() {
        let mut project = Project::default();
        project.name = "Named label".into();
        project.tag = "warehouse".into();
        project.grid.columns = 2;
        project.grid.gap_x = 1.;
        project.print_darkness = 11;
        project.print_speed = 4;
        project.gap_mm = 2.5;
        project.copies_column = Some("URL".into());
        project.wdfx_meta.insert("gapType".into(), "1".into());
        project
            .wdfx_meta
            .insert("btNativeBase".into(), "x".repeat(1000));
        project.data = Some(std::sync::Arc::new(data::DataSource {
            source_rows: Vec::new(),
            exact: Vec::new(),
            name: "items.csv".into(),
            sheet: "Sheet1".into(),
            headers: vec!["URL".into()],
            rows: vec![vec!["https://a.test".into()], vec!["https://b.test".into()]],
        }));
        let mut qr = Element::new(Kind::Qr, "{{URL}}", 1., 1., 10., 10.);
        qr.qr_version = 5;
        qr.qr_ecc = QrEcc::H;
        qr.group = Some("g".into());
        qr.locked = true;
        let mut arc = Element::new(Kind::ArcText, "CURVE", 1., 1., 20., 10.);
        arc.arc_degrees = 200.;
        arc.rotation = 90;
        arc.style.italic = true;
        arc.style.align = Align::Right;
        arc.printable = false;
        let mut shape = Element::new(Kind::Rectangle, "", 1., 1., 5., 5.);
        shape.shape = ShapeKind::Chevron;
        shape.fill = true;
        shape.stroke_mm = 0.6;
        let mut bc = Element::new(Kind::Barcode, "123", 1., 1., 30., 8.);
        bc.barcode_format = BarcodeFormat::Code93;
        bc.human_readable = true;
        let mut img = Element::new(Kind::Image, "C:/gone/logo.png", 1., 1., 5., 5.);
        img.image = Some(EmbeddedImage {
            source: img.content.clone(),
            bytes: png(),
        });
        project.elements = vec![qr, arc, shape, bc, img];
        let xml = to_xml(&project, "Roundtrip").unwrap();
        assert!(
            !xml.contains("btNativeBase"),
            "bridge payload must not leak"
        );
        assert_eq!(
            xml.matches("*****").count(),
            2,
            "image stored once, plus data"
        );
        let p = parse(&xml).unwrap().project;
        assert_eq!(p.name, "Named label");
        assert_eq!(p.tag, "warehouse");
        assert_eq!((p.grid.columns, p.grid.gap_x), (2, 1.));
        assert_eq!((p.print_darkness, p.print_speed, p.gap_mm), (11, 4, 2.5));
        assert_eq!(p.copies_column.as_deref(), Some("URL"));
        assert_eq!(p.wdfx_meta.get("gapType").map(String::as_str), Some("1"));
        let (qr, arc, shape, bc, img) = (
            &p.elements[0],
            &p.elements[1],
            &p.elements[2],
            &p.elements[3],
            &p.elements[4],
        );
        assert_eq!(qr.content, "{{URL}}");
        assert_eq!((qr.qr_version, &qr.qr_ecc), (5, &QrEcc::H));
        assert_eq!(qr.group.as_deref(), Some("g"));
        assert!(qr.locked);
        assert_eq!((arc.arc_degrees, arc.rotation), (200., 90));
        assert!(arc.style.italic && !arc.printable);
        assert_eq!(arc.style.align, Align::Right);
        assert_eq!(
            (shape.shape, shape.fill, shape.stroke_mm),
            (ShapeKind::Chevron, true, 0.6)
        );
        assert_eq!(bc.barcode_format, BarcodeFormat::Code93);
        assert!(bc.human_readable);
        assert_eq!(img.image.as_ref().unwrap().bytes, png());
        assert_eq!(img.content, "logo.png");
        assert_eq!(p.data.unwrap().count(), 2);
    }
}
