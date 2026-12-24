//! Account window: the plan and what is used of it, and the team. Editions add tabs
//! and plan sections through `ext::Extension`.
//! Network calls run on a worker thread with the account shared by the cloud panel.
use super::{ext, theme};
use eframe::egui::{self, vec2, RichText};
use crate::sync::{account::Plan, uint, Cloud, UreqHttp};
use serde_json::{json, Value};
use std::sync::{mpsc, Arc, Mutex};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tab {
    Account,
    Plan,
    Team,
    /// What the team shares and who may use it (shared_ui.rs; owners and admins).
    Shared,
    /// A tab an edition added (`ext::Extension::account_tabs`).
    Ext(&'static str),
}

enum Reply {
    Plan(Result<Plan, String>),
    Team(Result<Value, String>),
    Changed(Result<Value, String>, &'static str),
    Released(Result<(), String>),
}

/// Something that needs a second click.
#[derive(Clone, PartialEq)]
enum Confirm {
    /// Take a print station off the plan: (key, name).
    Release(String, String),
    Remove(String, String),
    Transfer(String, String),
    Leave,
}

pub struct PlanWindow {
    pub open: bool,
    pub tab: Tab,
    rx: Option<mpsc::Receiver<Reply>>,
    working: &'static str,
    team: Option<Value>,
    invite_email: String,
    invite_role: String,
    invited: Option<Value>,
    join_code: String,
    org_name: String,
    confirm: Option<Confirm>,
    message: Option<(String, bool)>,
    pub shared: super::shared_ui::SharedItems,
    /// The plan changed (purchase, team change): the cloud panel re-reads it.
    pub plan_changed: bool,
}

const ROLE_NAMES: [(&str, &str); 4] = [
    ("owner", "Owner"),
    ("admin", "Admin"),
    ("editor", "Editor"),
    ("print", "Print-only"),
];

fn role_name(role: &str) -> &'static str {
    ROLE_NAMES
        .iter()
        .find(|(r, _)| *r == role)
        .map_or("Member", |(_, n)| n)
}

fn role_tip(role: &str) -> &'static str {
    match role {
        "owner" => "Everything, including billing and handing the team over",
        "admin" => "Designs labels and manages people, but not billing",
        "editor" => "Designs and saves labels, and prints",
        _ => "Prints the team's labels and fills in their data; does not change designs. Free on Team and Business.",
    }
}

pub fn date(ms: u64) -> String {
    chrono::DateTime::from_timestamp_millis(ms as i64)
        .map(|t| {
            t.with_timezone(&chrono::Local)
                .format("%d %b %Y")
                .to_string()
        })
        .unwrap_or_default()
}

impl PlanWindow {
    pub fn new() -> Self {
        Self {
            open: false,
            tab: Tab::Plan,
            rx: None,
            working: "",
            team: None,
            invite_email: String::new(),
            invite_role: "editor".into(),
            invited: None,
            join_code: String::new(),
            org_name: String::new(),
            confirm: None,
            message: None,
            shared: Default::default(),
            plan_changed: false,
        }
    }

    /// Opens on a tab and fetches what it shows.
    pub fn show_tab(&mut self, tab: Tab) {
        self.open = true;
        self.tab = tab;
        self.team = None;
        self.message = None;
        self.shared.reset("");
    }

    /// Opens the shared items at one of them.
    pub fn show_shared(&mut self, name: &str) {
        self.show_tab(Tab::Shared);
        self.shared.reset(name);
    }

    fn busy(&self) -> bool {
        self.rx.is_some()
    }

    /// For UI tests: show a team without the network.
    #[cfg(test)]
    pub fn set_team(&mut self, team: Value, invited: Option<Value>) {
        self.org_name = team["org"]["name"].as_str().unwrap_or("").to_string();
        self.team = Some(team);
        self.invited = invited;
    }

    fn run(
        &mut self,
        ctx: &egui::Context,
        cloud: &Arc<Mutex<Cloud>>,
        what: &'static str,
        work: impl FnOnce(&mut Cloud) -> Reply + Send + 'static,
    ) {
        if self.busy() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let (cloud, ctx) = (cloud.clone(), ctx.clone());
        std::thread::spawn(move || {
            let reply = work(&mut cloud.lock().unwrap_or_else(|e| e.into_inner()));
            let _ = tx.send(reply);
            ctx.request_repaint();
        });
        self.rx = Some(rx);
        self.working = what;
    }

    fn poll(&mut self) {
        let Some(reply) = self.rx.as_ref().and_then(|rx| rx.try_recv().ok()) else {
            return;
        };
        self.rx = None;
        self.working = "";
        match reply {
            Reply::Plan(r) => {
                self.plan_changed = true;
                if let Err(e) = r {
                    self.message = Some((e, true));
                }
            }
            Reply::Team(Ok(v)) => {
                self.org_name = v["org"]["name"].as_str().unwrap_or("").to_string();
                self.team = Some(v);
            }
            Reply::Team(Err(e)) => {
                self.team = Some(Value::Null);
                self.message = Some((e, true));
            }
            Reply::Changed(Ok(v), what) => {
                self.plan_changed = true;
                self.team = None;
                self.confirm = None;
                if what == "invite" {
                    self.invited = Some(v);
                    self.invite_email.clear();
                } else {
                    self.message = Some((
                        match what {
                            "join" => format!(
                                "You joined {}.",
                                v["org"]["name"].as_str().unwrap_or("the team")
                            ),
                            "leave" => {
                                "You left the team. You are back in your own workspace.".into()
                            }
                            "remove" => "Removed from the team.".into(),
                            "transfer" => {
                                "The team has a new owner. You are now an admin (or editor).".into()
                            }
                            "switchTo" => {
                                "Switched. Labels and the plan now come from this workspace.".into()
                            }
                            "revoke" => "Invitation withdrawn.".into(),
                            "rename" => "Renamed.".into(),
                            _ => "Saved.".into(),
                        },
                        false,
                    ));
                }
            }
            Reply::Changed(Err(e), _) => self.message = Some((e, true)),
            Reply::Released(r) => {
                self.plan_changed = true;
                self.message = Some(match r {
                    Ok(()) => (
                        "Removed from the plan. Another computer or phone can print in its place.".into(),
                        false,
                    ),
                    Err(e) => (e, true),
                });
            }
        }
    }

    pub fn window(
        &mut self,
        ctx: &egui::Context,
        account: &mut super::cloud::CloudPanel,
        library: &crate::library::Library,
        extension: &mut dyn ext::Extension,
    ) {
        self.poll();
        if !self.open {
            return;
        }
        let mut open = self.open;
        let signed_in = account.signed_in();
        let cloud = &account.handle();
        let plan = &account.plan().clone();
        let details = account.plan_details().cloned();
        let details = details.as_ref();
        egui::Window::new(if signed_in { "Your account, plan and team" } else { "Account and settings" })
            .id(egui::Id::new("plan-window"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size(if signed_in { vec2(880., 560.) } else { vec2(520., 720.) })
            .min_width(440.)
            .anchor(egui::Align2::RIGHT_TOP, vec2(-12., 56.))
            .show(ctx, |ui| {
                let cx = ext::Cx { ctx, cloud, plan, details, signed_in };
                let mut tabs = vec![(Tab::Account, "Account", "user")];
                if signed_in {
                    tabs.push((Tab::Plan, "Plan & usage", "star"));
                    tabs.push((Tab::Team, "Team", "users"));
                    if plan.in_team() && matches!(plan.role.as_str(), "owner" | "admin") {
                        tabs.push((Tab::Shared, "Shared items", "share-2"));
                    }
                }
                for t in extension.account_tabs(&cx) {
                    tabs.push((Tab::Ext(t.id), t.title, t.icon));
                }
                if !tabs.iter().any(|(tab, _, _)| *tab == self.tab) {
                    self.show_tab(Tab::Account);
                }
                if tabs.len() > 1 {
                    ui.horizontal_wrapped(|ui| {
                        for (tab, label, icon) in tabs {
                            let pal = theme::palette(ui.ctx());
                            let on = self.tab == tab;
                            let color = if on { pal.accent } else { pal.muted };
                            if ui
                                .add(
                                    egui::Button::image_and_text(
                                        theme::icon_image(ui, icon, 15., color),
                                        RichText::new(label).color(color).strong(),
                                    )
                                    .fill(if on {
                                        pal.accent_soft
                                    } else {
                                        egui::Color32::TRANSPARENT
                                    })
                                    .stroke(egui::Stroke::NONE),
                                )
                                .clicked()
                            {
                                self.tab = tab;
                                self.message = None;
                                if tab == Tab::Team {
                                    self.team = None;
                                }
                                if tab == Tab::Shared {
                                    self.shared.reset("");
                                }
                            }
                        }
                    });
                    ui.separator();
                }
                if self.busy() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new(self.working).small());
                    });
                }
                if let Some((text, error)) = &self.message {
                    let pal = theme::palette(ui.ctx());
                    ui.colored_label(if *error { pal.danger } else { pal.success }, text);
                    ui.add_space(4.);
                }
                egui::ScrollArea::vertical()
                    .id_salt(("account-page", self.tab))
                    .auto_shrink([false, true])
                    .show(ui, |ui| match self.tab {
                        Tab::Account => account.ui(ui, library),
                        Tab::Plan => {
                            self.plan_tab(ui, cloud, plan, details);
                            extension.plan_extras(ui, &cx);
                        }
                        Tab::Team => self.team_tab(ui, cloud, plan, details),
                        Tab::Shared => self.shared.ui(ui, cloud),
                        Tab::Ext(id) => extension.account_tab(id, ui, &cx),
                    });
            });
        self.open = open;
    }

    fn plan_tab(
        &mut self,
        ui: &mut egui::Ui,
        cloud: &Arc<Mutex<Cloud>>,
        plan: &Plan,
        details: Option<&Value>,
    ) {
        let pal = theme::palette(ui.ctx());
        let ctx = ui.ctx().clone();
        let color = match plan.source.as_str() {
            "trial" if plan.trial_days_left <= 3 => pal.warning,
            "trial" => pal.accent,
            "subscription" | "internal" => pal.success,
            _ => pal.muted,
        };
        ui.horizontal(|ui| {
            theme::chip(ui, &plan.title(), color);
            if !plan.org_name.is_empty() {
                ui.label(
                    RichText::new(format!(
                        "{} · you are {}",
                        plan.org_name,
                        role_name(&plan.role)
                    ))
                    .color(pal.muted),
                );
            }
        });
        let explain = match plan.source.as_str() {
            "community" => "Your own LL Studio server: no limits on printers, devices or labels. Outgrown it? LL Studio Cloud runs it for you, with roles, logs, live data and the Print API; moving takes a few minutes (see \"Moving to LL Studio Cloud\" in the server guide).".to_string(),
            "trial" => format!(
                "A trial until {}. Nothing is deleted when it ends.",
                date(details.and_then(|d| uint(&d["trialEnds"])).unwrap_or(0))
            ),
            "offline" => "LL Studio could not check your plan for 14 days, so it works with the basics until it reaches the server again.".into(),
            "none" => "Signed out: LL Studio works on this device only.".into(),
            _ => format!("{} plan.", plan.title()),
        };
        ui.label(RichText::new(explain).color(if plan.source == "offline" {
            pal.warning
        } else {
            pal.muted
        }));
        if plan.offline && plan.source != "offline" {
            ui.label(
                RichText::new(format!(
                    "Offline: using the plan as checked on {}.",
                    date(plan.checked)
                ))
                .color(pal.warning)
                .small(),
            );
        }

        theme::section(ui, "Usage");
        let used = |what: &str| details.and_then(|d| d["usage"][what]["list"].as_array());
        if let Some(list) = used("stations") {
            meter(
                ui,
                "Print stations",
                plan.stations_used,
                plan.stations,
                "A print station is a computer or phone that prints on printers of its own, on as many as you like. It counts once it prints, and stops counting after 30 days unused.",
            );
            for p in list {
                ui.horizontal(|ui| {
                    ui.add_space(12.);
                    let locked = p["locked"].as_bool().unwrap_or(false);
                    ui.label(RichText::new(p["name"].as_str().unwrap_or("Computer")).color(if locked { pal.muted } else { pal.text }));
                    ui.label(RichText::new(format!("last printed {}", date(uint(&p["last"]).unwrap_or(0)))).color(pal.muted).small());
                    if locked {
                        theme::chip(ui, "Over the limit", pal.warning).on_hover_text("It cannot print on the current plan; remove another one or add a station");
                    }
                    if plan.can_manage || plan.role == "owner" {
                        let key = p["key"].as_str().unwrap_or("").to_string();
                        let name = p["name"].as_str().unwrap_or("Computer").to_string();
                        if ui.small_button("Remove from plan").on_hover_text("Make room for another computer or phone. This one cannot print on the plan for 30 days.").clicked() {
                            self.confirm = Some(Confirm::Release(key, name));
                        }
                    }
                });
            }
        }
        if let Some(Confirm::Release(key, name)) = self.confirm.clone() {
            confirm(
                ui,
                &format!("Remove {name} from the plan? Another computer or phone can print in its place, but {name} cannot print on this plan for 30 days. Up to 3 can be removed per 30 days."),
                "Remove",
                |yes| {
                    self.confirm = None;
                    if yes {
                        let key = key.clone();
                        self.run(&ctx, cloud, "Removing…", move |c| {
                            let r = c.release_station(&UreqHttp, &key);
                            let _ = c.refresh_plan(&UreqHttp);
                            Reply::Released(r)
                        });
                    }
                },
            );
        }
        if let Some(list) = used("printers") {
            let names: Vec<&str> = list.iter().filter_map(|p| p["name"].as_str()).collect();
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Printers").color(pal.muted));
                ui.label(format!("{} in use, no limit", names.len())).on_hover_text(names.join("\n"));
            });
            if let Some(rule) = details.and_then(|d| uint(&d["usage"]["printers"]["rule"])) {
                ui.label(RichText::new(format!("Your plan is from before print stations: {rule} printers also print from any other computer or phone.")).color(pal.muted).small());
            }
        }
        meter(
            ui,
            "Editors",
            plan.editors_used,
            plan.editors,
            "People who design and save labels (owner, admins, editors).",
        );
        if plan.team {
            ui.label(
                RichText::new(format!(
                    "Print-only people: {} (free, unlimited)",
                    plan.print_only
                ))
                .color(pal.muted),
            );
        }
        if plan.devices_flagged {
            ui.colored_label(pal.warning, "Many devices are signed in to this plan. Each person should use their own account; invite them to the team.");
        }

        ui.add_space(6.);
        if ui
            .add_enabled(!self.busy(), egui::Button::new("Check again"))
            .on_hover_text("Ask for the plan now (after a purchase)")
            .clicked()
        {
            self.run(&ctx, cloud, "Checking…", |c| {
                Reply::Plan(c.refresh_plan(&UreqHttp))
            });
        }
    }

    fn change(
        &mut self,
        ctx: &egui::Context,
        cloud: &Arc<Mutex<Cloud>>,
        what: &'static str,
        args: Value,
    ) {
        self.message = None;
        self.run(ctx, cloud, "Saving…", move |c| {
            Reply::Changed(c.team_change(&UreqHttp, what, args), what)
        });
    }

    fn team_tab(
        &mut self,
        ui: &mut egui::Ui,
        cloud: &Arc<Mutex<Cloud>>,
        plan: &Plan,
        details: Option<&Value>,
    ) {
        let pal = theme::palette(ui.ctx());
        let ctx = ui.ctx().clone();
        if self.team.is_some() && ui.add_enabled(!self.busy(), egui::Button::new("Refresh team")).clicked() {
            self.team = None;
            self.message = None;
        }
        if self.team.is_none() && !self.busy() {
            self.run(&ctx, cloud, "Loading…", |c| {
                Reply::Team(c.team(&UreqHttp))
            });
        }
        // Workspaces: the own one and any teams joined.
        if let Some(orgs) = details
            .and_then(|d| d["orgs"].as_array())
            .filter(|o| o.len() > 1)
        {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Working in").color(pal.muted));
                let current = orgs
                    .iter()
                    .find(|o| o["current"].as_bool() == Some(true))
                    .and_then(|o| o["name"].as_str())
                    .unwrap_or("");
                egui::ComboBox::from_id_salt("org-switch")
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        for o in orgs {
                            let name = format!(
                                "{} ({})",
                                o["name"].as_str().unwrap_or(""),
                                role_name(o["role"].as_str().unwrap_or(""))
                            );
                            if ui
                                .selectable_label(o["current"].as_bool() == Some(true), name)
                                .clicked()
                            {
                                let id = o["id"].as_str().unwrap_or("").to_string();
                                self.change(&ctx, cloud, "switchTo", json!({ "orgId": id }));
                            }
                        }
                    });
            });
        }
        if !plan.team {
            notice(
                ui,
                pal.accent,
                "Your plan has no team: one person designs and prints. See \"Plan & usage\" for plans with a team.",
            );
        }
        if let Some(team) = self.team.clone().filter(|t| !t.is_null()) {
            let manage = team["canManage"].as_bool().unwrap_or(false);
            let me_owner = team["role"] == "owner";
            ui.horizontal(|ui| {
                if manage {
                    ui.add(egui::TextEdit::singleline(&mut self.org_name).desired_width(220.))
                        .on_hover_text("The team's name, as members see it");
                    if self.org_name.trim() != team["org"]["name"].as_str().unwrap_or("")
                        && ui.small_button("Rename").clicked()
                    {
                        let name = self.org_name.trim().to_string();
                        self.change(&ctx, cloud, "rename", json!({ "name": name }));
                    }
                } else {
                    ui.label(RichText::new(team["org"]["name"].as_str().unwrap_or("")).strong());
                }
                let used = uint(&team["editors"]["used"]).unwrap_or(0) as u32;
                let limit = uint(&team["editors"]["limit"]).map(|n| n as u32);
                ui.label(
                    RichText::new(format!("Editors {}", Plan::of(used, limit))).color(pal.muted),
                );
            });
            theme::section(ui, "People");
            let roles: Vec<String> = team["roles"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|r| r.as_str())
                .filter(|r| *r != "owner")
                .map(str::to_string)
                .collect();
            for m in team["members"].as_array().cloned().unwrap_or_default() {
                let id = m["id"].as_str().unwrap_or("").to_string();
                let email = m["email"].as_str().unwrap_or("").to_string();
                let role = m["role"].as_str().unwrap_or("").to_string();
                let you = m["you"].as_bool().unwrap_or(false);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(if you { format!("{email} (you)") } else { email.clone() }));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let editable = manage && !you && role != "owner" && (me_owner || role != "admin");
                        if editable {
                            if ui.small_button("Remove").on_hover_text("They lose access to the team's labels, printers and data; the team keeps what they made").clicked() {
                                self.confirm = Some(Confirm::Remove(id.clone(), email.clone()));
                            }
                            if me_owner && ui.small_button("Make owner").on_hover_text("Hand the team and its billing to them; you become an admin").clicked() {
                                self.confirm = Some(Confirm::Transfer(id.clone(), email.clone()));
                            }
                            let mut chosen = role.clone();
                            egui::ComboBox::from_id_salt(("role", &id)).selected_text(role_name(&role)).show_ui(ui, |ui| {
                                for r in &roles {
                                    if r == "admin" && !me_owner {
                                        continue;
                                    }
                                    ui.selectable_value(&mut chosen, r.clone(), role_name(r)).on_hover_text(role_tip(r));
                                }
                            });
                            if chosen != role {
                                self.change(&ctx, cloud, "setRole", json!({ "userId": id, "role": chosen }));
                            }
                        } else {
                            theme::chip(ui, role_name(&role), if role == "owner" { pal.accent } else { pal.muted }).on_hover_text(role_tip(&role));
                        }
                    });
                });
            }
            match self.confirm.clone() {
                Some(Confirm::Remove(id, email)) => confirm(
                    ui,
                    &format!("Remove {email} from the team? The team keeps the labels they shared; their devices lose the team's at the next sync."),
                    "Remove",
                    |yes| {
                        if yes {
                            self.change(&ctx, cloud, "remove", json!({ "userId": id }));
                        } else {
                            self.confirm = None;
                        }
                    },
                ),
                Some(Confirm::Transfer(id, email)) => confirm(
                    ui,
                    &format!("Make {email} the owner? They get billing; you become an admin."),
                    "Make owner",
                    |yes| {
                        if yes {
                            self.change(&ctx, cloud, "transfer", json!({ "userId": id }));
                        } else {
                            self.confirm = None;
                        }
                    },
                ),
                _ => {}
            }
            if manage {
                theme::section(ui, "Invite someone");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.invite_email)
                            .hint_text(theme::hint(ui, "Their email"))
                            .desired_width(200.),
                    );
                    egui::ComboBox::from_id_salt("invite-role")
                        .selected_text(role_name(&self.invite_role))
                        .show_ui(ui, |ui| {
                            for r in &roles {
                                if r == "admin" && !me_owner {
                                    continue;
                                }
                                ui.selectable_value(&mut self.invite_role, r.clone(), role_name(r))
                                    .on_hover_text(role_tip(r));
                            }
                        });
                    let ready = self.invite_email.contains('@') && !self.busy();
                    if ui.add_enabled(ready, egui::Button::new("Invite")).clicked() {
                        let args =
                            json!({ "email": self.invite_email.trim(), "role": self.invite_role });
                        self.change(&ctx, cloud, "invite", args);
                    }
                });
                ui.label(
                    RichText::new(role_tip(&self.invite_role))
                        .color(pal.muted)
                        .small(),
                );
                if let Some(inv) = self.invited.clone() {
                    let link = inv["link"].as_str().unwrap_or("").to_string();
                    let code = inv["code"].as_str().unwrap_or("").to_string();
                    egui::Frame::new().fill(pal.accent_soft).corner_radius(8).inner_margin(10).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(format!("Send this to {}:", inv["email"].as_str().unwrap_or("them"))).strong());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&code).monospace().size(16.));
                            if ui.small_button("Copy link").clicked() {
                                ui.ctx().copy_text(link.clone());
                                self.message = Some(("Link copied".into(), false));
                            }
                        });
                        ui.label(RichText::new(format!("They sign in to LL Studio with that email, then Team > Join a team, and enter the code (or open {link}). It works for 14 days.")).small().color(pal.muted));
                    });
                }
                let invites = team["invites"].as_array().cloned().unwrap_or_default();
                if !invites.is_empty() {
                    theme::section(ui, "Waiting to join");
                    for i in invites {
                        ui.horizontal(|ui| {
                            ui.label(i["email"].as_str().unwrap_or(""));
                            ui.label(
                                RichText::new(format!(
                                    "{} · until {}",
                                    role_name(i["role"].as_str().unwrap_or("")),
                                    date(uint(&i["expires"]).unwrap_or(0))
                                ))
                                .color(pal.muted)
                                .small(),
                            );
                            if ui.small_button("Withdraw").clicked() {
                                let id = i["id"].as_str().unwrap_or("").to_string();
                                self.change(&ctx, cloud, "revoke", json!({ "id": id }));
                            }
                        });
                    }
                }
            }
            if !me_owner {
                ui.add_space(8.);
                if self.confirm == Some(Confirm::Leave) {
                    confirm(
                        ui,
                        "Leave this team? Its labels, printers and data files go from this PC at the next sync, and the team keeps what you shared. You go back to your own workspace.",
                        "Leave",
                        |yes| {
                            if yes {
                                self.change(&ctx, cloud, "leave", json!({}));
                            } else {
                                self.confirm = None;
                            }
                        },
                    );
                } else if ui
                    .link(RichText::new("Leave this team…").color(pal.danger))
                    .clicked()
                {
                    self.confirm = Some(Confirm::Leave);
                }
            }
        }
        theme::section(ui, "Join a team");
        ui.label(RichText::new("The labels, printers and data files you keep in the cloud are shared with the team you join, and you get the team's.").color(pal.muted).small());
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.join_code)
                    .hint_text(theme::hint(ui, "Invitation code"))
                    .desired_width(160.),
            );
            let ready = self.join_code.trim().len() >= 6 && !self.busy();
            if ui
                .add_enabled(ready, egui::Button::new("Join"))
                .on_hover_text("Use the code from the invitation you received")
                .clicked()
            {
                let code = self.join_code.trim().to_string();
                self.join_code.clear();
                self.change(&ctx, cloud, "join", json!({ "code": code }));
            }
        });
    }

}

fn meter(ui: &mut egui::Ui, name: &str, used: u32, limit: Option<u32>, tip: &str) {
    let pal = theme::palette(ui.ctx());
    ui.horizontal(|ui| {
        ui.add_sized(
            [72., 20.],
            egui::Label::new(RichText::new(name).color(pal.muted)),
        );
        let full = limit.is_some_and(|l| used >= l);
        let fraction = limit.map_or(0., |l| used as f32 / l.max(1) as f32).min(1.);
        let (rect, response) = ui.allocate_exact_size(vec2(160., 8.), egui::Sense::hover());
        ui.painter().rect_filled(rect, 4., pal.border);
        if fraction > 0. {
            let fill = egui::Rect::from_min_size(
                rect.min,
                vec2((rect.width() * fraction).max(8.), rect.height()),
            );
            ui.painter()
                .rect_filled(fill, 4., if full { pal.warning } else { pal.accent });
        }
        response.on_hover_text(tip);
        ui.label(RichText::new(Plan::of(used, limit)).color(if full {
            pal.warning
        } else {
            pal.text
        }));
    });
}

fn notice(ui: &mut egui::Ui, color: egui::Color32, text: &str) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.12))
        .corner_radius(8)
        .inner_margin(10)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(text).color(color));
        });
    ui.add_space(6.);
}

fn confirm(ui: &mut egui::Ui, question: &str, yes: &str, mut answer: impl FnMut(bool)) {
    let pal = theme::palette(ui.ctx());
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(pal.danger, question);
        if ui.button(yes).clicked() {
            answer(true);
        }
        if ui.button("Cancel").clicked() {
            answer(false);
        }
    });
}
