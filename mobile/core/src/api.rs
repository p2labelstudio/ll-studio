//! The app's calls into the engine by name, with JSON arguments and results. New
//! features are added here without touching the JNI layer: Kotlin calls
//! `Core.call("catalog", "{…}")`.
use crate::engine::{pages, Doc, Engine};
use label_studio::{
    catalog, data,
    model::{Align, BarcodeFormat, Calibration, Element, ImageLook, ImageMode, Kind, Project, ShapeKind, VAlign, MAX_ELEMENTS},
    render,
};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn text<'a>(args: &'a Value, key: &str) -> &'a str {
    args.get(key).and_then(Value::as_str).unwrap_or("")
}
fn number(args: &Value, key: &str, default: f64) -> f64 {
    args.get(key).and_then(Value::as_f64).unwrap_or(default)
}
fn flag(args: &Value, key: &str) -> bool {
    args.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn fresh(project: Project) -> Doc {
    Doc::new(project, None, true)
}

impl Engine {
    pub fn call(&mut self, method: &str, args: &Value) -> Result<Value, String> {
        match method {
            "library_status" => Ok(json!({ "warning": self.library.warning() })),
            // A remote change may arrive after the person started editing or
            // opened a different label. Recheck both under the engine lock.
            "refresh_open" => {
                let id = text(args, "id");
                if self.doc.as_ref().is_some_and(|doc| !doc.dirty && doc.id.as_deref() == Some(id)) {
                    self.open(id)
                } else {
                    Ok(Value::Null)
                }
            }
            // ---------------- ready-made templates ----------------
            "catalog" => Ok(self.catalog(text(args, "query"), text(args, "category"))),
            "catalog_thumb" => self.catalog_thumb(text(args, "id")).map(|p| json!({ "path": p.to_string_lossy() })),
            "catalog_open" => {
                let entry = catalog::find(text(args, "id")).ok_or("That template is not in this version of the app")?;
                self.doc = Some(fresh(entry.build()));
                self.info()
            }

            // ---------------- what a QR code says (Wi-Fi, contact, link…) ----------------
            "qr_content" => {
                let q: label_studio::qr_content::QrContent = serde_json::from_value(args.clone()).map_err(|_| "Choose what the code should do".to_string())?;
                q.text().map(|t| json!({ "text": t }))
            }

            // ---------------- fonts on this phone ----------------
            "fonts_installed" => serde_json::to_value(label_studio::fontlib::installed()).map_err(|e| e.to_string()),
            "font_remove" => label_studio::fontlib::remove(text(args, "family")).map(|_| Value::Null),
            "font_import" => label_studio::fontlib::import(Path::new(text(args, "path"))).map(|f| json!(f)),

            // ---------------- borders ----------------
            "borders" => Ok(json!({
                "categories": label_studio::borders::CATEGORIES,
                "styles": label_studio::borders::BorderStyle::ALL.iter().map(|s| json!({ "id": s.id(), "name": s.name(), "category": s.category() })).collect::<Vec<_>>(),
            })),
            "border_thumb" => self.border_thumb(text(args, "id")).map(|p| json!({ "path": p.to_string_lossy() })),

            // ---------------- the library ----------------
            "favourite" => self.library.set_favourite(text(args, "id"), flag(args, "on")).map(|_| Value::Null),
            "cloud" => self.library.set_cloud(text(args, "id"), flag(args, "on")).map(|_| Value::Null),
            // The newest label, for "pick up where you left off".
            "recent" => Ok(self.list("").as_array().and_then(|a| a.first().cloned()).unwrap_or(Value::Null)),
            // Writes a label as a file to share: `kind` "lsp" (the label itself) or "png".
            // The open label as one self-contained text (data and pictures included), to
            // print on another device's printer.
            // The open label as JSON; `answers` fills its {{ask:Name}} fields (for a print sent elsewhere).
            "project_json" => {
                let p = &self.doc()?.project;
                let answers: std::collections::BTreeMap<String, String> = args
                    .get("answers")
                    .and_then(Value::as_object)
                    .map(|a| a.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string())).collect())
                    .unwrap_or_default();
                let p = if answers.is_empty() { p.clone() } else { label_studio::data::answer_asks(p, &answers) };
                serde_json::to_string(&p).map(Value::String).map_err(|e| e.to_string())
            }
            "export" => self.export(text(args, "id"), text(args, "kind")).map(|p| json!({ "path": p.to_string_lossy() })),
            // The open label's pages (0-based) as png, jpg (a file each) or one pdf.
            "export_open" => {
                let wanted: Vec<usize> = args
                    .get("pages")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(Value::as_u64).map(|n| n as usize).collect())
                    .unwrap_or_default();
                let project = self.doc()?.project.clone();
                let total = crate::engine::pages(&project);
                let pages: Vec<usize> = if wanted.is_empty() { vec![0] } else { wanted.into_iter().filter(|&n| n < total).collect() };
                // The copies column counts here as in a print: 0 leaves a record out.
                let (project, pages) = label_studio::print_plan::export(&project, &pages, text(args, "kind") != "pdf")?;
                let paths = self.pictures(&project, &pages, text(args, "kind"))?;
                Ok(json!({ "paths": paths.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>() }))
            }

            // ---------------- unsaved work ----------------
            "keep_draft" => self.keep_draft(&args["place"]).map(|_| Value::Null),
            "close" => {
                self.close();
                Ok(Value::Null)
            }
            "resume" => self.resume(),
            // Sheets and labels a run through `pages` makes, before copies.
            "print_totals" => {
                let pages: Vec<usize> = args["pages"].as_array().map(|a| a.iter().filter_map(Value::as_u64).map(|n| n as usize).collect()).unwrap_or_default();
                // The open label, or one another device sent (`project`).
                let sent: Option<Project> = args.get("project").and_then(Value::as_str).map(serde_json::from_str).transpose().map_err(|e| e.to_string())?;
                let project = match &sent {
                    Some(p) => p,
                    None => &self.doc()?.project,
                };
                let (sheets, labels) = label_studio::print_plan::totals(project, &pages);
                Ok(json!({ "sheets": sheets, "labels": labels.min(i32::MAX as usize), "problem": label_studio::print_plan::problem(project, &pages) }))
            }
            // Keeps what a print makes as it is now, starts it in parts (the options of
            // `encode`), and ends it.
            "print_freeze" => self.freeze_run(args).map(|(run, labels)| json!({ "run": run, "labels": labels })),
            "print_start" => self.start_run(args).map(|(run, labels)| json!({ "run": run, "labels": labels })),
            "print_end" => {
                self.end_run(args["run"].as_u64().unwrap_or(0));
                Ok(Value::Null)
            }
            // The objects the last drawn page had to leave out, and why.
            "page_problems" => Ok(json!(self.problems.borrow().iter().map(|(element, text)| json!({ "element": element, "text": text })).collect::<Vec<_>>())),
            // What may spoil the labels of a run through `pages`; an entry with `stop` is a record
            // that cannot print. `record` is its place in the sheet.
            "print_check" => {
                let pages: Vec<usize> = args["pages"].as_array().map(|a| a.iter().filter_map(Value::as_u64).map(|n| n as usize).collect()).unwrap_or_default();
                let project = &self.doc()?.project;
                let answers = args["answers"].as_object().map(|a| a.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string())).collect()).unwrap_or_default();
                let project = data::answer_asks(project, &answers);
                // An unreadable quantity has its own message.
                let Ok((project, pages)) = label_studio::print_plan::expand(&project, &pages) else { return Ok(json!([])) };
                let num = |k: &str, d: f64| args[k].as_f64().unwrap_or(d) as f32;
                let calibration = Calibration { x: project.offset_x + num("offset_x", 0.), y: project.offset_y + num("offset_y", 0.), scale: 100. };
                let printing = label_studio::print_check::Printing::new(num("dpi", 203.) as u32, calibration);
                // The screen waits for this: a long sheet is looked at as far as that takes it.
                let found = label_studio::print_check::check_run(&project, &pages, &self.font, printing, std::time::Duration::from_millis(400), &Default::default());
                let entry = |w: &label_studio::print_check::Warning, stop: bool| json!({ "element": w.element, "text": w.text, "record": w.record, "stop": stop });
                Ok(json!(found.stop.iter().map(|w| entry(w, true)).chain(found.warnings.iter().map(|w| entry(w, false))).collect::<Vec<_>>()))
            }
            // This phone's short date, for spreadsheets that use "the system's date".
            "short_date" => {
                label_studio::numfmt::set_short_date(text(args, "pattern"));
                Ok(Value::Null)
            }

            // ---------------- starting a label ----------------
            "create" => {
                let round = flag(args, "round");
                let columns = (number(args, "columns", 1.) as u8).clamp(1, 6);
                let gap = (number(args, "gap_x", 0.) as f32).clamp(0., 30.);
                let one = (number(args, "width", 50.) as f32).clamp(5., 310.);
                let height = if round { one } else { (number(args, "height", 30.) as f32).clamp(5., 1000.) };
                let mut p = Project {
                    name: text(args, "name").to_string(),
                    width: one * columns as f32 + gap * (columns as f32 - 1.),
                    height,
                    elements: Vec::new(),
                    series: number(args, "series", 0.) as u32,
                    ..Default::default()
                };
                if p.name.trim().is_empty() {
                    p.name = "New label".into();
                }
                p.grid.columns = columns;
                p.grid.gap_x = gap;
                p.edit_each = columns > 1 && flag(args, "edit_each");
                if round && columns == 1 {
                    p.corner_radius_mm = one / 2.;
                }
                p.validate()?;
                self.doc = Some(fresh(p));
                self.info()
            }
            // A label that is one picture (a photo, a PDF page, a scanned label).
            "create_from_image" => {
                let (w, h) = (number(args, "width", 50.) as f32, number(args, "height", 30.) as f32);
                let p = Project { name: text(args, "name").to_string(), width: w.clamp(5., 310.), height: h.clamp(5., 1000.), elements: Vec::new(), ..Default::default() };
                p.validate()?;
                self.doc = Some(fresh(p));
                let i = self.add_image(Path::new(text(args, "path")), text(args, "name"))?;
                let (w, h) = { let p = &self.doc()?.project; (p.width, p.height) };
                let p = self.edit()?;
                let e = &mut p.elements[i];
                // Fill the label, keeping the picture's proportions.
                let ratio = e.height / e.width.max(0.01);
                let (mut ew, mut eh) = (w, w * ratio);
                if eh > h {
                    eh = h;
                    ew = h / ratio.max(0.001);
                }
                (e.x, e.y, e.width, e.height) = ((w - ew) / 2., (h - eh) / 2., ew, eh);
                if let Some(chosen) = look(text(args, "mode")) {
                    e.image_look = chosen;
                }
                self.info()
            }

            // ---------------- objects ----------------
            "add" => self.add_object(args).map(|i| json!(i)),
            // A picture file, on the label `section`; `size` is its share of the label.
            "add_image" => self.place_image(Path::new(text(args, "path")), text(args, "name"), number(args, "section", 0.) as usize, number(args, "size", 0.6) as f32).map(|i| json!(i)),
            // Copies the first label's objects into every other section of a multi-up label.
            "fill_across" => {
                let p = &self.doc()?.project;
                let count = p.grid.count();
                if count < 2 {
                    return Err("This label has one section".into());
                }
                let first = p.grid.cell(p.width, p.height, 0);
                let cells: Vec<_> = (1..count).map(|i| p.grid.cell(p.width, p.height, i)).collect();
                let originals: Vec<Element> = p.elements.iter().filter(|e| p.grid.cell_at(p.width, p.height, e.x + e.width / 2., e.y + e.height / 2.) == 0).cloned().collect();
                if originals.len() * count > MAX_ELEMENTS {
                    return Err("Too many objects to copy across".into());
                }
                let p = self.edit()?;
                p.elements = originals.clone();
                for cell in cells {
                    for mut e in originals.iter().cloned() {
                        e.x += cell.x - first.x;
                        e.y += cell.y - first.y;
                        e.native = None;
                        p.elements.push(e);
                    }
                }
                Ok(Value::Null)
            }
            // Moves an object one step up or down the stack.
            "step" => {
                let i = number(args, "index", 0.) as usize;
                let up = flag(args, "up");
                let len = self.doc()?.project.elements.len();
                let j = if up { i + 1 } else { i.wrapping_sub(1) };
                if i >= len || j >= len {
                    return Ok(json!(i.min(len.saturating_sub(1))));
                }
                self.edit()?.elements.swap(i, j);
                Ok(json!(j))
            }
            // Aligns an object on the label: "left", "hcentre", "right", "top", "vcentre", "bottom".
            "align" => {
                let i = number(args, "index", 0.) as usize;
                // Within the label (cell) the object sits on, for labels across.
                let cell = {
                    let p = &self.doc()?.project;
                    let e = p.elements.get(i).ok_or("No such object")?;
                    p.grid.cell(p.width, p.height, p.grid.cell_at(p.width, p.height, e.x + e.width / 2., e.y + e.height / 2.))
                };
                let p = self.edit()?;
                let e = p.elements.get_mut(i).ok_or("No such object")?;
                match text(args, "to") {
                    "left" => e.x = cell.x + 0.5,
                    "hcentre" => e.x = cell.x + (cell.width - e.width) / 2.,
                    "right" => e.x = cell.x + cell.width - e.width - 0.5,
                    "top" => e.y = cell.y + 0.5,
                    "vcentre" => e.y = cell.y + (cell.height - e.height) / 2.,
                    "bottom" => e.y = cell.y + cell.height - e.height - 0.5,
                    _ => return Err("Unknown alignment".into()),
                }
                Ok(Value::Null)
            }

            // ---------------- data ----------------
            "data_sheets" => {
                let path = Path::new(text(args, "path"));
                let sheets = if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv") || e.eq_ignore_ascii_case("txt")) { Vec::new() } else { data::sheets(path)? };
                Ok(json!(sheets))
            }
            // Headers and the first rows of a file, before it is attached.
            "data_preview" => {
                let source = data::load(Path::new(text(args, "path")), number(args, "sheet", 0.) as usize)?;
                Ok(json!({ "name": source.name, "sheet": source.sheet, "headers": source.headers, "records": source.count(), "rows": source.rows.iter().take(8).collect::<Vec<_>>() }))
            }
            // Attaches a file: `sheet`, `columns` to keep (all when empty), `copies_column`.
            "data_attach" => {
                let mut source = data::load(Path::new(text(args, "path")), number(args, "sheet", 0.) as usize)?;
                if let Some(name) = args.get("name").and_then(Value::as_str).filter(|n| !n.is_empty()) {
                    source.name = name.to_string();
                }
                let copies = text(args, "copies_column").to_string();
                let keep: Vec<String> = args.get("columns").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
                if !keep.is_empty() {
                    let at: Vec<usize> = source.headers.iter().enumerate().filter(|(_, h)| keep.contains(h) || **h == copies).map(|(i, _)| i).collect();
                    if at.is_empty() {
                        return Err("Choose at least one column".into());
                    }
                    source.headers = at.iter().map(|i| source.headers[*i].clone()).collect();
                    source.exact.retain(|e| source.headers.contains(&e.column));
                    source.rows = source.rows.iter().map(|r| at.iter().map(|i| r.get(*i).cloned().unwrap_or_default()).collect()).collect();
                }
                source.validate()?;
                let count = source.count();
                let headers = source.headers.clone();
                let p = self.edit()?;
                p.data = Some(std::sync::Arc::new(source));
                p.copies_column = (!copies.is_empty()).then_some(copies);
                p.series = 0;
                Ok(json!({ "records": count, "headers": headers }))
            }
            // Finds labels by what they hold: `query` words (all must appear, any case) in a
            // record's data or in the text printed on it. Exact matches (a scanned code)
            // come first; a plain number also offers that label. No query lists every label
            // with its main values (the record list).
            "find_records" => Ok(find_records(&self.doc()?.project, text(args, "query"))),
            // The attached data as a document, to keep in the data-file list.
            "data_export" => Ok(self.doc()?.project.data.as_ref().map_or(Value::Null, |d| json!({ "name": d.name, "sheet": d.sheet, "headers": d.headers, "rows": d.rows, "exact": d.exact }))),
            // Attaches a kept data file (the document `data_export` made).
            "data_attach_value" => {
                let v = &args["data"];
                let strings = |v: &Value| v.as_array().map(|a| a.iter().map(|c| c.as_str().unwrap_or("").to_string()).collect::<Vec<_>>()).unwrap_or_default();
                let source = data::DataSource {
                    source_rows: Vec::new(),
                    exact: serde_json::from_value(v["exact"].clone()).unwrap_or_default(),
                    name: v["name"].as_str().unwrap_or("Data").to_string(),
                    sheet: v["sheet"].as_str().unwrap_or("").to_string(),
                    headers: strings(&v["headers"]),
                    rows: v["rows"].as_array().map(|r| r.iter().map(&strings).collect()).unwrap_or_default(),
                };
                source.validate()?;
                let count = source.count();
                let p = self.edit()?;
                p.data = Some(std::sync::Arc::new(source));
                p.series = 0;
                Ok(json!({ "records": count }))
            }
            // A text object per column, stacked, to start a data label quickly; `barcode`
            // names a column printed as a barcode (Code 128, with its text) along the bottom.
            "data_fields" => {
                let p = &self.doc()?.project;
                let Some(source) = &p.data else { return Err("Attach data first".into()) };
                let code = text(args, "barcode").to_string();
                let code = (!code.is_empty() && source.headers.contains(&code)).then_some(code);
                // Every code gets the same width, so the shortest has the widest bars: it sets
                // the margins, ten bars on each side.
                let column = code.as_ref().and_then(|c| source.headers.iter().position(|h| h == c));
                let codes: Vec<&str> = column.map(|i| source.rows.iter().filter_map(|r| r.get(i)).map(|v| v.as_str()).filter(|v| !v.trim().is_empty()).collect()).unwrap_or_default();
                let clear = |w: f32| codes.iter().map(|v| clear_space(v, w)).fold(if codes.is_empty() { clear_space("", w) } else { 0. }, f32::max);
                let headers: Vec<String> = source
                    .headers
                    .iter()
                    .filter(|h| Some(*h) != p.copies_column.as_ref() && Some(*h) != code.as_ref())
                    .take(8)
                    .cloned()
                    .collect();
                let (w, h) = (p.grid.cell(p.width, p.height, 0).width, p.height);
                // With a barcode, the text gets the top 58% and the barcode the rest.
                let text_h = if code.is_some() { h * 0.58 } else { h };
                let row = ((text_h - 2.) / headers.len().max(1) as f32).clamp(2., 8.);
                let side = clear(w);
                let p = self.edit()?;
                for (i, header) in headers.iter().enumerate() {
                    let mut e = Element::new(Kind::Text, format!("{{{{{header}}}}}"), 1.5, 1. + i as f32 * row, (w - 3.).max(2.), row * 0.9);
                    e.font_mm = (row * 0.68).clamp(1.4, 6.);
                    e.style.valign = VAlign::Middle;
                    e.style.bold = i == 0;
                    p.elements.push(e);
                }
                if let Some(code) = code {
                    let top = 1. + headers.len() as f32 * row + 0.5;
                    let mut e = Element::new(Kind::Barcode, format!("{{{{{code}}}}}"), side, top, (w - 2. * side).max(4.), (h - top - 1.).max(4.));
                    e.human_readable = true;
                    e.font_mm = ((h - top) * 0.16).clamp(1.6, 3.);
                    p.elements.push(e);
                }
                Ok(Value::Null)
            }
            // The content of one object on one label, for the series preview.
            "resolved" => {
                let p = &self.doc()?.project;
                let e = p.elements.get(number(args, "index", 0.) as usize).ok_or("No such object")?;
                let page = number(args, "page", 0.) as usize;
                Ok(json!(render::resolved_content(p, e, page).unwrap_or(None)))
            }

            // ---------------- output ----------------
            // The values the open label asks for at print ({{ask:Name=default}}).
            "asks" => Ok(json!(label_studio::data::asks(&self.doc()?.project)
                .into_iter()
                .map(|(name, default)| json!({ "name": name, "default": default }))
                .collect::<Vec<_>>())),
            // The open label as it prints, as a PNG file (`page`, `dpi`); returns its path.
            "snapshot" => {
                let dpi = number(args, "dpi", 203.) as f32;
                let page = number(args, "page", 0.) as usize;
                let p = &self.doc()?.project;
                let img = render::render_row(p, Calibration::default(), dpi.clamp(72., 600.), &self.font, false, page.min(pages(p) - 1))?;
                let dir = self.cache.join("share");
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                let path = dir.join(format!("{}.png", safe_name(&p.name)));
                img.save(&path).map_err(|e| e.to_string())?;
                Ok(json!({ "path": path.to_string_lossy() }))
            }
            _ => Err(format!("Unknown engine call “{method}”")),
        }
    }

    fn catalog(&self, query: &str, category: &str) -> Value {
        let all = catalog::entries();
        let categories: Vec<Value> = catalog::CATEGORIES
            .iter()
            .map(|c| {
                let count = all.iter().filter(|e| if c.id == "popular" { e.popular } else { e.category == c.id }).count();
                json!({ "id": c.id, "name": c.name, "icon": c.icon, "count": count })
            })
            .collect();
        let templates: Vec<Value> = all
            .iter()
            .filter(|e| match category {
                "" => true,
                "popular" => e.popular,
                c => e.category == c,
            })
            .filter(|e| e.matches(query))
            .map(|e| json!({ "id": e.id, "name": e.name, "category": e.category, "width": e.width, "height": e.height, "size": e.size_label(), "round": e.round, "popular": e.popular }))
            .collect();
        json!({ "categories": categories, "templates": templates })
    }

    /// Thumbnail of a ready-made template, drawn once and kept in the cache.
    /// A picture of a border style for the gallery, drawn once and kept.
    fn border_thumb(&self, id: &str) -> Result<PathBuf, String> {
        let style = label_studio::borders::BorderStyle::from_id(id).ok_or("Unknown border")?;
        let dir = self.cache.join("borders-v1");
        let path = dir.join(format!("{id}.png"));
        if path.exists() {
            return Ok(path);
        }
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let mut e = Element::new(Kind::Rectangle, "", 1., 1., 48., 28.);
        e.shape = ShapeKind::Border(style);
        e.stroke_mm = style.stroke_mm();
        let project = Project { width: 50., height: 30., elements: vec![e], ..Default::default() };
        let image = render::render_preview_row(&project, Calibration::default(), 203., &self.font, false, 0)?;
        let part = dir.join(format!("{id}.part"));
        image.save_with_format(&part, image::ImageFormat::Png).map_err(|e| e.to_string())?;
        std::fs::rename(&part, &path).map_err(|e| e.to_string())?;
        Ok(path)
    }

    fn catalog_thumb(&self, id: &str) -> Result<PathBuf, String> {
        let dir = self.cache.join("catalog-v1");
        let path = dir.join(format!("{id}.png"));
        if path.exists() {
            return Ok(path);
        }
        let entry = catalog::find(id).ok_or("No such template")?;
        let project = entry.build();
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let longest = project.width.max(project.height).max(1.);
        let dpi = (420. / longest * 25.4).clamp(72., 300.);
        let image = [dpi, 203., 300.]
            .into_iter()
            .filter(|d| *d >= dpi)
            .find_map(|d| render::render_preview_row(&project, Calibration::default(), d, &self.font, false, 0).ok())
            .ok_or("Template cannot be drawn")?;
        let k = (420. / image.width().max(image.height()) as f32).min(1.);
        let (w, h) = ((image.width() as f32 * k).round().max(1.) as u32, (image.height() as f32 * k).round().max(1.) as u32);
        let small = image::imageops::resize(&image, w, h, image::imageops::FilterType::Triangle);
        // Written under another name first so a half-written file is never shown.
        let part = dir.join(format!("{id}.part"));
        small.save_with_format(&part, image::ImageFormat::Png).map_err(|e| e.to_string())?;
        std::fs::rename(&part, &path).map_err(|e| e.to_string())?;
        Ok(path)
    }

    fn export(&self, id: &str, kind: &str) -> Result<PathBuf, String> {
        let meta = self.library.get(id).ok_or("No such label")?;
        let dir = self.cache.join("share");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let name = safe_name(&meta.name);
        if matches!(kind, "png" | "jpg" | "pdf") {
            // A PDF holds every label, like the print; a picture shows the first one that prints.
            let project = self.library.load(id)?;
            let all: Vec<usize> = (0..crate::engine::pages(&project)).collect();
            let (project, pages) = label_studio::print_plan::export(&project, &all, kind != "pdf")?;
            return self.pictures(&project, if kind == "pdf" { &pages } else { &pages[..1] }, kind)?.into_iter().next().ok_or_else(|| "Nothing to export".into());
        }
        let path = dir.join(format!("{name}.lsp"));
        std::fs::copy(self.library.project_path(id), &path).map_err(|e| e.to_string())?;
        Ok(path)
    }

    /// Pages of a label as 300 dpi PNG or JPG files (name-001… for several), or one PDF
    /// at the label's real size, in the share folder.
    fn pictures(&self, project: &Project, pages: &[usize], kind: &str) -> Result<Vec<PathBuf>, String> {
        if pages.is_empty() {
            return Err("Nothing to export".into());
        }
        let most = if kind == "pdf" { 500 } else { 100 };
        if pages.len() > most {
            return Err(format!("This makes {} pages. Open the label and export up to {most} at a time", pages.len()));
        }
        let dir = self.cache.join("share");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let name = safe_name(&project.name);
        if kind == "pdf" {
            let (a, b) = (pages[0], pages[pages.len() - 1]);
            if b < a || b - a + 1 != pages.len() {
                return Err("A PDF takes consecutive labels".into());
            }
            let path = dir.join(format!("{name}.pdf"));
            label_studio::pdf_export::export(&path, project, Calibration::default(), &self.font, a + 1, b + 1)?;
            return Ok(vec![path]);
        }
        let ext = match kind {
            "png" => "png",
            "jpg" => "jpg",
            _ => return Err(format!("Cannot export as {kind}")),
        };
        // All with the moment the export began, like a print.
        let _clock = label_studio::clock::stop_at(label_studio::clock::now());
        let mut out = Vec::new();
        for (i, &page) in pages.iter().enumerate() {
            // As it prints: an object marked "do not print" stays out.
            let img = render::render_row(project, Calibration::default(), 300., &self.font, false, page)
                .or_else(|_| render::render_row(project, Calibration::default(), 203., &self.font, false, page))?;
            let path = if pages.len() == 1 { dir.join(format!("{name}.{ext}")) } else { dir.join(format!("{name}-{:03}.{ext}", i + 1)) };
            render::save_picture(&img, &path)?;
            out.push(path);
        }
        Ok(out)
    }

    /// Adds an object: `kind`, and for some kinds `content`, `rows`, `columns`.
    fn add_object(&mut self, args: &Value) -> Result<usize, String> {
        let p = &self.doc()?.project;
        if p.elements.len() >= MAX_ELEMENTS {
            return Err("This label already holds the maximum number of objects".into());
        }
        // New objects go into the section being edited (the first unless told).
        let section = (number(args, "section", 0.) as usize).min(p.grid.count().saturating_sub(1));
        let cell = p.grid.cell(p.width, p.height, section);
        let (w, h) = (cell.width, cell.height);
        let fit = |v: f32, max: f32| v.min(max - 2.).max(1.5);
        let content = args.get("content").and_then(Value::as_str);
        let centred = |mut e: Element| {
            e.x = cell.x + ((w - e.width) / 2.).max(0.5);
            e.y = cell.y + ((h - e.height) / 2.).max(0.5);
            e
        };
        let shape = |kind: ShapeKind, ratio: f32| {
            let side = fit(w.min(h) * 0.6, w.min(h));
            let mut e = Element::new(Kind::Rectangle, "", 0., 0., side, (side * ratio).max(1.));
            e.shape = kind;
            e.stroke_mm = 0.4;
            e
        };
        let line_text = |s: &str| {
            let mut e = Element::new(Kind::Text, s, 0., 0., fit(w * 0.7, w), fit((h * 0.22).clamp(3., 9.), h));
            e.font_mm = (e.height * 0.8).clamp(1.5, 8.);
            e.style.valign = VAlign::Middle;
            e
        };
        let e = match text(args, "kind") {
            "barcode" => {
                let mut e = Element::new(Kind::Barcode, content.unwrap_or("123456789012"), 0., 0., fit(w * 0.8, w), fit(h * 0.45, h));
                e.human_readable = true;
                e.font_mm = 2.2;
                e.style.align = Align::Center;
                if let Some(f) = args.get("format").and_then(|f| serde_json::from_value::<BarcodeFormat>(f.clone()).ok()) {
                    e.barcode_format = f;
                }
                e
            }
            "qr" => {
                let side = fit(w.min(h) * 0.6, w.min(h));
                let mut e = Element::new(Kind::Qr, content.unwrap_or("https://example.com"), 0., 0., side, side);
                e.qr_margin = 4;
                e
            }
            "rect" => shape(ShapeKind::Rectangle, 0.7),
            "rounded" => shape(ShapeKind::RoundedRectangle, 0.7),
            "ellipse" => shape(ShapeKind::Ellipse, 1.),
            "triangle" => shape(ShapeKind::Triangle, 0.9),
            "arrow" => shape(ShapeKind::Arrow, 0.6),
            "chevron" => shape(ShapeKind::Chevron, 0.8),
            // A border follows the label edge: one per label of a multi-up label
            // (`scope` "each", the default) or one around all of them ("all").
            "border" | "border_round" | "border_bold" | "border_double" => {
                use label_studio::borders::BorderStyle;
                let style = match text(args, "kind") {
                    "border_round" => BorderStyle::Rounded,
                    "border_bold" => BorderStyle::SolidThick,
                    "border_double" => BorderStyle::Double,
                    _ => BorderStyle::from_id(text(args, "style")).unwrap_or(BorderStyle::SolidThin),
                };
                let (page_w, page_h, grid) = (p.width, p.height, p.grid);
                let all = text(args, "scope") == "all" || grid.count() < 2;
                let boxes: Vec<_> = if all {
                    vec![(0., 0., page_w, page_h)]
                } else {
                    (0..grid.count()).map(|i| grid.cell(page_w, page_h, i)).map(|c| (c.x, c.y, c.width, c.height)).collect()
                };
                if p.elements.len() + boxes.len() > MAX_ELEMENTS {
                    return Err("This label already holds the maximum number of objects".into());
                }
                let inset = 0.8;
                let p = self.edit()?;
                for (i, (x, y, bw, bh)) in boxes.into_iter().enumerate() {
                    let mut e = Element::new(Kind::Rectangle, "", x + inset, y + inset, (bw - 2. * inset).max(2.), (bh - 2. * inset).max(2.));
                    e.shape = ShapeKind::Border(style);
                    e.stroke_mm = style.stroke_mm();
                    e.name = "Border".into();
                    // Under everything else, so text stays on top.
                    p.elements.insert(i, e);
                }
                return Ok(0);
            }
            "line" => centred(Element::new(Kind::Line, "", 0., 0., fit(w * 0.8, w), 0.6)),
            "vline" => centred(Element::new(Kind::Line, "", 0., 0., 0.6, fit(h * 0.8, h))),
            "date" => line_text(content.unwrap_or("%d-%m-%Y")).tap(|e| e.kind = Kind::Time),
            "time" => line_text(content.unwrap_or("%H:%M")).tap(|e| e.kind = Kind::Time),
            "arc" => {
                let side = fit(w.min(h * 2.) * 0.8, w);
                let mut e = Element::new(Kind::ArcText, content.unwrap_or("CURVED TEXT"), 0., 0., side, fit(side * 0.5, h));
                e.font_mm = (side * 0.09).clamp(1.6, 8.);
                e.arc_degrees = 140.;
                e
            }
            "table" => {
                let rows = (number(args, "rows", 2.) as usize).clamp(1, 20);
                let columns = (number(args, "columns", 2.) as usize).clamp(1, 10);
                let grid = vec![vec![""; columns].join("\t"); rows].join("\n");
                let mut e = Element::new(Kind::Table, grid, 0., 0., fit(w * 0.9, w), fit((rows as f32 * 5.).min(h * 0.8), h));
                e.font_mm = (e.height / rows as f32 * 0.55).clamp(1.4, 5.);
                e.stroke_mm = 0.25;
                e
            }
            // Numbered labels: text or a barcode that counts up on each label.
            "serial" => line_text(content.unwrap_or("{{count:n,001}}")),
            "serial_barcode" => {
                let mut e = Element::new(Kind::Barcode, content.unwrap_or("{{count:n,001}}"), 0., 0., fit(w * 0.8, w), fit(h * 0.45, h));
                e.human_readable = true;
                e.font_mm = 2.2;
                e.style.align = Align::Center;
                e
            }
            // A black-and-white emoji, drawn with the Noto Emoji font from the font library.
            "emoji" => {
                let side = fit(w.min(h) * 0.5, w.min(h));
                let mut e = Element::new(Kind::Text, content.unwrap_or("🙂"), 0., 0., side, side);
                e.font_mm = side * 0.8;
                e.style.family = "Noto Emoji".into();
                e.style.align = Align::Center;
                e.style.valign = VAlign::Middle;
                e.name = "Emoji".into();
                e
            }
            _ => line_text(content.unwrap_or("Text")),
        };
        let e = free_place(centred(e), &self.doc()?.project.elements, &cell);
        let keep_series = flag(args, "keep_series");
        let p = self.edit()?;
        // The wizard's own number of labels stays, one included.
        if p.series < 2 && !keep_series && p.data.is_none() && e.content.contains("{{count:") {
            p.series = 10;
        }
        p.elements.push(e);
        Ok(p.elements.len() - 1)
    }
}

trait Tap: Sized {
    fn tap(mut self, f: impl FnOnce(&mut Self)) -> Self {
        f(&mut self);
        self
    }
}
impl Tap for Element {}

fn image_mode(name: &str) -> Option<ImageMode> {
    Some(match name {
        "original" => ImageMode::Original,
        "bw" => ImageMode::Threshold,
        "photo" | "photo_bold" => ImageMode::Dither,
        "dots" => ImageMode::Dots,
        _ => return None,
    })
}

/// A print look by name: "bw", "photo", "photo_bold", "dots", "original".
pub(crate) fn look(name: &str) -> Option<ImageLook> {
    let mode = image_mode(name)?;
    Some(ImageLook { mode, contrast: if name == "photo_bold" { 35 } else { 0 }, ..Default::default() })
}

fn safe_name(name: &str) -> String {
    let cleaned: String = name.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '_' }).collect();
    let cleaned = cleaned.trim();
    if cleaned.is_empty() { "label".into() } else { cleaned.chars().take(60).collect() }
}

/// See the `find_records` call (the search is shared with the desktop: `records::find`).
fn find_records(p: &Project, query: &str) -> Value {
    let found = label_studio::records::find(p, query);
    let results: Vec<Value> = found
        .results
        .into_iter()
        .map(|f| json!({ "page": f.page, "cells": f.cells, "text": f.text, "exact": f.exact, "number": f.number }))
        .collect();
    json!({ "results": results, "total": found.total, "pages": found.pages })
}

/// Clear space left and right of a barcode `w` mm wide with its margins: scanners need ten
/// bars' width on each side.
fn clear_space(content: &str, w: f32) -> f32 {
    let bars = label_studio::render::barcode_modules(&BarcodeFormat::Code128, content).map_or(100., |n| n as f32);
    (w * 10. / (bars + 20.)).clamp(1.5, w / 4.)
}

/// Where a new object lands: in the middle when that is free, else in the free place nearest
/// to it, below what is there rather than above, made smaller if it only fits so. On a full
/// label it goes where it covers least.
pub(crate) fn free_place(e: Element, others: &[Element], cell: &label_studio::model::GridCell) -> Element {
    // A border or a background fills the label and leaves its inside free.
    let taken: Vec<&Element> = others.iter().filter(|o| o.width * o.height < cell.width * cell.height * 0.7).collect();
    // With a little air between objects.
    const GAP: f32 = 0.8;
    let covered = |x: f32, y: f32, w: f32, h: f32| -> f32 {
        taken.iter().map(|o| ((x + w).min(o.x + o.width + GAP) - x.max(o.x - GAP)).max(0.) * ((y + h).min(o.y + o.height + GAP) - y.max(o.y - GAP)).max(0.)).sum()
    };
    let mut best = (covered(e.x, e.y, e.width, e.height), e.clone());
    let mut full_size = None;
    if best.0 <= 0. {
        return e;
    }
    for scale in [1f32, 0.8, 0.6] {
        let (w, h) = (e.width * scale, e.height * scale);
        let (free_x, free_y) = (cell.width - w - 2., cell.height - h - 2.);
        if free_x < 0. || free_y < 0. {
            continue;
        }
        let steps = |free: f32| (free * 2.).ceil().clamp(1., 60.) as usize;
        let mut nearest = f32::MAX;
        for i in 0..=steps(free_x) {
            for j in 0..=steps(free_y) {
                let x = cell.x + 1. + free_x * i as f32 / steps(free_x) as f32;
                let y = cell.y + 1. + free_y * j as f32 / steps(free_y) as f32;
                let over = covered(x, y, w, h);
                let down = y + h / 2. - cell.y - cell.height / 2.;
                let away = (x + w / 2. - cell.x - cell.width / 2.).hypot(if down < 0. { down * 1.5 } else { down });
                if over < best.0 - 0.01 || (over <= best.0 && away < nearest) {
                    nearest = away;
                    best = (over, Element { x, y, width: w, height: h, font_mm: e.font_mm * scale, ..e.clone() });
                }
            }
        }
        if best.0 <= 0. {
            return best.1;
        }
        full_size.get_or_insert_with(|| best.1.clone());
    }
    full_size.unwrap_or(best.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine(name: &str) -> (Engine, PathBuf) {
        let dir = std::env::temp_dir().join(format!("labelcore-api-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        (Engine::new(&dir, &dir, None).unwrap(), dir)
    }

    #[test]
    fn catalogue_lists_draws_and_opens() {
        let (mut e, _dir) = engine("catalog");
        let all = e.call("catalog", &json!({})).unwrap();
        assert!(all["templates"].as_array().unwrap().len() > 250);
        assert_eq!(all["categories"][0]["id"], "popular");
        assert!(all["categories"][0]["count"].as_u64().unwrap() >= 8);
        let food = e.call("catalog", &json!({ "category": "food", "query": "40x30" })).unwrap();
        assert!(food["templates"].as_array().unwrap().iter().all(|t| t["category"] == "food" && t["size"] == "40 × 30 mm"));
        let popular = e.call("catalog", &json!({ "category": "popular" })).unwrap();
        let id = popular["templates"][0]["id"].as_str().unwrap().to_string();
        let thumb = e.call("catalog_thumb", &json!({ "id": id })).unwrap();
        assert!(Path::new(thumb["path"].as_str().unwrap()).exists());
        let info = e.call("catalog_open", &json!({ "id": id })).unwrap();
        assert!(info["id"].is_null() && info["dirty"] == true);
        assert!(!info["elements"].as_array().unwrap().is_empty());
        let saved = e.save().unwrap();
        e.call("favourite", &json!({ "id": saved, "on": true })).unwrap();
        e.call("cloud", &json!({ "id": saved, "on": true })).unwrap();
        let listed = e.list("");
        assert_eq!((listed[0]["favourite"].clone(), listed[0]["cloud"].clone(), listed[0]["synced"].clone()), (json!(true), json!(true), json!(false)));
        for kind in ["lsp", "png", "jpg", "pdf"] {
            let out = e.call("export", &json!({ "id": saved, "kind": kind })).unwrap();
            assert!(Path::new(out["path"].as_str().unwrap()).metadata().unwrap().len() > 100);
        }
        // The open label's pages, as the print screen exports them.
        for kind in ["png", "jpg", "pdf"] {
            let out = e.call("export_open", &json!({ "kind": kind, "pages": [0] })).unwrap();
            let path = out["paths"][0].as_str().unwrap();
            assert!(path.ends_with(kind) && Path::new(path).metadata().unwrap().len() > 100);
        }
    }

    #[test]
    fn records_are_found_by_their_data_and_printed_text() {
        let (mut e, _dir) = engine("find");
        e.call("create", &json!({ "width": 50, "height": 15 })).unwrap();
        let rows: Vec<Value> = (0..30).map(|i| json!([format!("LMX1P0926-{}", 101200 + i), if i == 7 { "Blue cap" } else { "Red cap" }])).collect();
        e.call("data_attach_value", &json!({ "data": { "name": "Codes", "headers": ["Serial", "Colour"], "rows": rows } })).unwrap();
        e.call("add", &json!({ "kind": "text", "content": "S/N {{Serial}}/X" })).unwrap();
        let mut found = |q: &str| e.call("find_records", &json!({ "query": q })).unwrap();
        // A scanned code lands on its record first.
        let r = found("lmx1p0926-101203");
        assert_eq!((r["results"][0]["page"].as_u64(), r["results"][0]["exact"].as_bool()), (Some(3), Some(true)));
        // Words anywhere in the record, any order.
        let r = found("cap blue");
        assert_eq!((r["total"].as_u64(), r["results"][0]["page"].as_u64()), (Some(1), Some(7)));
        assert_eq!(r["results"][0]["text"], "Colour: Blue cap");
        // Text only on the printed label.
        assert_eq!(found("101205/x")["results"][0]["page"].as_u64(), Some(5));
        // A number is also that record, then the records that hold it.
        let r = found("29");
        assert_eq!((r["results"][0]["number"].as_bool(), r["results"][0]["page"].as_u64()), (Some(true), Some(28)));
        assert_eq!((r["total"].as_u64(), r["results"][1]["page"].as_u64()), (Some(1), Some(29)), "only 101229 holds it");
        assert_eq!(found("nothing here")["total"].as_u64(), Some(0));
        // No query lists every record with its values, for the record list.
        let r = found("");
        assert_eq!((r["total"].as_u64(), r["results"][7]["cells"].clone()), (Some(30), json!(["LMX1P0926-101207", "Blue cap"])));
    }

    #[test]
    fn new_objects_land_beside_the_others() {
        let (mut e, _dir) = engine("free");
        e.call("create", &json!({ "width": 60, "height": 40, "name": "Free" })).unwrap();
        e.call("add", &json!({ "kind": "border" })).unwrap();
        for kind in ["qr", "text", "text"] {
            e.call("add", &json!({ "kind": kind })).unwrap();
        }
        let all = &e.doc().unwrap().project.elements[1..];
        for (i, a) in all.iter().enumerate() {
            assert!(a.x >= 0. && a.y >= 0. && a.x + a.width <= 60. && a.y + a.height <= 40.);
            for b in &all[i + 1..] {
                let apart = a.x + a.width <= b.x + 0.01 || b.x + b.width <= a.x + 0.01 || a.y + a.height <= b.y + 0.01 || b.y + b.height <= a.y + 0.01;
                assert!(apart, "{:?} covers {:?}", a.kind, b.kind);
            }
        }
        // On a label with one line in the middle the barcode goes under it.
        e.call("create", &json!({ "width": 50, "height": 30, "name": "Under" })).unwrap();
        e.call("add", &json!({ "kind": "text" })).unwrap();
        e.call("add", &json!({ "kind": "barcode" })).unwrap();
        let on = &e.doc().unwrap().project.elements;
        assert!(on[1].y >= on[0].y + on[0].height && on[1].y + on[1].height <= 29.5, "{} {}", on[1].y, on[1].height);
        // A picture finds room too, on the label it is added to.
        let file = e.cache.join("dot.png");
        std::fs::create_dir_all(&e.cache).unwrap();
        image::RgbaImage::from_pixel(40, 20, image::Rgba([0, 0, 0, 255])).save(&file).unwrap();
        e.call("create", &json!({ "width": 50, "height": 30, "columns": 2, "gap_x": 2, "edit_each": true, "name": "Pictures" })).unwrap();
        e.call("add", &json!({ "kind": "text", "section": 1 })).unwrap();
        e.call("add_image", &json!({ "path": file.to_str().unwrap(), "name": "Dot", "section": 1, "size": 0.45 })).unwrap();
        let on = &e.doc().unwrap().project.elements;
        assert!(on[1].x >= 52. && on[1].x + on[1].width <= 102. && on[1].y >= on[0].y + on[0].height, "{} {} {}", on[1].x, on[1].y, on[0].y);
        e.call("create", &json!({ "width": 60, "height": 40, "name": "Full" })).unwrap();
        for kind in ["qr", "text", "text"] {
            e.call("add", &json!({ "kind": kind })).unwrap();
        }
        // No room left for a large one: it keeps its size and stays on the label.
        e.call("add", &json!({ "kind": "barcode" })).unwrap();
        let b = e.doc().unwrap().project.elements.last().unwrap();
        assert!(b.width == 48. && b.x >= 0. && b.x + b.width <= 60. && b.y >= 0. && b.y + b.height <= 40.);
        // A barcode made from a sheet keeps ten bars clear on both sides.
        let side = clear_space("8901234567890", 50.);
        let bars = label_studio::render::barcode_modules(&BarcodeFormat::Code128, "8901234567890").unwrap() as f32;
        assert!(side >= (50. - 2. * side) / bars * 10. - 0.01, "{side}");
        // The shortest code of a sheet has the widest bars, and still gets them.
        e.call("create", &json!({ "width": 50, "height": 30, "name": "Codes" })).unwrap();
        e.call("data_attach_value", &json!({ "data": { "name": "S", "headers": ["Code"], "rows": [["12"], ["8901234567890123"]] } })).unwrap();
        e.call("data_fields", &json!({ "barcode": "Code" })).unwrap();
        let b = e.doc().unwrap().project.elements.last().unwrap().clone();
        for code in ["12", "8901234567890123"] {
            let bars = label_studio::render::barcode_modules(&BarcodeFormat::Code128, code).unwrap() as f32;
            assert!(b.x >= b.width / bars * 10. - 0.01 && b.x + b.width + b.width / bars * 10. <= 50.01, "{code}: {} {}", b.x, b.width);
        }
    }

    #[test]
    fn a_long_run_in_parts_prints_the_same_labels() {
        let (mut e, _dir) = engine("parts");
        e.call("create", &json!({ "width": 40, "height": 20, "series": 230, "name": "Run" })).unwrap();
        e.call("add", &json!({ "kind": "serial", "keep_series": true })).unwrap();
        for (language, counts) in [("tspl", vec![200, 200, 60]), ("zpl", vec![200, 200, 60]), ("escpos", vec![100, 100, 100, 100, 60])] {
            let parts = counts.len();
            let mut job = json!({ "language": language, "dpi": 203, "pages": (0..230).collect::<Vec<_>>(), "copies": 2 });
            let started = e.call("print_start", &job).unwrap();
            assert_eq!(started["labels"], json!(counts), "{language}");
            let whole = e.encode(&job).unwrap();
            job["run"] = started["run"].clone();
            // Changing the label now is for the next print, not for this one.
            e.update(0, &json!({ "content": "Changed" })).unwrap();
            let mut sent = Vec::new();
            for part in 0..parts {
                job["part"] = json!(part);
                sent.extend(e.encode(&job).unwrap());
            }
            // Each part starts with the printer's settings; the pictures are the same, in order.
            let count = |bytes: &[u8], mark: &[u8]| bytes.windows(mark.len()).filter(|w| w == &mark).count();
            // A receipt printer gets each copy, and cuts after each.
            let (mark, times): (&[u8], usize) = match language {
                "tspl" => (b"PRINT 1,2", 230),
                "zpl" => (b"^PQ2", 230),
                _ => (&[0x1d, 0x56, 0x42, 0x00], 460),
            };
            assert_eq!((count(&whole, mark), count(&sent, mark)), (times, times), "{language}");
            job["part"] = json!(parts);
            assert!(e.encode(&job).is_err(), "there is no part after the last");
            assert!(whole.ends_with(&sent[sent.len() - 2000..]), "{language}: the last labels are as they were at the start");
            e.call("print_end", &json!({ "run": started["run"] })).unwrap();
            job["part"] = json!(0);
            assert!(e.encode(&job).is_err(), "it is over");
            e.update(0, &json!({ "content": "{{count:n,001}}" })).unwrap();
        }
        // Kept at the tap: another label may be open by the time the printer is ready.
        let kept = e.call("print_freeze", &json!({ "pages": [0, 1, 2], "copies": 2 })).unwrap();
        assert_eq!(kept["labels"], 3);
        e.call("create", &json!({ "width": 90, "height": 60, "name": "Another" })).unwrap();
        let started = e.call("print_start", &json!({ "run": kept["run"], "language": "tspl" })).unwrap();
        assert_eq!((&started["run"], &started["labels"]), (&kept["run"], &json!([6])));
        let bytes = e.encode(&json!({ "run": kept["run"], "part": 0, "language": "tspl" })).unwrap();
        assert!(String::from_utf8_lossy(&bytes[..30]).contains("SIZE 1.575,0.787"), "the first label, 40 × 20 mm");
        e.call("print_end", &json!({ "run": kept["run"] })).unwrap();
        // A record that cannot print stops the whole run before its first part.
        e.call("create", &json!({ "width": 40, "height": 20, "name": "Codes" })).unwrap();
        let rows: Vec<Value> = (0..150).map(|i| json!([if i == 140 { "é".into() } else { format!("{i:03}") }])).collect();
        e.call("data_attach_value", &json!({ "data": { "name": "S", "headers": ["Code"], "rows": rows } })).unwrap();
        e.call("data_fields", &json!({ "barcode": "Code" })).unwrap();
        let why = e.call("print_start", &json!({ "language": "tspl", "dpi": 203, "pages": (0..150).collect::<Vec<_>>() })).unwrap_err();
        assert!(why.contains("141"), "{why}");
        // One that is only too long for its box is found as well, not after 140 labels.
        let rows: Vec<Value> = (0..150).map(|i| json!([if i == 140 { "8".repeat(400) } else { format!("{i:03}") }])).collect();
        e.call("data_attach_value", &json!({ "data": { "name": "S", "headers": ["Code"], "rows": rows } })).unwrap();
        let why = e.call("print_start", &json!({ "language": "tspl", "dpi": 203, "pages": (0..150).collect::<Vec<_>>() })).unwrap_err();
        assert!(why.contains("141"), "{why}");
    }

    #[test]
    fn new_labels_series_and_every_object_kind() {
        let (mut e, _dir) = engine("create");
        let info = e.call("create", &json!({ "width": 25, "height": 15, "columns": 2, "gap_x": 3, "name": "Tags" })).unwrap();
        assert_eq!((info["width"].as_f64(), info["columns"].as_u64()), (Some(53.), Some(2)));
        let i = e.call("add", &json!({ "kind": "serial" })).unwrap().as_u64().unwrap();
        assert_eq!(e.info().unwrap()["series"], 10, "a counter starts a series");
        assert_eq!(e.info().unwrap()["pages"], 5, "two labels across");
        e.call("fill_across", &json!({})).unwrap();
        assert_eq!(e.info().unwrap()["elements"].as_array().unwrap().len(), 2);
        assert_eq!(e.call("resolved", &json!({ "index": i, "page": 2 })).unwrap(), "005");
        assert_eq!(e.call("resolved", &json!({ "index": 1, "page": 2 })).unwrap(), "006");
        assert_eq!(e.call("resolved", &json!({ "index": 1, "page": 5 })).unwrap(), Value::Null);

        // The wizard's series: its own number stays, and no number is left out across.
        e.call("create", &json!({ "width": 25, "height": 15, "columns": 2, "gap_x": 3, "series": 1, "name": "One" })).unwrap();
        e.call("add", &json!({ "kind": "serial", "keep_series": true })).unwrap();
        e.call("fill_across", &json!({})).unwrap();
        assert_eq!(e.call("print_totals", &json!({ "pages": [0] })).unwrap()["labels"], 1, "one number, not a row of them");
        assert_eq!(e.call("resolved", &json!({ "index": 1, "page": 0 })).unwrap(), Value::Null);
        assert_eq!((e.info().unwrap()["series"].as_u64(), e.info().unwrap()["pages"].as_u64()), (Some(1), Some(1)));

        let round = e.call("create", &json!({ "width": 40, "round": true })).unwrap();
        assert_eq!((round["height"].as_f64(), round["round"].as_bool()), (Some(40.), Some(true)));
        for kind in ["text", "barcode", "qr", "rect", "rounded", "ellipse", "triangle", "arrow", "chevron", "line", "vline", "date", "time", "arc", "table", "serial_barcode", "border", "border_round", "border_bold", "border_double"] {
            e.call("add", &json!({ "kind": kind })).unwrap_or_else(|err| panic!("{kind}: {err}"));
        }
        assert_eq!(e.info().unwrap()["elements"].as_array().unwrap().len(), 20, "double is now one object");
        let before = e.info().unwrap()["elements"].as_array().unwrap().len();
        e.call("add", &json!({ "kind": "border", "style": "ticket-notch", "scope": "all" })).unwrap();
        let info = e.info().unwrap();
        assert_eq!(info["elements"].as_array().unwrap().len(), before + 1);
        assert_eq!((info["elements"][0]["shape"].as_str(), info["elements"][0]["border"].as_str()), (Some("Border"), Some("ticket-notch")));
        e.update(0, &json!({ "border": "scallop" })).unwrap();
        assert_eq!(e.info().unwrap()["elements"][0]["border"], "scallop");
        let styles = e.call("borders", &json!({})).unwrap();
        assert!(styles["styles"].as_array().unwrap().len() >= 28);
        let thumb = e.call("border_thumb", &json!({ "id": "rope" })).unwrap();
        assert!(Path::new(thumb["path"].as_str().unwrap()).exists());
        assert_eq!(e.call("step", &json!({ "index": 0, "up": true })).unwrap(), 1);
        e.call("align", &json!({ "index": 1, "to": "hcentre" })).unwrap();
        let (_, _, rgba) = e.render(0, 203.).unwrap();
        assert!(rgba.chunks(4).any(|p| p[0] == 0));
        let shot = e.call("snapshot", &json!({ "dpi": 203 })).unwrap();
        assert!(Path::new(shot["path"].as_str().unwrap()).exists());
    }

    #[test]
    fn spreadsheet_columns_and_copies_per_row() {
        let (mut e, dir) = engine("excel");
        let csv = dir.join("stock.csv");
        std::fs::write(&csv, "SKU,Price,Notes,Qty\nA1,10,x,2\nA2,20,y,0\nA3,30,z,\nA4,40,w,1\n").unwrap();
        assert_eq!(e.call("data_sheets", &json!({ "path": csv })).unwrap(), json!([]));
        let preview = e.call("data_preview", &json!({ "path": csv })).unwrap();
        assert_eq!(preview["headers"], json!(["SKU", "Price", "Notes", "Qty"]));
        e.call("create", &json!({ "width": 50, "height": 25 })).unwrap();
        let attached = e.call("data_attach", &json!({ "path": csv, "columns": ["SKU", "Price"], "copies_column": "Qty" })).unwrap();
        assert_eq!(attached["headers"], json!(["SKU", "Price", "Qty"]));
        e.call("data_fields", &json!({})).unwrap();
        let info = e.info().unwrap();
        assert_eq!(info["elements"].as_array().unwrap().len(), 2, "no field for the copies column");
        assert_eq!((info["pages"].as_u64(), info["copies_column"].as_str()), (Some(4), Some("Qty")));
        // Rows print 2, 0, 0 and 1 times.
        let job = e.encode(&json!({ "pages": [0, 1, 2, 3] })).unwrap();
        assert_eq!(String::from_utf8_lossy(&job).matches("PRINT 1,1").count(), 3);
        assert!(e.encode(&json!({ "pages": [1, 2] })).is_err());
    }

    #[test]
    fn a_spreadsheet_column_as_a_barcode() {
        let (mut e, dir) = engine("excel-barcode");
        let csv = dir.join("products.csv");
        std::fs::write(&csv, "Product,Price,Code\nJam,$1.20,SF-1001\nPickle,$1.80,SF-1002\n").unwrap();
        e.call("create", &json!({ "width": 50, "height": 30 })).unwrap();
        e.call("data_attach", &json!({ "path": csv, "columns": [] })).unwrap();
        e.call("data_fields", &json!({ "barcode": "Code" })).unwrap();
        let info = e.info().unwrap();
        let elements = info["elements"].as_array().unwrap();
        assert_eq!(elements.len(), 3, "two text fields and the barcode");
        let last = &elements[2];
        assert_eq!((last["kind"].as_str(), last["content"].as_str()), (Some("Barcode"), Some("{{Code}}")));
        assert!(elements[..2].iter().all(|el| el["kind"] == "Text" && el["content"] != "{{Code}}"));
        let (_, _, rgba) = e.render(0, 203.).unwrap();
        assert!(rgba.chunks(4).any(|p| p[0] == 0), "draws");
    }
}
