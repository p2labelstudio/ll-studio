//! Extension points of the desktop app. The community edition runs with [`Community`]
//! (nothing added). Other editions are separate programs that call
//! [`crate::desktop::run`] with their own [`Extension`], adding screens and features
//! without changing this code. Every method has a default that does nothing, so an
//! edition implements only what it adds.
// Editions build their screens with the same egui as the app.
pub use eframe;
pub use eframe::egui;

use crate::data::DataSource;
use crate::sync::{account::Plan, Cloud};
use serde_json::Value;
use std::sync::{Arc, Mutex};

/// What an extension may use while drawing: the account (shared with the cloud panel;
/// lock it only on a worker thread) and the plan as last fetched.
pub struct Cx<'a> {
    pub ctx: &'a egui::Context,
    pub cloud: &'a Arc<Mutex<Cloud>>,
    pub plan: &'a Plan,
    pub details: Option<&'a Value>,
    pub signed_in: bool,
}

pub use super::relay::LocalPrint;

/// A tab an extension adds to the "Your account, plan and team" window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tab {
    pub id: &'static str,
    pub title: &'static str,
    /// An icon name from `assets/icons`.
    pub icon: &'static str,
}

/// What an extension's sign-in method produced.
pub enum SignedIn {
    /// The account is signed in now (the extension stored the session in the `Cloud`).
    Done(String),
    Failed(String),
}

pub trait Extension {
    /// Shown in the About text and the window title.
    fn edition(&self) -> &'static str {
        "Community"
    }

    /// The app opens only for a signed-in account. The community edition works without one.
    fn require_sign_in(&self) -> bool {
        false
    }

    /// The app has started. `printing` prints on this PC's printers from any thread, for
    /// work that goes on while nobody uses the window.
    fn start(&mut self, _printing: LocalPrint) {}

    /// Before anything else is drawn: an edition may show its own screen instead of the
    /// editor (for example a licence page). Return true when it drew one.
    fn gate(&mut self, _ctx: &egui::Context) -> bool {
        false
    }

    /// May the command line run? An error is printed and the program exits.
    fn cli_allowed(&self) -> Result<(), String> {
        Ok(())
    }

    /// Chips in the top bar, after the plan chip (a trial counter, a licence button).
    fn top_bar(&mut self, _ui: &mut egui::Ui, _cx: &Cx) {}

    /// Windows of its own, drawn every frame after the app's.
    fn windows(&mut self, _cx: &Cx) {}

    /// Extra tabs of the "Your account, plan and team" window.
    fn account_tabs(&self, _cx: &Cx) -> Vec<Tab> {
        Vec::new()
    }

    /// Draws one of the tabs from [`Extension::account_tabs`].
    fn account_tab(&mut self, _id: &str, _ui: &mut egui::Ui, _cx: &Cx) {}

    /// Under the plan summary: buying a plan, managing billing.
    fn plan_extras(&mut self, _ui: &mut egui::Ui, _cx: &Cx) {}

    /// Asked to open billing from elsewhere (a locked feature, the station limit):
    /// `purpose` is "upgrade", "manage", "station" or "editor". Returns false when this
    /// edition cannot bill, and the app then says the feature is not available.
    fn open_billing(&mut self, _purpose: &'static str, _plan: Option<&'static str>, _cx: &Cx) -> bool {
        false
    }

    /// Extra ways to load data in the Data panel, drawn under the file buttons. Returns
    /// a table once the user loaded one.
    fn data_sources(&mut self, _ui: &mut egui::Ui, _cx: &Cx) -> Option<Result<DataSource, String>> {
        None
    }

    /// Extra sign-in methods under the password form (single sign-on, for example).
    fn sign_in(&mut self, _ui: &mut egui::Ui, _cx: &Cx, _email: &str) -> Option<SignedIn> {
        None
    }

    /// A message for the status line, when the extension has one.
    fn message(&mut self) -> Option<(String, bool)> {
        None
    }
}

/// The community edition: nothing added.
pub struct Community;

impl Extension for Community {}
