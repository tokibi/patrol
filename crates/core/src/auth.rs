//! Token retrieval with `gh auth token`. Corresponds to `Auth/` in the Swift version.
//! Process launching is left to the shell through `CommandRunner`.

pub mod command_runner;
pub mod token_provider;

pub use command_runner::{CommandError, CommandRunner};
pub use token_provider::{HostTokenSource, TokenProvider};
