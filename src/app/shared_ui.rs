//! "Shared items" in the account window, for owners and admins: every label, printer and
//! data file the team shares, who may use each, and what was deleted lately
//! (`workspace:items` on the service). Network calls run on a worker thread.
use super::theme;
use crate::sync::{uint, Cloud, UreqHttp};
use eframe::egui::{self, RichText};
use serde_json::{json, Value};
use std::sync::{mpsc, Arc, Mutex};

/// The kinds a filter shows, and one item's name.
const KINDS: [(&str, &str, &str); 4] = [
    ("template", "Labels", "Label"),
    ("printer", "Saved printers", "Printer"),
    ("device", "Printers on devices", "Printer on a device"),
    ("data", "Data files", "Data file"),
];

fn kind_name(kind: &str) -> &'static str {
    KINDS.iter().find(|(k, _, _)| *k == kind).map_or("Item", |(_, _, one)| one)
}

#[derive(Clone, Copy, PartialEq)]
enum Who {
    Everyone,
    Admins,
    Chosen,
}

/// The item whose access is being changed.
struct Editing {
    kind: String,
    id: String,
    who: Who,
    people: Vec<String>,
}

/// The list as fetched, and what to say after a change ("" after a plain fetch).
type Answer = Result<(Value, &'static str), String>;

#[derive(Default)]
pub struct SharedItems {
    list: Option<Value>,
    rx: Option<mpsc::Receiver<Answer>>,
    query: String,
    /// Only this kind; "" shows all.
    kind: &'static str,
    editing: Option<Editing>,
    message: Option<(String, bool)>,
    /// Something changed here: the apps' own copies should be fetched again.
    pub changed: bool,
}

/// "Everyone", "Owner and admins", "2 chosen people".
fn who_text(access: &Value) -> String {
    match access.as_array().map(Vec::len) {
        None => "Everyone".into(),
        Some(0) => "Owner and admins".into(),
        Some(1) => "1 chosen person".into(),
        Some(n) => format!("{n} chosen people"),
    }
}

impl SharedItems {
    /// Fetches the list again when the tab opens, showing only `find` when given.
    pub fn reset(&mut self, find: &str) {
        *self = Self { query: find.to_string(), changed: self.changed, ..Self::default() };
    }

    /// For UI tests: this list, without the network.
    #[cfg(test)]
    pub fn set_for_test(&mut self, list: Value, edit: usize) {
        let item = list["items"][edit].clone();
        self.list = Some(list);
        self.edit(&item);
    }

    fn edit(&mut self, item: &Value) {
        let people: Vec<String> = item["access"].as_array().into_iter().flatten().filter_map(|p| p.as_str().map(str::to_string)).collect();
        self.editing = Some(Editing {
            kind: item["kind"].as_str().unwrap_or("").into(),
            id: item["id"].as_str().unwrap_or("").into(),
            who: if item["access"].is_null() { Who::Everyone } else if people.is_empty() { Who::Admins } else { Who::Chosen },
            people,
        });
    }

    /// Runs a change (None: nothing to change), then fetches the list.
    fn run(&mut self, ctx: &egui::Context, cloud: &Arc<Mutex<Cloud>>, change: Option<(&'static str, Value, &'static str)>) {
        if self.rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let (cloud, ctx) = (cloud.clone(), ctx.clone());
        std::thread::spawn(move || {
            let cloud = cloud.lock().unwrap_or_else(|e| e.into_inner());
            let changed = match change {
                Some((path, args, said)) => cloud.call_authed(&UreqHttp, "mutation", path, args).map(|_| said),
                None => Ok(""),
            };
            let answer = changed.and_then(|said| Ok((cloud.call_authed(&UreqHttp, "query", "workspace:items", json!({}))?, said)));
            let _ = tx.send(answer);
            ctx.request_repaint();
        });
        self.rx = Some(rx);
    }

    fn poll(&mut self) {
        let Some(answer) = self.rx.as_ref().and_then(|rx| rx.try_recv().ok()) else { return };
        self.rx = None;
        match answer {
            Ok((list, said)) => {
                self.list = Some(list);
                if !said.is_empty() {
                    self.message = Some((said.into(), false));
                    self.editing = None;
                    self.changed = true;
                }
            }
            // A server of one's own from before this.
            Err(e) if e.contains("Could not find public function") => {
                self.message = Some(("This server needs an update to share items with a team.".into(), true));
                self.list = Some(Value::Null);
            }
            Err(e) => {
                self.message = Some((e, true));
                self.list.get_or_insert(Value::Null);
            }
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, cloud: &Arc<Mutex<Cloud>>) {
        self.poll();
        let pal = theme::palette(ui.ctx());
        let ctx = ui.ctx().clone();
        if self.list.is_none() {
            self.run(&ctx, cloud, None);
        }
        ui.label(RichText::new("Everything here is shared with the whole team unless you restrict it. Owners and admins always have access.").color(pal.muted));
        if let Some((text, error)) = &self.message {
            ui.colored_label(if *error { pal.danger } else { pal.success }, text);
        }
        ui.add_space(4.);
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.query).hint_text(theme::hint(ui, "Search names")).desired_width(190.));
            egui::ComboBox::from_id_salt("shared-kind")
                .selected_text(KINDS.iter().find(|(k, _, _)| *k == self.kind).map_or("All items", |(_, many, _)| many))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.kind, "", "All items");
                    for (kind, many, _) in KINDS {
                        ui.selectable_value(&mut self.kind, kind, many);
                    }
                });
            if self.rx.is_some() {
                ui.spinner();
            } else if theme::icon_button(ui, "refresh", "Refresh the list").clicked() {
                self.run(&ctx, cloud, None);
            }
        });
        ui.add_space(4.);
        let list = self.list.clone().unwrap_or(Value::Null);
        let q = self.query.trim().to_lowercase();
        let shown = |v: &Value| -> Vec<Value> {
            v.as_array()
                .into_iter()
                .flatten()
                .filter(|i| (self.kind.is_empty() || i["kind"] == self.kind) && i["name"].as_str().unwrap_or("").to_lowercase().contains(&q))
                .cloned()
                .collect()
        };
        let (items, deleted) = (shown(&list["items"]), shown(&list["deleted"]));
        if items.is_empty() && list.is_object() {
            ui.label(RichText::new(if q.is_empty() { "Nothing is shared yet. Labels kept in the cloud, saved printers and data files appear here." } else { "Nothing matches." }).color(pal.muted));
        }
        for item in items.iter().take(300) {
            self.row(ui, cloud, item, &list["people"]);
        }
        if items.len() > 300 {
            ui.label(RichText::new(format!("{} more: search to find them.", items.len() - 300)).color(pal.muted));
        }
        if !deleted.is_empty() {
            theme::section(ui, "Deleted in the last 30 days");
            for d in deleted.iter().take(100) {
                ui.horizontal(|ui| {
                    name_cell(ui, d, &format!("{} · deleted by {} on {}", kind_name(d["kind"].as_str().unwrap_or("")), d["by"].as_str().unwrap_or(""), super::plan_ui::date(uint(&d["deleted"]).unwrap_or(0))));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add_enabled(self.rx.is_none(), egui::Button::new("Restore")).on_hover_text("Bring it back for everyone who could use it").clicked() {
                            self.run(&ctx, cloud, Some(("workspace:restore", json!({ "kind": d["kind"], "id": d["id"] }), "Restored.")));
                        }
                    });
                });
            }
        }
    }

    fn row(&mut self, ui: &mut egui::Ui, cloud: &Arc<Mutex<Cloud>>, item: &Value, people: &Value) {
        let pal = theme::palette(ui.ctx());
        let kind = item["kind"].as_str().unwrap_or("");
        let open = self.editing.as_ref().is_some_and(|e| item["kind"] == e.kind.as_str() && item["id"] == e.id.as_str());
        ui.horizontal(|ui| {
            name_cell(ui, item, &format!("{} · {}", kind_name(kind), item["by"].as_str().unwrap_or("")));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let restricted = !item["access"].is_null();
                let text = RichText::new(who_text(&item["access"])).color(if restricted { pal.warning } else { pal.text });
                let icon = theme::icon_image(ui, if restricted { "lock" } else { "user" }, 14., if restricted { pal.warning } else { pal.muted });
                if ui.add(egui::Button::image_and_text(icon, text)).on_hover_text("Who can use this").clicked() {
                    if open {
                        self.editing = None;
                    } else {
                        self.edit(item);
                    }
                }
            });
        });
        if open {
            self.access_form(ui, cloud, people);
        }
    }

    /// Everyone, owner and admins, or chosen people; drawn under the item.
    fn access_form(&mut self, ui: &mut egui::Ui, cloud: &Arc<Mutex<Cloud>>, people: &Value) {
        let pal = theme::palette(ui.ctx());
        let idle = self.rx.is_none();
        let Some(e) = &mut self.editing else { return };
        let mut done = None;
        egui::Frame::new().stroke(egui::Stroke::new(1_f32, pal.border)).corner_radius(8).inner_margin(10).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Who can use this").strong());
            ui.radio_value(&mut e.who, Who::Everyone, "Everyone in the team");
            ui.radio_value(&mut e.who, Who::Admins, "Only the owner and admins");
            let others: Vec<&Value> = people.as_array().into_iter().flatten().filter(|p| p["always"] != true).collect();
            ui.add_enabled_ui(!others.is_empty(), |ui| ui.radio_value(&mut e.who, Who::Chosen, "Chosen people, the owner and admins"))
                .inner
                .on_disabled_hover_text("Everyone in this team is an owner or admin");
            if e.who == Who::Chosen {
                ui.indent("people", |ui| {
                    // Square, so they do not look like the radio buttons above.
                    let w = &mut ui.visuals_mut().widgets;
                    for v in [&mut w.inactive, &mut w.hovered, &mut w.active] {
                        v.corner_radius = egui::CornerRadius::same(3);
                        v.bg_stroke = egui::Stroke::new(1_f32, pal.muted);
                    }
                    for p in others {
                        let id = p["id"].as_str().unwrap_or("");
                        let mut on = e.people.iter().any(|x| x == id);
                        if ui.checkbox(&mut on, p["email"].as_str().unwrap_or("")).changed() {
                            e.people.retain(|x| x != id);
                            if on {
                                e.people.push(id.to_string());
                            }
                        }
                    }
                });
            }
            ui.horizontal(|ui| {
                let ready = idle && (e.who != Who::Chosen || !e.people.is_empty());
                if ui.add_enabled_ui(ready, |ui| theme::primary_button(ui, None, "Save")).inner.clicked() {
                    done = Some(true);
                }
                if ui.button("Cancel").clicked() {
                    done = Some(false);
                }
            });
        });
        ui.add_space(4.);
        match done {
            Some(true) => {
                let access = match e.who {
                    Who::Everyone => Value::Null,
                    Who::Admins => json!([]),
                    Who::Chosen => json!(e.people),
                };
                let args = json!({ "kind": e.kind, "id": e.id, "access": access });
                let ctx = ui.ctx().clone();
                self.run(&ctx, cloud, Some(("workspace:setAccess", args, "Saved. Other devices follow at their next sync.")));
            }
            Some(false) => self.editing = None,
            None => {}
        }
    }
}

/// An item's name with a line of detail, leaving room for a button.
fn name_cell(ui: &mut egui::Ui, item: &Value, detail: &str) {
    let pal = theme::palette(ui.ctx());
    ui.vertical(|ui| {
        ui.set_width((ui.available_width() - 170.).max(120.));
        ui.spacing_mut().item_spacing.y = 1.;
        ui.add(egui::Label::new(item["name"].as_str().unwrap_or("")).truncate());
        ui.add(egui::Label::new(RichText::new(detail).color(pal.muted).small()).truncate());
        ui.add_space(5.);
    });
}
