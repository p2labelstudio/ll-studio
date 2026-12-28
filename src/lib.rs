//! Label Studio core: document model, rendering, file formats and printing.
//! The desktop editor (`app`) and program (`desktop`) are layers over these modules.
#[cfg(feature = "desktop")]
pub mod app;
pub mod borders;
pub mod catalog;
pub mod clock;
pub mod data;
#[cfg(feature = "desktop")]
pub mod desktop;
pub mod density;
#[doc(hidden)]
pub mod fixtures;
pub mod fontlib;
pub mod fonts;
pub mod formats;
pub mod gs1;
#[cfg(feature = "desktop")]
pub mod instance;
pub mod linear;
pub mod library;
pub mod model;
pub mod numfmt;
pub mod paths;
pub mod pdf_export;
pub mod pdf_import;
pub mod print;
pub mod print_check;
pub mod print_plan;
pub mod qr_content;
pub mod records;
pub mod render;
pub mod shape;
mod sheet_formats;
pub mod sync;
pub mod starter;
pub mod telemetry;
pub mod units;
pub mod analytics;
pub mod update;
