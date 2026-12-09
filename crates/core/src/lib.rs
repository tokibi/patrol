//! Patrol のコア。UIが描画するもの(`ViewState`)とUIからの操作(`Action`)だけを公開する。
//! 時刻・プロセス・環境変数などの外部の値は引数かtraitで受け取る(`clippy.toml`で直接の呼び出しを禁止している)。
#![forbid(unsafe_code)]

mod action;
mod core;
mod view_state;

pub use action::Action;
pub use core::Core;
pub use view_state::{ChannelView, ViewState};
