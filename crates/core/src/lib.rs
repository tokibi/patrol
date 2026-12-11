//! The core of Patrol. Exposes what the UI draws (`ViewState`) and operations from the UI (`Action`).
//! External values such as time, processes and environment variables are received as arguments or traits (`clippy.toml` forbids direct calls).
//!
//! Models and persistence are ported as modules that correspond to the same-named files of the Swift version (`Core/Sources/Core/`).
#![forbid(unsafe_code)]

mod action;
pub mod app_state;
pub mod auth;
pub mod channels;
mod collections;
mod core;
pub mod date;
pub mod dialog;
mod effect;
pub mod github;
pub mod hosts;
pub mod ids;
pub mod kv_store;
pub mod layout;
pub mod locale;
pub mod models;
pub mod notifier;
pub mod panel_state;
pub mod polling;
pub mod queries;
pub mod query_form;
pub mod settings_file;
pub mod shell_settings;
pub mod shortcut_keys;
pub mod sidebar_tree;
pub mod swift_import;
#[cfg(test)]
mod test_data;
#[cfg(test)]
mod test_support;
pub mod timeline;
mod view_state;

pub use action::{Action, ChannelEdit, FileFailure};
pub use core::{polling_service, Core, LocalOffset, MenuBarSegment, MenuBarState, TickInput};
pub use effect::Effect;
pub use view_state::*;
