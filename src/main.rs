#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! LL Studio, community edition.

fn main() -> eframe::Result {
    label_studio::desktop::run(Box::new(label_studio::app::ext::Community))
}
