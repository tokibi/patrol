//! `gh auth token` によるトークン取得。Swift版の `Auth/` に対応する。
//! プロセスの起動は `CommandRunner` 経由でシェルへ任せる。

pub mod command_runner;
pub mod token_provider;

pub use command_runner::{CommandError, CommandRunner};
pub use token_provider::{HostTokenSource, TokenProvider};
