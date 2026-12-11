//! Abstraction for running an external command (the Swift `CommandRunning`). The core does not launch processes (clippy forbids it),
//! so the shell implements the run. The implementation follows these rules, which the Swift `ProcessCommandRunner` used to handle.
//!
//! - Leaves PATH resolution to `/usr/bin/env`. If the executable does not exist (it cannot start, or env exits with 127), returns
//!   `ExecutableNotFound`
//! - Reads stdout and stderr to the end before waiting for exit, because output beyond the pipe buffer causes a deadlock
//! - On a non-zero exit, returns `Failed` with the stderr trimmed of surrounding whitespace

use async_trait::async_trait;

/// A command execution failure. Merges the Swift `CommandError` (no executable) and `CommandFailure` (non-zero exit) into one
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandError {
    ExecutableNotFound,
    Failed { exit_code: i32, stderr: String },
}

#[async_trait]
pub trait CommandRunner: Send + Sync {
    /// On success returns stdout. If the executable is not found, returns `CommandError::ExecutableNotFound`.
    /// On a non-zero exit, returns `CommandError::Failed`.
    async fn run(&self, executable: &str, arguments: &[&str]) -> Result<String, CommandError>;
}

#[cfg(test)]
pub(crate) mod test_double {
    use std::collections::VecDeque;
    use std::sync::Mutex;

    use super::{async_trait, CommandError, CommandRunner};

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Call {
        pub executable: String,
        pub arguments: Vec<String>,
    }

    /// A test double of `CommandRunner` that returns a sequence of results in order and records the calls (the Swift FakeRunner)
    pub struct FakeRunner {
        calls: Mutex<Vec<Call>>,
        results: Mutex<VecDeque<Result<String, CommandError>>>,
    }

    impl FakeRunner {
        pub fn new(results: Vec<Result<String, CommandError>>) -> Self {
            Self {
                calls: Mutex::new(Vec::new()),
                results: Mutex::new(results.into()),
            }
        }

        pub fn calls(&self) -> Vec<Call> {
            self.calls.lock().unwrap().clone()
        }
    }

    #[async_trait]
    impl CommandRunner for FakeRunner {
        async fn run(&self, executable: &str, arguments: &[&str]) -> Result<String, CommandError> {
            self.calls.lock().unwrap().push(Call {
                executable: executable.to_owned(),
                arguments: arguments
                    .iter()
                    .map(|&argument| argument.to_owned())
                    .collect(),
            });
            self.results
                .lock()
                .unwrap()
                .pop_front()
                .expect("結果列より多く呼び出された")
        }
    }
}
