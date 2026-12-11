//! Patrol のコア。UIが描画するもの(`ViewState`)とUIからの操作(`Action`)を公開する。
//! 時刻・プロセス・環境変数などの外部の値は引数かtraitで受け取る(`clippy.toml`で直接の呼び出しを禁止している)。
//!
//! モデルと永続化はSwift版(`Core/Sources/Core/`)の同名ファイルに対応するモジュールとして移植している。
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
