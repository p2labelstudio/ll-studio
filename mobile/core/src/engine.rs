//! The label engine behind the Android app: template library, the open label with
//! undo, rendering and printer-language encoding. Plain Rust (tested on the desktop);
//! `lib.rs` exposes it over JNI with JSON and byte arrays.
use label_studio::{
    data,
    formats,
    library::{Library, Meta},
    model::{BarcodeFormat, Calibration, Element, Kind, Project, ShapeKind, MAX_ELEMENTS},
    print::lang::{self, MediaSettings},
    render, sync::relay,
};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const HISTORY: usize = 60;

pub struct Doc {
    pub project: Project,
    pub id: Option<String>,
    undo: Vec<Project>,
    redo: Vec<Project>,
    pub dirty: bool,
    /// The saved label's revision these edits began from: a sync may bring a newer one.
    base: Option<u64>,
}

impl Doc {
    pub fn new(project: Project, id: Option<String>, dirty: bool) -> Self {
        Self { project, id, undo: Vec::new(), redo: Vec::new(), dirty, base: None }
    }
}

pub struct Engine {
    pub(crate) font: label_studio::fonts::LabelFont,
    pub(crate) library: Library,
    pub(crate) doc: Option<Doc>,
    /// Folder for thumbnails and files made to share.
    pub(crate) cache: PathBuf,
    /// Unsaved work, written while editing: the system may close the app at any time.
    draft: PathBuf,
    /// Prints under way, as they were when they started.
    runs: Vec<Run>,
    last_run: u64,
    /// What the last drawn preview had to leave out: the object and why.
    pub(crate) problems: std::cell::RefCell<Vec<(usize, String)>>,
}

/// What a print makes, kept from its first part to its last: editing the label meanwhile
/// changes nothing on the labels still to come.
#[derive(Clone)]
struct Run {
    id: u64,
    project: Project,
    pages: Vec<usize>,
    copies: u32,
    alignment: bool,
    /// The date and time its labels carry.
    at: label_studio::clock::Moment,
}

fn meta_json(m: &Meta, library: &Library) -> Value {
    json!({
        "id": m.id,
        "name": m.name,
        "tag": m.tag,
        "width": m.width,
        "height": m.height,
        "format": m.format,
        "records": m.records,
        "objects": m.objects,
        "modified": m.modified,
        "revision": m.revision,
        "favourite": m.favourite,
        "cloud": m.cloud,
        "synced": m.cloud && m.synced == m.revision,
        "thumb": library.thumbnail_path(&m.id).to_string_lossy(),
    })
}

/// Merges `patch` into `target` (objects recursively, everything else replaced).
fn merge(target: &mut Value, patch: &Value) {
    match (target, patch) {
        (Value::Object(t), Value::Object(p)) => {
            for (k, v) in p {
                merge(t.entry(k.clone()).or_insert(Value::Null), v);
            }
        }
        (t, p) => *t = p.clone(),
    }
}

pub(crate) fn pages(p: &Project) -> usize {
    p.records().div_ceil(p.grid.count().max(1)).max(1)
}

impl Engine {
    /// `files`: app storage (the library lives in `files/Templates`); `cache`: for the
    /// font index; `fonts`: extra fonts shipped with the app.
    pub fn new(files: &Path, cache: &Path, fonts: Option<&Path>) -> Result<Self, String> {
        // The library and font modules read their locations from the environment.
        unsafe {
            std::env::set_var("LABEL_STUDIO_CACHE", cache);
            if let Some(f) = fonts {
                std::env::set_var("LABEL_STUDIO_FONTS", f);
            }
            std::env::set_var("LABEL_STUDIO_USER_FONTS", files.join("Fonts"));
        }
        let font = render::load_font()?;
        let library = Library::open(files.join("Templates"))?;
        Ok(Self {
            font,
            library,
            doc: None,
            cache: cache.to_path_buf(),
            draft: files.join("draft.json"),
            runs: Vec::new(),
            last_run: 0,
            problems: Default::default(),
        })
    }

    // ---------------- library ----------------

    pub fn list(&self, query: &str) -> Value {
        let items: Vec<Value> = self
            .library
            .list()
            .iter()
            .filter(|m| m.matches(query))
            .map(|m| meta_json(m, &self.library))
            .collect();
        Value::Array(items)
    }

    /// Imports a .btw, .wdfx or .lsp file; returns its template id.
    pub fn import(&mut self, path: &Path) -> Result<String, String> {
        let (project, _) = formats::open(path, &self.font)?;
        // The phone hands files over under their name only, so another "label.lsp" is
        // another label. The very same file, untouched since, is the entry it made.
        if let Some(same) = self.library.find_same_file(path) {
            return Ok(same.id.clone());
        }
        self.library.store_copy(&project, path, &self.font)
    }

    pub fn rename(&mut self, id: &str, name: &str, tag: &str) -> Result<(), String> {
        self.library.rename(id, name, tag)
    }

    pub fn duplicate_template(&mut self, id: &str) -> Result<String, String> {
        self.library.duplicate(id, &self.font)
    }

    pub fn delete_template(&mut self, id: &str) -> Result<(), String> {
        if self.doc.as_ref().and_then(|d| d.id.as_deref()) == Some(id) {
            // Its unsaved changes go with it, or they would come back as a new label.
            self.close();
        }
        self.library.delete(id)
    }

    // ---------------- unsaved work ----------------

    /// Writes the open label's unsaved changes down (`place`: where the person was, given
    /// back by [`Engine::resume`]). A saved label needs no draft.
    pub fn keep_draft(&mut self, place: &Value) -> Result<(), String> {
        let Some(doc) = self.doc.as_ref().filter(|d| d.dirty) else {
            self.drop_draft();
            return Ok(());
        };
        let draft = json!({ "project": doc.project, "id": doc.id, "revision": doc.base, "place": place });
        formats::write_atomic(&self.draft, draft.to_string().as_bytes())
    }

    fn revision(&self, id: &str) -> Option<u64> {
        self.library.get(id).map(|m| m.revision)
    }

    fn drop_draft(&self) {
        let _ = std::fs::remove_file(&self.draft);
    }

    /// Closes the open label, saved or not.
    pub fn close(&mut self) {
        self.doc = None;
        self.drop_draft();
    }

    /// The label that was open before the screen or the whole app went away: still open here,
    /// else its draft. Null when there is none.
    pub fn resume(&mut self) -> Result<Value, String> {
        let mut place = Value::Null;
        let kept = std::fs::read(&self.draft).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok());
        if let Some(draft) = &kept {
            place = draft["place"].clone();
        }
        let restored = self.doc.is_none();
        if restored {
            let Some(mut draft) = kept else { return Ok(Value::Null) };
            let mut project: Project = match serde_json::from_value(draft["project"].take()) {
                Ok(p) => p,
                Err(_) => {
                    self.drop_draft();
                    return Ok(Value::Null);
                }
            };
            project.normalize();
            project.validate()?;
            // The saved label changed or went meanwhile: the draft is then a label of its own.
            let id = draft["id"].as_str().filter(|id| self.library.get(id).map(|m| m.revision) == draft["revision"].as_u64()).map(str::to_string);
            let base = id.as_deref().and_then(|id| self.revision(id));
            self.doc = Some(Doc { base, ..Doc::new(project, id, true) });
        }
        Ok(json!({ "info": self.info()?, "restored": restored, "place": place }))
    }

    // ---------------- the open label ----------------

    pub fn open(&mut self, id: &str) -> Result<Value, String> {
        let project = self.library.load(id)?;
        let base = self.revision(id);
        self.doc = Some(Doc { base, ..Doc::new(project, Some(id.to_string()), false) });
        self.info()
    }

    pub fn create(&mut self, width: f32, height: f32, name: &str) -> Result<Value, String> {
        let project = Project {
            name: name.to_string(),
            width: width.clamp(5., 300.),
            height: height.clamp(5., 1000.),
            elements: Vec::new(),
            ..Default::default()
        };
        self.doc = Some(Doc::new(project, None, true));
        self.info()
    }

    pub(crate) fn doc(&self) -> Result<&Doc, String> {
        self.doc.as_ref().ok_or_else(|| "No label is open".to_string())
    }

    /// Records an undo step and returns the project for editing.
    pub(crate) fn edit(&mut self) -> Result<&mut Project, String> {
        let doc = self.doc.as_mut().ok_or("No label is open")?;
        doc.undo.push(doc.project.clone());
        if doc.undo.len() > HISTORY {
            doc.undo.remove(0);
        }
        doc.redo.clear();
        doc.dirty = true;
        Ok(&mut doc.project)
    }

    pub fn info(&self) -> Result<Value, String> {
        let doc = self.doc()?;
        let p = &doc.project;
        let elements: Vec<Value> = p
            .elements
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let mut v = serde_json::to_value(e).unwrap_or(Value::Null);
                // Embedded image bytes are large and not needed by the UI.
                if let Value::Object(o) = &mut v {
                    o.remove("image");
                    o.remove("native");
                    o.remove("wdfx_meta");
                    o.insert("index".into(), json!(i));
                    o.insert("display".into(), json!(render::display_name(e)));
                    o.insert("kind_label".into(), json!(e.kind.label()));
                    if let Some(letters) = render::resolved_content(p, e, 0).ok().flatten().and_then(|text| render::letters_problem(e, &text, &self.font)) {
                        o.insert("letters".into(), json!(letters));
                    }
                    if let ShapeKind::Border(style) = e.shape {
                        o.insert("shape".into(), json!("Border"));
                        o.insert("border".into(), json!(style.id()));
                    }
                }
                v
            })
            .collect();
        let data = p.data.as_ref().map(|d| {
            json!({ "name": d.name, "headers": d.headers, "records": d.count() })
        });
        Ok(json!({
            "id": doc.id,
            "name": p.name,
            // A name to offer while the label has none of its own.
            "name_idea": if doc.id.is_none() { p.name_idea() } else { None },
            "tag": p.tag,
            "width": p.width,
            "height": p.height,
            "columns": p.grid.columns,
            "rows": p.grid.rows,
            "darkness": p.print_darkness,
            "speed": p.print_speed,
            "gap": p.gap_mm,
            "gap_x": p.grid.gap_x,
            "offset_x": p.offset_x,
            "offset_y": p.offset_y,
            "flip": p.print_flip,
            "rotate": p.print_rotate,
            "round": p.corner_radius_mm > 0. && p.corner_radius_mm >= p.width.min(p.height) / 2. - 0.01,
            "series": p.series,
            "copies_column": p.copies_column,
            "edit_each": p.edit_each,
            "pages": pages(p),
            "data": data,
            "elements": elements,
            "dirty": doc.dirty,
            "can_undo": !doc.undo.is_empty(),
            "can_redo": !doc.redo.is_empty(),
        }))
    }

    /// The label for one page (data record row) as opaque RGBA on white.
    pub fn render(&self, page: usize, dpi: f32) -> Result<(u32, u32, Vec<u8>), String> {
        let doc = self.doc()?;
        let page = page.min(pages(&doc.project) - 1);
        let dpi = dpi.clamp(20., 600.);
        // Fine codes cannot be drawn as coarse as a small preview; that is not a fault of theirs.
        let (mut img, mut problems) = render::render_preview(&doc.project, dpi, &self.font, page)?;
        for finer in [203., 300.] {
            if problems.is_empty() || finer <= dpi {
                continue;
            }
            // A page too large to draw that finely keeps the coarse picture.
            if let Ok(better) = render::render_preview(&doc.project, finer, &self.font, page) {
                (img, problems) = better;
            }
        }
        *self.problems.borrow_mut() = problems;
        for p in img.pixels_mut() {
            let a = p[3] as u32;
            for c in 0..3 {
                p[c] = ((p[c] as u32 * a + 255 * (255 - a)) / 255) as u8;
            }
            p[3] = 255;
        }
        Ok((img.width(), img.height(), img.into_raw()))
    }

    /// Changes one object: `patch` holds the fields to change, in the project's JSON form.
    pub fn update(&mut self, index: usize, patch: &Value) -> Result<(), String> {
        let current = self.doc()?.project.elements.get(index).cloned().ok_or("No such object")?;
        let before = serde_json::to_value(&current).map_err(|e| e.to_string())?;
        let mut value = before.clone();
        let mut patch = patch.clone();
        // A border style is sent by its id.
        if let Some(id) = patch.get("border").and_then(Value::as_str).map(str::to_string) {
            let style = label_studio::borders::BorderStyle::from_id(&id).ok_or("Unknown border")?;
            if let Value::Object(o) = &mut patch {
                o.remove("border");
                o.insert("shape".into(), serde_json::to_value(ShapeKind::Border(style)).map_err(|e| e.to_string())?);
            }
        }
        merge(&mut value, &patch);
        let mut updated: Element = serde_json::from_value(value).map_err(|e| format!("Invalid change: {e}"))?;
        updated.width = updated.width.max(0.5);
        updated.height = updated.height.max(0.2);
        if serde_json::to_value(&updated).ok().as_ref() == Some(&before) {
            return Ok(());
        }
        self.edit()?.elements[index] = updated;
        Ok(())
    }

    /// Changes label settings: name, tag, width, height, columns, rows, darkness, speed, gap.
    pub fn update_label(&mut self, patch: &Value) -> Result<(), String> {
        let p = self.edit()?;
        let f = |k: &str| patch.get(k).and_then(Value::as_f64);
        if let Some(v) = patch.get("name").and_then(Value::as_str) {
            p.name = v.to_string();
        }
        if let Some(v) = patch.get("tag").and_then(Value::as_str) {
            p.tag = v.to_string();
        }
        if let Some(v) = f("width") {
            p.width = (v as f32).clamp(5., 300.);
        }
        if let Some(v) = f("height") {
            p.height = (v as f32).clamp(5., 1000.);
        }
        if let Some(v) = f("columns") {
            p.grid.columns = (v as u8).clamp(1, 10);
        }
        if let Some(v) = f("rows") {
            p.grid.rows = (v as u8).clamp(1, 10);
        }
        if let Some(v) = f("darkness") {
            p.print_darkness = (v as u8).clamp(1, 15);
        }
        if let Some(v) = f("speed") {
            p.print_speed = (v as u8).min(14);
        }
        if let Some(v) = f("gap") {
            p.gap_mm = (v as f32).clamp(0., 30.);
        }
        if let Some(v) = f("offset_x") {
            p.offset_x = (v as f32).clamp(-30., 30.);
        }
        if let Some(v) = f("offset_y") {
            p.offset_y = (v as f32).clamp(-30., 30.);
        }
        if let Some(v) = patch.get("flip").and_then(Value::as_bool) {
            p.print_flip = v;
        }
        if let Some(v) = f("rotate") {
            p.print_rotate = if v < 0. { -1 } else { ((v as i16) / 90 * 90) % 360 };
        }
        if let Some(v) = f("gap_x") {
            p.grid.gap_x = (v as f32).clamp(0., 30.);
        }
        if let Some(v) = f("series") {
            p.series = (v as u32).clamp(0, label_studio::model::MAX_SERIES);
        }
        if let Some(v) = patch.get("edit_each").and_then(Value::as_bool) {
            p.edit_each = v;
        }
        if let Some(v) = patch.get("round").and_then(Value::as_bool) {
            p.corner_radius_mm = if v { p.width.min(p.height) / 2. } else { 0. };
        }
        if let Some(v) = patch.get("copies_column") {
            p.copies_column = v.as_str().filter(|s| !s.is_empty()).map(str::to_string);
        }
        Ok(())
    }

    /// Adds an object near the top-left of the label; returns its index.
    pub fn add(&mut self, kind: &str) -> Result<usize, String> {
        let p = &self.doc()?.project;
        if p.elements.len() >= MAX_ELEMENTS {
            return Err("This label already holds the maximum number of objects".into());
        }
        let (w, h) = (p.width, p.height);
        let fit = |v: f32, max: f32| v.min(max - 2.).max(2.);
        let e = match kind {
            "barcode" => {
                let mut e = Element::new(Kind::Barcode, "123456789012", 2., 2., fit(w * 0.6, w), fit(h * 0.4, h));
                e.human_readable = true;
                e
            }
            "qr" => {
                let side = fit(w.min(h) * 0.5, w.min(h));
                Element::new(Kind::Qr, "https://example.com", 2., 2., side, side)
            }
            "rect" => {
                let mut e = Element::new(Kind::Rectangle, "", 2., 2., fit(w * 0.4, w), fit(h * 0.4, h));
                e.shape = ShapeKind::default();
                e
            }
            "line" => Element::new(Kind::Line, "", 2., h / 2., fit(w * 0.6, w), 0.3),
            "date" => Element::new(Kind::Time, "%d.%m.%Y", 2., 2., fit(w * 0.4, w), fit(5., h)),
            _ => Element::new(Kind::Text, "Text", 2., 2., fit(w * 0.5, w), fit(5., h)),
        };
        let p = self.edit()?;
        p.elements.push(e);
        Ok(p.elements.len() - 1)
    }

    /// Adds a picture from a file: embedded, kept in proportion within the label, with a
    /// black-and-white look suggested for thermal printing. Returns its index.
    pub fn add_image(&mut self, path: &Path, name: &str) -> Result<usize, String> {
        self.place_image(path, name, 0, 0.6)
    }

    /// Adds a picture to the label `section`, in free space, at most `size` of its width.
    pub fn place_image(&mut self, path: &Path, name: &str, section: usize, size: f32) -> Result<usize, String> {
        let p = &self.doc()?.project;
        if p.elements.len() >= MAX_ELEMENTS {
            return Err("This label already holds the maximum number of objects".into());
        }
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        let img = image::load_from_memory(&bytes).map_err(|_| "That file is not a picture LL Studio can read".to_string())?;
        let ratio = img.height() as f32 / img.width().max(1) as f32;
        let cell = p.grid.cell(p.width, p.height, section.min(p.grid.count().saturating_sub(1)));
        let size = size.clamp(0.1, 0.9);
        let (mut w, mut h) = (cell.width * size, cell.width * size * ratio);
        let tallest = cell.height * (size * 1.5).min(0.9);
        if h > tallest {
            h = tallest;
            w = h / ratio.max(0.01);
        }
        let e = Element::new(Kind::Image, name, cell.x + (cell.width - w) / 2., cell.y + (cell.height - h) / 2., w, h);
        let mut e = label_studio::model::free_place(e, &p.elements, &cell);
        e.image = Some(label_studio::model::EmbeddedImage { source: name.to_string(), bytes });
        e.image_look = label_studio::model::ImageLook::suggest(&img);
        let p = self.edit()?;
        p.elements.push(e);
        Ok(p.elements.len() - 1)
    }

    pub fn remove(&mut self, index: usize) -> Result<(), String> {
        if index >= self.doc()?.project.elements.len() {
            return Err("No such object".into());
        }
        self.edit()?.elements.remove(index);
        Ok(())
    }

    pub fn duplicate(&mut self, index: usize) -> Result<usize, String> {
        let mut e = self.doc()?.project.elements.get(index).cloned().ok_or("No such object")?;
        e.x += 1.;
        e.y += 1.;
        e.native = None;
        let p = self.edit()?;
        p.elements.push(e);
        Ok(p.elements.len() - 1)
    }

    /// Moves an object to the front (`true`) or back.
    pub fn arrange(&mut self, index: usize, front: bool) -> Result<usize, String> {
        let len = self.doc()?.project.elements.len();
        if index >= len {
            return Err("No such object".into());
        }
        let p = self.edit()?;
        let e = p.elements.remove(index);
        if front {
            p.elements.push(e);
            Ok(len - 1)
        } else {
            p.elements.insert(0, e);
            Ok(0)
        }
    }

    pub fn undo(&mut self) -> bool {
        let Some(doc) = self.doc.as_mut() else { return false };
        let Some(previous) = doc.undo.pop() else { return false };
        doc.redo.push(std::mem::replace(&mut doc.project, previous));
        doc.dirty = true;
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(doc) = self.doc.as_mut() else { return false };
        let Some(next) = doc.redo.pop() else { return false };
        doc.undo.push(std::mem::replace(&mut doc.project, next));
        doc.dirty = true;
        true
    }

    /// Saves the open label to the library; returns its id.
    pub fn save(&mut self) -> Result<String, String> {
        let doc = self.doc.as_mut().ok_or("No label is open")?;
        // Another device saved this label while it was edited here: both versions stay, this
        // one as a label of its own.
        if let Some(newer) = doc.id.as_deref().and_then(|id| self.library.get(id)).filter(|m| Some(m.revision) != doc.base) {
            doc.project.name = format!("{} (this phone)", newer.name);
            doc.id = None;
        }
        let id = self.library.store(&doc.project, doc.id.as_deref(), None, &self.font)?;
        let base = self.revision(&id);
        let doc = self.doc.as_mut().ok_or("No label is open")?;
        doc.base = base;
        doc.id = Some(id.clone());
        doc.dirty = false;
        self.drop_draft();
        Ok(id)
    }

    /// Attaches a CSV or Excel file as the label's records.
    pub fn import_data(&mut self, path: &Path) -> Result<usize, String> {
        let source = data::load(path, 0)?;
        let count = source.count();
        self.edit()?.data = Some(std::sync::Arc::new(source));
        Ok(count)
    }

    pub fn clear_data(&mut self) -> Result<(), String> {
        self.edit()?.data = None;
        Ok(())
    }

    /// The label a job prints, filled in, with its pages, copies and whether it is the
    /// alignment sheet.
    fn run_of(&self, opts: &Value) -> Result<Run, String> {
        if let Some(id) = opts.get("run").and_then(Value::as_u64) {
            return self.runs.iter().find(|r| r.id == id).cloned().ok_or_else(|| "This print is over. Start it again".into());
        }
        // A job from another device brings its own label (with its data and pictures);
        // the label open here is left alone.
        let sent = match opts.get("project") {
            Some(value) => {
                let text = value.as_str().ok_or("Invalid remote label")?;
                let mut project: Project = serde_json::from_str(text)
                    .map_err(|e| format!("The label sent from the other device could not be read: {e}"))?;
                project.normalize();
                project.validate()?;
                Some(project)
            }
            None => None,
        };
        let p = match &sent {
            Some(p) => p,
            None => &self.doc()?.project,
        };
        // Values typed at print for the label's {{ask:Name}} fields.
        let answered;
        let p = match opts.get("answers").and_then(Value::as_object).filter(|a| !a.is_empty()) {
            Some(a) => {
                let answers = a.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string())).collect();
                answered = label_studio::data::answer_asks(p, &answers);
                &answered
            }
            None => p,
        };
        let num = |k: &str, d: f64| opts.get(k).and_then(Value::as_f64).unwrap_or(d);
        let (list, copies, alignment) = if sent.is_some() {
            let selected = relay::selection(opts)?;
            selected.check_bounds(p)?;
            (selected.pages, selected.copies, selected.alignment)
        } else {
            // Only local callers may omit the selection to print the first page.
            let alignment = opts.get("alignment").and_then(Value::as_bool).unwrap_or(false);
            let list = if alignment || opts.get("pages").is_none() {
                vec![0]
            } else {
                let list = relay::pages(opts)?;
                let total = pages(p);
                if list.iter().any(|page| *page >= total) {
                    return Err("A selected page is outside the label".into());
                }
                list
            };
            (list, num("copies", 1.).clamp(1., 999.) as u32, alignment)
        };
        // A copies column prints each record its own number of times (0 skips it).
        if alignment {
            return Ok(Run { id: 0, project: p.clone(), pages: list, copies, alignment: true, at: label_studio::clock::now() });
        }
        let (filled, pages) = label_studio::print_plan::expand(p, &list)?;
        Ok(Run { id: 0, project: filled, pages, copies, alignment: false, at: label_studio::clock::now() })
    }

    /// A run in parts. Label makers over Bluetooth get few labels at a time, so Stop acts soon.
    fn parts_of<'a>(run: &'a Run, opts: &Value) -> label_studio::print_plan::Parts<'a> {
        let p = &run.project;
        let dpi = opts.get("dpi").and_then(Value::as_f64).unwrap_or(203.).clamp(100., 600.) as u32;
        use label_studio::print::{repeats, Language};
        let output = opts.get("output").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let (most, repeats) = match opts.get("language").and_then(Value::as_str).unwrap_or("tspl") {
            "zpl" => (100, repeats(Language::Zpl, &output, run.copies)),
            "tspl" | "ipp" => (100, true),
            "escpos" => (100, false),
            _ => (20, false),
        };
        let size = label_studio::print_plan::part_size(p.width, p.height, dpi, 64).min(most);
        label_studio::print_plan::Parts::new(&run.pages, run.copies, repeats, size, &output)
    }

    /// Keeps what a print will make, as it is now: its number, and its labels before copies.
    /// `end_run` lets it go.
    pub fn freeze_run(&mut self, opts: &Value) -> Result<(u64, usize), String> {
        let run = self.run_of(opts)?;
        let labels = if run.alignment { 1 } else { label_studio::print_plan::totals(&run.project, &run.pages).1 };
        self.last_run += 1;
        self.runs.push(Run { id: self.last_run, ..run });
        Ok((self.last_run, labels))
    }

    /// Starts a print that goes out in parts (of a kept `run`, or of what `opts` name): its
    /// number, and the labels in each part, copies included. `encode` with `run` and `part`
    /// makes each. A phone sends a long run part by part: it can be stopped, and it never fills
    /// the memory. The whole run is checked here, before the first part goes out.
    pub fn start_run(&mut self, opts: &Value) -> Result<(u64, Vec<usize>), String> {
        let id = match opts.get("run").and_then(Value::as_u64) {
            Some(id) => id,
            None => self.freeze_run(opts)?.0,
        };
        // The labels carry the moment the print begins, not when it was asked for.
        if let Some(run) = self.runs.iter_mut().find(|r| r.id == id) {
            run.at = label_studio::clock::now();
        }
        let checked = self.parts_checked(id, opts);
        if checked.is_err() {
            self.end_run(id);
        }
        checked.map(|labels| (id, labels))
    }

    fn parts_checked(&self, id: u64, opts: &Value) -> Result<Vec<usize>, String> {
        let run = self.run_of(&json!({ "run": id }))?;
        let _clock = label_studio::clock::stop_at(run.at);
        let dpi = opts.get("dpi").and_then(Value::as_f64).unwrap_or(203.).clamp(100., 600.) as f32;
        let parts = Self::parts_of(&run, opts);
        if parts.count() == 0 {
            return Err("There is nothing to print".into());
        }
        if parts.count() > 1 && !run.alignment {
            render::check_rows(&run.project, Calibration::default(), dpi, &self.font, &run.pages)?;
        }
        // A sheet’s last row may hold fewer labels.
        let labels = |part: label_studio::print_plan::Part| {
            let each = if run.alignment { part.pages.len() } else { label_studio::print_plan::totals(&run.project, &part.pages).1 };
            each * part.copies as usize
        };
        Ok(parts.iter().map(labels).collect())
    }

    /// The print is over: sent, stopped or failed.
    pub fn end_run(&mut self, id: u64) {
        self.runs.retain(|r| r.id != id);
    }

    /// A complete print job in the printer's language.
    ///
    /// Options: `language` ("tspl" | "zpl" | "escpos"), `dpi`, `copies`, `pages` (page
    /// indexes), `darkness`, `speed`, `flip`, `offset_x`/`offset_y` (mm), `max_width_mm`
    /// (print-head width; wider labels are cropped around the centre, as the media is
    /// centred on the head), `alignment` (print the numbered ruler instead).
    /// With `run` and `part` (from 0) only that part of a print; see `start_run`.
    pub fn encode(&self, opts: &Value) -> Result<Vec<u8>, String> {
        let num = |k: &str, d: f64| opts.get(k).and_then(Value::as_f64).unwrap_or(d);
        let dpi = num("dpi", 203.).clamp(100., 600.) as u32;
        let run = self.run_of(opts)?;
        let _clock = label_studio::clock::stop_at(run.at);
        let (p, alignment) = (&run.project, run.alignment);
        let (before, list, copies, more) = match opts.get("part").and_then(Value::as_u64) {
            Some(part) => {
                let part = Self::parts_of(&run, opts).get(part as usize).ok_or("This job has no such part")?;
                (part.before, part.pages, part.copies, part.more)
            }
            None => (0, run.pages.clone(), run.copies, false),
        };
        let cal = Calibration {
            // The label's own offsets (from Weida files) plus the printer's adjustment.
            x: p.offset_x + num("offset_x", 0.) as f32,
            y: p.offset_y + num("offset_y", 0.) as f32,
            scale: 100.,
        };
        let mut images: Vec<image::RgbaImage> = Vec::with_capacity(list.len());
        for (i, row) in list.iter().enumerate() {
            // Another copy of the label before it is drawn already.
            let again = i > 0 && list[i - 1] == *row;
            let image = if again { images[i - 1].clone() } else { render::render_row(p, cal, dpi as f32, &self.font, alignment, *row)? };
            images.push(image);
        }
        let mut media = MediaSettings {
            width_mm: p.width,
            height_mm: p.height,
            gap_mm: num("gap", p.gap_mm as f64) as f32,
            darkness: num("darkness", p.print_darkness as f64).clamp(1., 15.) as u8,
            speed: num("speed", p.print_speed as f64).clamp(0., 14.) as u8,
            dpi,
            // The printer's setting and the label's: two flips cancel out.
            flip: opts.get("flip").and_then(Value::as_bool).unwrap_or(false) ^ p.print_flip,
            // The printer's cutter, peeler, label sensing and media type (its settings in the app).
            output: opts.get("output").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default(),
            before,
            more,
        };
        let head = num("max_width_mm", 0.) as f32;
        let language = opts.get("language").and_then(Value::as_str).unwrap_or("tspl");
        if language == "ipp" {
            // AirPrint / IPP: the printer takes pages, sent from here.
            let uri = opts.get("uri").and_then(Value::as_str).ok_or("No printer address")?;
            let target = label_studio::print::ipp::Target::parse(uri)?;
            for img in images.iter_mut() {
                label_studio::density::adjust(img, media.darkness);
            }
            label_studio::print::ipp::print(&target, &images, dpi, copies)?;
            return Ok(Vec::new());
        }
        let label_maker = matches!(language, "dothan" | "niimbot" | "phomemo_mini" | "phomemo_label" | "cat");
        if label_maker {
            // Label makers print across a narrow head: a label wider than the head but
            // short enough is turned to run along the tape.
            let head_dots = (head > 1.).then(|| (head * dpi as f32 / 25.4).round() as u32);
            // The label's own turn, unless the job names one.
            let label_turn = (p.print_rotate >= 0).then_some(p.print_rotate as u64);
            let turn = match opts.get("rotate").and_then(Value::as_u64).or(label_turn) {
                Some(r) => r as u32 % 360,
                // Only labels much wider than the head turn (tape-style label makers); a
                // 50 mm label on a 48 mm head prints straight with the edges trimmed.
                None => match head_dots {
                    Some(h) if images[0].width() * 4 > h * 5 && images[0].height() <= h => 90,
                    _ => 0,
                },
            };
            for img in images.iter_mut() {
                *img = match turn {
                    90 => image::imageops::rotate90(img),
                    180 => image::imageops::rotate180(img),
                    270 => image::imageops::rotate270(img),
                    _ => continue,
                };
            }
            if language != "dothan" {
                // Fit the head: crop around the centre, then encode in the brand's protocol.
                if let Some(h) = head_dots {
                    for img in images.iter_mut().filter(|i| i.width() > h) {
                        let x = (img.width() - h) / 2;
                        *img = image::imageops::crop_imm(img, x, 0, h, img.height()).to_image();
                    }
                }
                use label_studio::print::brands;
                return Ok(match language {
                    "niimbot" => brands::niimbot(&images, copies, media.darkness.div_ceil(3)).concat(),
                    "phomemo_mini" => brands::phomemo_mini(&images, copies, media.more),
                    "phomemo_label" => brands::phomemo_label(&images, copies, media.darkness),
                    _ => brands::cat(&images, copies, media.darkness),
                });
            }
            // Our darkness is the number WePrint shows (1–15); like WePrint, the printer
            // gets one less, within the levels it has.
            let levels = num("darkness_levels", 15.).clamp(2., 255.) as u8;
            let density = Some(media.darkness.saturating_sub(1).min(levels - 1));
            let opts = lang::DothanOptions {
                head_dots,
                density,
                keep: match opts.get("keep").and_then(Value::as_str) {
                    Some("left") => lang::Keep::Left,
                    Some("centre") => lang::Keep::Centre,
                    _ => lang::Keep::Right,
                },
            };
            return Ok(lang::dothan(&images, copies, opts));
        }
        if head > 1. && head < media.width_mm {
            let dots = |mm: f32| (mm * dpi as f32 / 25.4).round() as u32;
            for img in images.iter_mut() {
                let x = dots((media.width_mm - head) / 2.).min(img.width() - 1);
                let w = dots(head).min(img.width() - x).max(1);
                *img = image::imageops::crop_imm(img, x, 0, w, img.height()).to_image();
            }
            media.width_mm = head;
        }
        Ok(match language {
            "zpl" => lang::zpl(&images, copies, &media),
            "escpos" => lang::escpos(&images, copies, &media),
            _ => lang::tspl(&images, copies, &media),
        })
    }

    pub fn barcode_formats() -> Value {
        Value::Array(
            BarcodeFormat::ALL
                .iter()
                .map(|f| json!({ "value": serde_json::to_value(f).unwrap_or(Value::Null), "label": f.label() }))
                .collect(),
        )
    }

    pub fn fonts() -> Value {
        json!(label_studio::fonts::families())
    }
}

/// Copies an imported document to a private folder under its own name, so formats are
/// recognised by extension.
pub fn stage(src: &Path, dir: &Path, name: &str) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let safe: String = name
        .chars()
        .map(|c| if "<>:\"/\\|?*".contains(c) { '_' } else { c })
        .collect();
    let dest = dir.join(safe);
    std::fs::copy(src, &dest).map_err(|e| e.to_string())?;
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine(name: &str) -> (Engine, PathBuf) {
        let dir = std::env::temp_dir().join(format!("labelcore-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        (Engine::new(&dir, &dir, None).unwrap(), dir)
    }
    /// A sample label (private fixtures, see src/fixtures.rs of the library).
    fn fixture(rel: &str) -> Option<PathBuf> {
        label_studio::fixtures::path(rel)
    }

    #[test]
    fn import_open_edit_undo_save_and_print() {
        let (mut e, _dir) = engine("flow");
        let Some(sample) = fixture("btw/Protection Plus Black 4 up.btw") else { return };
        let id = e.import(&sample).unwrap();
        assert_eq!(e.list("protection black").as_array().unwrap().len(), 1);
        assert_eq!(e.list("zebra").as_array().unwrap().len(), 0);
        let info = e.open(&id).unwrap();
        assert_eq!(info["elements"].as_array().unwrap().len(), 4);
        assert_eq!(info["elements"][0]["kind"], "Qr");

        e.update(0, &json!({ "x": 20.5, "content": "NEW" })).unwrap();
        let info = e.info().unwrap();
        assert_eq!(info["elements"][0]["x"], 20.5);
        assert_eq!(info["elements"][0]["content"], "NEW");
        assert!(info["can_undo"].as_bool().unwrap());
        assert!(e.undo());
        assert_eq!(e.info().unwrap()["elements"][0]["content"], "LMPR-BL");
        assert!(e.redo());

        let added = e.add("barcode").unwrap();
        assert_eq!(added, 4);
        e.update(added, &json!({ "style": { "bold": true } })).unwrap();
        assert!(e.update(added, &json!({ "kind": "Nonsense" })).is_err());

        let (w, h, rgba) = e.render(0, 203.).unwrap();
        assert_eq!(rgba.len(), (w * h * 4) as usize);
        assert!(rgba.chunks(4).any(|p| p[0] == 0), "ink rendered");
        assert!(rgba.chunks(4).all(|p| p[3] == 255), "opaque for Android bitmaps");

        let job = e.encode(&json!({ "language": "tspl", "copies": 2, "max_width_mm": 106 })).unwrap();
        let text = String::from_utf8_lossy(&job);
        assert!(text.starts_with("SIZE 4.173,"), "{}", &text[..40]);
        assert!(text.contains("PRINT 1,2"));
        let zpl = e.encode(&json!({ "language": "zpl" })).unwrap();
        assert!(zpl.starts_with(b"~SD"));

        let saved = e.save().unwrap();
        assert_eq!(saved, id);
        assert!(!e.info().unwrap()["dirty"].as_bool().unwrap());
        assert_eq!(e.list("").as_array().unwrap()[0]["objects"], 5);
    }

    #[test]
    fn remote_refresh_only_replaces_a_clean_matching_preview() {
        let (mut e, _) = engine("refresh");
        e.create(50., 25., "Original").unwrap();
        let id = e.save().unwrap();
        e.library.rename(&id, "New name", "").unwrap();
        assert!(e.call("refresh_open", &json!({"id": "different"})).unwrap().is_null());
        assert_eq!(e.call("refresh_open", &json!({"id": id})).unwrap()["name"], "New name");
        e.add("text").unwrap();
        assert!(e.call("refresh_open", &json!({"id": id})).unwrap().is_null());
        assert_eq!(e.info().unwrap()["dirty"], true);
    }

    #[test]
    fn remote_print_never_substitutes_the_first_page_or_the_open_label() {
        let (mut e, _) = engine("remote-selection");
        e.create(50., 25., "Open label").unwrap();
        let project = serde_json::to_string(&Project::default()).unwrap();
        let mut opts = json!({ "project": project, "copies": 1, "language": "tspl" });
        assert!(e.encode(&opts).is_err());
        for invalid in [json!(null), json!([]), json!("0"), json!([1]), json!([0, 1]),
                        json!([-1]), json!([0, 0.5]), json!([0, "bad"])] {
            opts["pages"] = invalid;
            assert!(e.encode(&opts).is_err(), "{}", opts["pages"]);
        }
        opts["pages"] = json!([0]);
        opts["project"] = Value::Null;
        assert!(e.encode(&opts).is_err());
        assert!(e.encode(&json!({ "pages": [] })).is_err());
        assert!(e.encode(&json!({})).unwrap().starts_with(b"SIZE "));
    }

    #[test]
    fn unsaved_work_comes_back_after_the_app_was_closed() {
        let (mut e, dir) = engine("draft");
        e.create(50., 30., "Jam").unwrap();
        let id = e.save().unwrap();
        e.add("text").unwrap();
        e.keep_draft(&json!({ "editing": true })).unwrap();
        // The screen was rebuilt: the label is still open.
        let same = e.resume().unwrap();
        assert_eq!((same["restored"].as_bool(), same["place"]["editing"].as_bool()), (Some(false), Some(true)));
        drop(e);
        let again = || Engine::new(&dir, &dir, None).unwrap();
        let mut e = again();
        let back = e.resume().unwrap();
        assert_eq!(back["restored"], true);
        assert_eq!(back["info"]["elements"].as_array().unwrap().len(), 1);
        assert_eq!((back["info"]["id"].as_str(), back["info"]["dirty"].as_bool()), (Some(id.as_str()), Some(true)));
        // The label changed elsewhere, before the draft was written: neither version is lost.
        e.library.rename(&id, "Renamed elsewhere", "").unwrap();
        e.keep_draft(&Value::Null).unwrap();
        drop(e);
        let mut e = again();
        assert!(e.resume().unwrap()["info"]["id"].is_null());
        assert_ne!(e.save().unwrap(), id);
        // Changed elsewhere while it was open here: saving keeps both.
        e.open(&id).unwrap();
        e.call("add", &json!({ "kind": "text" })).unwrap();
        e.library.rename(&id, "Newer", "").unwrap();
        let copy = e.save().unwrap();
        assert!(copy != id && e.library.get(&id).unwrap().name == "Newer");
        assert_eq!(e.library.get(&copy).unwrap().name, "Newer (this phone)");
        assert_eq!(e.save().unwrap(), copy, "then it is a label like any other");
        // Saved or closed: nothing to bring back.
        drop(e);
        let mut e = again();
        assert!(e.resume().unwrap().is_null());
        e.create(50., 30., "Gone").unwrap();
        e.keep_draft(&Value::Null).unwrap();
        e.close();
        assert!(e.resume().unwrap().is_null());
    }

    #[test]
    fn importing_another_file_with_the_same_name_keeps_both() {
        let (mut e, dir) = engine("same-name");
        let path = dir.join("label.lsp");
        let write = |name: &str| std::fs::write(&path, serde_json::to_vec(&Project { name: name.into(), ..Default::default() }).unwrap()).unwrap();
        write("One");
        let one = e.import(&path).unwrap();
        assert_eq!(e.import(&path).unwrap(), one, "the same file again");
        write("Two");
        let two = e.import(&path).unwrap();
        assert_ne!(one, two);
        assert_eq!(e.library.load(&one).unwrap().name, "One");
    }

    #[test]
    fn remote_print_preserves_the_exact_pages_and_copies() {
        let (mut e, dir) = engine("remote-pages");
        e.create(50., 25., "Stock").unwrap();
        let csv = dir.join("stock.csv");
        std::fs::write(&csv, "SKU,Qty\nA1,0\nB2,1\nC3,2\n").unwrap();
        e.import_data(&csv).unwrap();
        let i = e.add("text").unwrap();
        e.update(i, &json!({ "content": "{{SKU}}" })).unwrap();
        let mut project = e.doc().unwrap().project.clone();
        let mut opts = json!({ "pages": [2, 0, 2], "copies": 2, "language": "tspl" });
        let expected = e.encode(&opts).unwrap();
        opts["project"] = json!(serde_json::to_string(&project).unwrap());
        assert_eq!(e.encode(&opts).unwrap(), expected);
        project.copies_column = Some("Qty".into());
        opts["project"] = json!(serde_json::to_string(&project).unwrap());
        opts["pages"] = json!([0]);
        assert!(e.encode(&opts).is_err());
        opts["alignment"] = json!(true);
        assert!(e.encode(&opts).unwrap().starts_with(b"SIZE "));
    }

    /// A record with a wrong value shows its own label without that object, never another record's.
    #[test]
    fn a_record_with_a_bad_value_is_drawn_without_it() {
        let (mut e, dir) = engine("bad-row");
        e.create(60., 30., "Stock").unwrap();
        let csv = dir.join("stock.csv");
        std::fs::write(&csv, "Name,EAN\nTea,4006381333931\nCoffee,123\n").unwrap();
        e.import_data(&csv).unwrap();
        let name = e.add("text").unwrap();
        e.update(name, &json!({ "content": "{{Name}}", "y": 22 })).unwrap();
        let code = e.add("barcode").unwrap();
        e.update(code, &json!({ "content": "{{EAN}}", "barcode_format": "Ean13", "width": 45, "height": 15 })).unwrap();
        let first = e.render(0, 150.).unwrap();
        assert_eq!(e.call("page_problems", &json!({})).unwrap(), json!([]));
        let second = e.render(1, 150.).unwrap();
        assert!(second.2 != first.2 && second.2.chunks(4).any(|p| p[0] < 100), "its own words are there");
        let problems = e.call("page_problems", &json!({})).unwrap();
        assert!(problems[0]["element"] == code && problems[0]["text"].as_str().unwrap().contains("EAN-13 needs 13 digits"), "{problems}");
        // The look before printing finds it from the first record on.
        let found = e.call("print_check", &json!({ "pages": [0, 1] })).unwrap();
        assert!(found[0]["stop"] == true && found[0]["record"] == 1 && found[0]["text"].as_str().unwrap().starts_with("Record 2: "), "{found}");
        assert!(e.encode(&json!({ "pages": [0, 1] })).unwrap_err().starts_with("Record 2: "));
    }

    #[test]
    fn new_label_with_data_has_one_page_per_record() {
        let (mut e, dir) = engine("data");
        e.create(50., 25., "Stock").unwrap();
        let csv = dir.join("stock.csv");
        std::fs::write(&csv, "SKU,Price\nA1,10\nA2,20\nA3,30\n").unwrap();
        assert_eq!(e.import_data(&csv).unwrap(), 3);
        let i = e.add("text").unwrap();
        e.update(i, &json!({ "content": "{{SKU}} ₹{{Price}}" })).unwrap();
        assert_eq!(e.info().unwrap()["pages"], 3);
        let job = e.encode(&json!({ "pages": [0, 2] })).unwrap();
        assert_eq!(String::from_utf8_lossy(&job).matches("PRINT 1,1").count(), 2);
        let id = e.save().unwrap();
        assert!(e.list("a2").as_array().unwrap().iter().any(|m| m["id"] == id.as_str()), "data is searchable");
    }
}
