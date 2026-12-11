//! The process implementation of `CommandRunner`. It runs external commands with the same rules as the Swift app's `ProcessCommandRunner`.
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use patrol_core::auth::{CommandError, CommandRunner};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::Command;

use crate::login_path::LoginPath;

/// The time limit for a child process. `gh auth token` usually finishes at once, but it can hang, for example while it waits for a keychain permission.
/// Polling waits for every host to finish fetching, so one command that never finishes stops the update of all hosts.
/// After the limit, the child process is terminated and only that host is treated as an auth error
const COMMAND_TIMEOUT: Duration = Duration::from_secs(30);

/// The child process gets the login shell's PATH (`LoginPath`) as `PATH`. If it cannot be resolved, the inherited PATH stays.
/// The app's own environment variables are not changed (`set_var` is unsafe because other threads can see them)
pub struct ProcessCommandRunner {
    path: Arc<LoginPath>,
    timeout: Duration,
}

impl ProcessCommandRunner {
    pub fn new(path: Arc<LoginPath>) -> Self {
        Self::with_timeout(path, COMMAND_TIMEOUT)
    }

    fn with_timeout(path: Arc<LoginPath>, timeout: Duration) -> Self {
        Self { path, timeout }
    }
}

#[async_trait]
impl CommandRunner for ProcessCommandRunner {
    async fn run(&self, executable: &str, arguments: &[&str]) -> Result<String, CommandError> {
        // It waits for the resolution to finish (up to the `LoginPath` timeout), so even the first `gh auth token` runs with the right PATH
        let path = self.path.get().await;
        run_child(executable, arguments, path.as_deref(), self.timeout).await
    }
}

async fn run_child(
    executable: &str,
    arguments: &[&str],
    path: Option<&str>,
    timeout: Duration,
) -> Result<String, CommandError> {
    // `env` resolves the PATH, so when the executable does not exist, `env` exits with 127
    let mut command = Command::new("/usr/bin/env");
    command.arg(executable).args(arguments);
    if let Some(path) = path {
        command.env("PATH", path);
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // A safeguard so that no child is left behind when the call is cancelled (when the limit is reached, the code below terminates it explicitly)
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| CommandError::ExecutableNotFound)?;
    let stdout = child.stdout.take().expect("stdoutはpipedで生成している");
    let stderr = child.stderr.take().expect("stderrはpipedで生成している");

    // When the output exceeds the pipe buffer the child deadlocks, so the pipes keep being read while waiting for the exit.
    // The limit also covers reading the output to the end (even if a grandchild started by the child holds the pipe open, the runner does not wait forever)
    let finished = tokio::time::timeout(timeout, async {
        tokio::join!(read_all(stdout), read_all(stderr), child.wait())
    })
    .await;
    let Ok((stdout, stderr, status)) = finished else {
        // The limit is reached. It terminates the child, reaps it (leaving no zombie), and returns the timeout as a failure
        let _ = child.start_kill();
        let status = child.wait().await.ok();
        return Err(CommandError::Failed {
            exit_code: status.as_ref().map_or(-1, exit_code),
            stderr: format!("{executable} が{timeout:?}以内に終わらなかった"),
        });
    };
    let status = status.map_err(|_| CommandError::ExecutableNotFound)?;

    match exit_code(&status) {
        0 => Ok(String::from_utf8_lossy(&stdout).into_owned()),
        127 => Err(CommandError::ExecutableNotFound),
        exit_code => Err(CommandError::Failed {
            exit_code,
            stderr: String::from_utf8_lossy(&stderr).trim().to_owned(),
        }),
    }
}

/// Reads the pipe to the end. Whatever could not be read is treated as no output
async fn read_all(mut pipe: impl AsyncRead + Unpin) -> Vec<u8> {
    let mut data = Vec::new();
    let _ = pipe.read_to_end(&mut data).await;
    data
}

/// The exit code. When the process ended with a signal, it returns the signal number, the same as Swift's `terminationStatus`
fn exit_code(status: &std::process::ExitStatus) -> i32 {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        status.code().or(status.signal()).unwrap_or(-1)
    }
    #[cfg(not(unix))]
    {
        status.code().unwrap_or(-1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A runner that works with the inherited PATH
    fn inherited() -> ProcessCommandRunner {
        ProcessCommandRunner::new(Arc::new(LoginPath::fixed(None)))
    }

    #[tokio::test]
    async fn the_resolved_path_is_passed_to_the_child_and_used_to_find_the_executable() {
        let directory = tempfile::tempdir().unwrap();
        let tool = directory.path().join("patrol-test-tool");
        std::fs::write(&tool, "#!/bin/sh\necho \"tool:$PATH\"\n").unwrap();
        std::fs::set_permissions(&tool, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        let path = format!("{}:/usr/bin:/bin", directory.path().display());
        let runner = ProcessCommandRunner::new(Arc::new(LoginPath::fixed(Some(path.clone()))));

        let output = runner.run("patrol-test-tool", &[]).await.unwrap();

        assert_eq!(output, format!("tool:{path}\n"));
        // A runner with the inherited PATH cannot find it
        assert_eq!(
            inherited().run("patrol-test-tool", &[]).await,
            Err(CommandError::ExecutableNotFound)
        );
    }

    #[tokio::test]
    async fn captures_stdout_of_real_process() {
        let output = inherited().run("echo", &["hello"]).await.unwrap();
        assert_eq!(output, "hello\n");
    }

    #[tokio::test]
    async fn missing_executable_throws_executable_not_found() {
        let result = inherited()
            .run("definitely-not-a-real-command-xyz", &[])
            .await;
        assert_eq!(result, Err(CommandError::ExecutableNotFound));
    }

    #[tokio::test]
    async fn a_non_zero_exit_carries_its_code_and_trimmed_stderr() {
        let result = inherited()
            .run("sh", &["-c", "printf '  boom \\n\\n' >&2; exit 3"])
            .await;
        assert_eq!(
            result,
            Err(CommandError::Failed {
                exit_code: 3,
                stderr: "boom".to_owned()
            })
        );
    }

    #[tokio::test]
    async fn an_executable_that_exits_127_is_treated_as_not_found() {
        let result = inherited().run("sh", &["-c", "exit 127"]).await;
        assert_eq!(result, Err(CommandError::ExecutableNotFound));
    }

    #[tokio::test]
    async fn output_larger_than_the_pipe_buffer_does_not_deadlock() {
        // Writes more than the pipe buffer (usually 64 KiB) to both stdout and stderr
        let script = "yes x | head -c 300000; yes y | head -c 300000 >&2";
        let output = inherited().run("sh", &["-c", script]).await;
        assert_eq!(output.unwrap().len(), 300_000);

        let failing = "yes y | head -c 300000 >&2; exit 1";
        let result = inherited().run("sh", &["-c", failing]).await;
        let Err(CommandError::Failed { exit_code, stderr }) = result else {
            panic!("Failedになるはず");
        };
        assert_eq!(exit_code, 1);
        assert!(stderr.len() >= 300_000 - 1);
    }

    #[tokio::test]
    async fn a_child_that_does_not_finish_is_killed_at_the_timeout_and_reaped() {
        let directory = tempfile::tempdir().unwrap();
        let pid_file = directory.path().join("pid");
        // `sh` writes its own PID and then is replaced by `sleep`, so the PID is the child's
        let script = format!("echo $$ > '{}'; exec sleep 30", pid_file.display());
        let runner = ProcessCommandRunner::with_timeout(
            Arc::new(LoginPath::fixed(None)),
            Duration::from_millis(300),
        );
        let started = std::time::Instant::now();

        let result = runner.run("sh", &["-c", &script]).await;

        // Returns without waiting for the 30-second sleep
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "{:?}",
            started.elapsed()
        );
        // It is treated as an auth error (not as `gh` being missing)
        let Err(CommandError::Failed { stderr, .. }) = result else {
            panic!("Failedになるはず: {result:?}");
        };
        assert!(stderr.contains("以内に終わらなかった"), "{stderr}");
        // The child has exited and has been reaped (if it were a zombie, kill -0 would succeed)
        let pid = std::fs::read_to_string(&pid_file)
            .unwrap()
            .trim()
            .to_owned();
        let alive = std::process::Command::new("kill")
            .args(["-0", &pid])
            .stderr(Stdio::null())
            .status()
            .unwrap()
            .success();
        assert!(!alive, "子プロセス {pid} が残っている");
    }

    #[tokio::test]
    async fn a_child_that_finishes_within_the_timeout_is_not_affected() {
        let runner = ProcessCommandRunner::with_timeout(
            Arc::new(LoginPath::fixed(None)),
            Duration::from_secs(10),
        );
        assert_eq!(runner.run("echo", &["ok"]).await.unwrap(), "ok\n");
    }

    #[tokio::test]
    async fn arguments_are_passed_through_env_without_a_shell() {
        // The arguments do not go through the shell (spaces, quotes and `$` are passed as they are)
        let output = inherited()
            .run("printf", &["%s|", "a b", "$HOME", "'q'"])
            .await
            .unwrap();
        assert_eq!(output, "a b|$HOME|'q'|");
    }
}
