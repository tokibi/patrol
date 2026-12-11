//! The login shell's PATH. A GUI app launched from Finder or a login item receives only `PATH=/usr/bin:/bin:/usr/sbin:/sbin`,
//! so it cannot find a `gh` installed with Homebrew or mise. To use the same `gh` as when launched from a terminal,
//! the app asks the user's login shell for the PATH once at startup, and `ProcessCommandRunner` passes it to child processes.
//! The Swift app does not do this. The change is intentional (the app's own environment variables are not changed).
use std::io::Read as _;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use tokio::sync::Mutex;

/// The longest time to wait for the shell. After it, the shell is terminated and the inherited PATH is used again
const TIMEOUT: Duration = Duration::from_secs(5);
/// The shortest interval before asking again after a failure. It keeps a broken rc file from stalling every poll for `TIMEOUT`
const RETRY_INTERVAL: Duration = Duration::from_secs(60);
/// The shell to use when `SHELL` is not set
const DEFAULT_SHELL: &str = "/bin/zsh";

/// The result of the query. Only a successful PATH is kept for good. For a failure, only the time is kept, and the query is retried after an interval
#[derive(Default)]
struct Resolution {
    path: Option<String>,
    failed_at: Option<Instant>,
}

/// The resolved PATH. Only one query runs at a time, and callers that arrive meanwhile wait for it to finish.
/// If `get` is called in the background at startup, the resolution is done by the time the first tick starts `gh`.
/// Right after login the rc file is slow and the query tends to time out, so a failure is not remembered for the whole session. The next `get` after `RETRY_INTERVAL` asks again
pub struct LoginPath {
    resolution: Mutex<Resolution>,
    shell: String,
    timeout: Duration,
    retry_interval: Duration,
    now: Box<dyn Fn() -> Instant + Send + Sync>,
}

impl LoginPath {
    /// Asks the login shell in `SHELL` (`/bin/zsh` if it is not set)
    pub fn from_env() -> Self {
        Self::with_shell(
            std::env::var("SHELL").unwrap_or_else(|_| DEFAULT_SHELL.to_owned()),
            TIMEOUT,
            RETRY_INTERVAL,
            Box::new(Instant::now),
        )
    }

    fn with_shell(
        shell: String,
        timeout: Duration,
        retry_interval: Duration,
        now: Box<dyn Fn() -> Instant + Send + Sync>,
    ) -> Self {
        Self {
            resolution: Mutex::new(Resolution::default()),
            shell,
            timeout,
            retry_interval,
            now,
        }
    }

    /// Fixes the PATH without asking (for tests). `None` stays failed and is never retried
    #[cfg(test)]
    pub fn fixed(path: Option<String>) -> Self {
        let now = Instant::now();
        Self {
            resolution: Mutex::new(Resolution {
                failed_at: path.is_none().then_some(now),
                path,
            }),
            shell: String::new(),
            timeout: TIMEOUT,
            retry_interval: Duration::MAX,
            now: Box::new(Instant::now),
        }
    }

    /// The PATH to pass to child processes. `None` means it could not be resolved, so the inherited PATH stays
    pub async fn get(&self) -> Option<String> {
        let mut resolution = self.resolution.lock().await;
        if resolution.path.is_some() {
            return resolution.path.clone();
        }
        let now = (self.now)();
        let waiting = resolution.failed_at.is_some_and(|failed_at| {
            now.saturating_duration_since(failed_at) < self.retry_interval
        });
        if waiting {
            return None;
        }
        let shell = self.shell.clone();
        let timeout = self.timeout;
        let result = tokio::task::spawn_blocking(move || resolve(&shell, timeout, &[]))
            .await
            .unwrap_or_else(|error| Err(format!("問い合わせが異常終了した: {error}")));
        match result {
            Ok(path) => {
                resolution.path = Some(path);
                resolution.failed_at = None;
            }
            Err(reason) => {
                // The time is taken after the query ends. The 5 seconds of a timeout do not count toward the interval
                resolution.failed_at = Some((self.now)());
                eprintln!(
                    "[patrol] ログインシェルのPATHを取れないため、継承したPATHを使う: {reason}"
                );
            }
        }
        resolution.path.clone()
    }
}

/// Prints the PATH with `<shell> -i -l -c`. `-i` is needed because activation of tools such as mise lives in the interactive rc file.
/// The PATH is wrapped in two markers so that it can be told apart even if the rc files print extra output.
/// So that the command means the same in sh, bash, zsh and fish, it does not rely on shell syntax (`${PATH}` does not work in fish, and fish's PATH is a list)
/// and prints with an external command. It reads the environment variable that reaches the child process, not the shell variable, so even fish gives a colon-separated value.
/// `envs` is the environment variables added for the child process. It is empty in production (tests use it to swap the location of the rc file)
fn resolve(shell: &str, timeout: Duration, envs: &[(&str, &Path)]) -> Result<String, String> {
    let marker = uuid::Uuid::new_v4().simple().to_string();
    let (start, end) = (
        format!("PATROL_PATH_START_{marker}"),
        format!("PATROL_PATH_END_{marker}"),
    );
    let script = format!("/usr/bin/printf {start}; /usr/bin/printenv PATH; /usr/bin/printf {end}");
    let mut child = Command::new(shell)
        .args(["-i", "-l", "-c", &script])
        .envs(envs.iter().copied())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("{shell} を起動できない: {error}"))?;
    let mut stdout = child.stdout.take().ok_or("標準出力を取れない")?;

    // The read runs on another thread, and on a timeout the shell is terminated (it does not wait even if a grandchild process holds the pipe open)
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut output = Vec::new();
        let _ = stdout.read_to_end(&mut output);
        let _ = sender.send(output);
    });
    let Ok(output) = receiver.recv_timeout(timeout) else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(format!(
            "{}秒以内に終わらなかったため終了した",
            timeout.as_secs()
        ));
    };
    let status = child
        .wait()
        .map_err(|error| format!("終了を待てない: {error}"))?;
    if !status.success() {
        return Err(format!("シェルが失敗して終了した: {status}"));
    }
    extract_path(&String::from_utf8_lossy(&output), &start, &end)
}

/// Extracts only the string between the markers. There can be rc file output before and after it
fn extract_path(output: &str, start: &str, end: &str) -> Result<String, String> {
    let from = output.find(start).ok_or("出力に開始の目印がない")? + start.len();
    let length = output[from..].find(end).ok_or("出力に終了の目印がない")?;
    let path = output[from..from + length].trim();
    if path.is_empty() {
        return Err("PATHが空だった".to_owned());
    }
    Ok(path.to_owned())
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt as _;
    use std::sync::Arc;

    use super::*;

    /// Builds a script that stands in for `$SHELL`. It is called with `-i -l -c <script>`, so `$4` is the content to run
    fn fake_shell(directory: &Path, body: &str) -> String {
        let path = directory.join("fake-shell");
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path.to_string_lossy().into_owned()
    }

    #[test]
    fn extract_reads_only_the_text_between_the_markers() {
        let output = "motd\nS/usr/bin:/opt/bin E\nbye\n";
        assert_eq!(
            extract_path(output, "S", "E"),
            Ok("/usr/bin:/opt/bin".to_owned())
        );
    }

    #[test]
    fn extract_ignores_noise_that_looks_like_a_path_outside_the_markers() {
        let output = "PATH=/wrong\nSTART/right:/path END\nPATH=/also/wrong";
        assert_eq!(
            extract_path(output, "START", "END"),
            Ok("/right:/path".to_owned())
        );
    }

    #[test]
    fn extract_fails_without_both_markers_or_with_an_empty_path() {
        assert!(extract_path("noise", "S", "E").is_err());
        assert!(extract_path("S/usr/bin", "S", "E").is_err());
        assert!(extract_path("E/usr/binS", "S", "E").is_err());
        assert!(extract_path("S  E", "S", "E").is_err());
    }

    #[test]
    fn a_login_shell_that_prints_noise_around_the_path_resolves() {
        let directory = tempfile::tempdir().unwrap();
        let shell = fake_shell(
            directory.path(),
            "PATH=/fake/bin:/usr/bin; export PATH\necho 'rc noise'\neval \"$4\"\necho 'more noise'",
        );

        assert_eq!(
            resolve(&shell, Duration::from_secs(5), &[]),
            Ok("/fake/bin:/usr/bin".to_owned())
        );
    }

    #[test]
    fn the_shell_is_asked_for_an_interactive_login_command_with_stdin_closed() {
        let directory = tempfile::tempdir().unwrap();
        // Verifies the order of the arguments, and that stdin is empty (a read gets EOF at once)
        let shell = fake_shell(
            directory.path(),
            "[ \"$1 $2 $3\" = '-i -l -c' ] || exit 9\nread line && exit 8\nPATH=/ok; eval \"$4\"",
        );

        assert_eq!(
            resolve(&shell, Duration::from_secs(5), &[]),
            Ok("/ok".to_owned())
        );
    }

    /// It must be readable even with a shell like fish that cannot use POSIX shell syntax such as `${PATH}` or built-in commands.
    /// It verifies the shape of the command with a fake shell that rejects a script containing `$` and a command that does not start with an absolute path
    #[test]
    fn the_command_uses_only_external_commands_without_shell_syntax() {
        let directory = tempfile::tempdir().unwrap();
        let shell = fake_shell(
            directory.path(),
            "case \"$4\" in *'$'*|*'{'*|*\"'\"*|*'\"'*) exit 7;; esac\nPATH=/fish-like; export PATH\neval \"$4\"",
        );

        assert_eq!(
            resolve(&shell, Duration::from_secs(5), &[]),
            Ok("/fish-like".to_owned())
        );
    }

    #[test]
    fn a_shell_that_does_not_finish_is_killed_at_the_timeout() {
        let directory = tempfile::tempdir().unwrap();
        let shell = fake_shell(directory.path(), "exec sleep 30");

        let started = std::time::Instant::now();
        let result = resolve(&shell, Duration::from_millis(300), &[]);

        assert!(result.unwrap_err().contains("終わらなかった"));
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_shell_that_exits_non_zero_is_a_failure_even_if_it_printed_the_path() {
        let directory = tempfile::tempdir().unwrap();
        let shell = fake_shell(directory.path(), "eval \"$4\"; exit 3");

        assert!(resolve(&shell, Duration::from_secs(5), &[]).is_err());
    }

    #[test]
    fn a_missing_shell_is_a_failure() {
        assert!(resolve("/nonexistent/shell", Duration::from_secs(1), &[]).is_err());
    }

    /// With a real shell, can it read the PATH that the rc file prepends? So as not to read the user's actual rc files,
    /// it points HOME and similar variables at an empty directory and makes the shell read only the rc file placed there.
    /// `setup` takes a temporary directory, writes the rc file for each shell, and returns the head of the PATH that contains the extra PATH
    fn assert_real_shell_resolves(shell: &str, rc: &str, rc_file: &str) {
        if !Path::new(shell).exists() {
            eprintln!("skip: {shell} がないため検証しない");
            return;
        }
        let home = tempfile::tempdir().unwrap();
        let rc_path = home.path().join(rc_file);
        std::fs::create_dir_all(rc_path.parent().unwrap()).unwrap();
        std::fs::write(&rc_path, rc).unwrap();
        let envs: [(&str, &Path); 5] = [
            ("HOME", home.path()),
            ("ZDOTDIR", home.path()),
            ("XDG_CONFIG_HOME", &home.path().join(".config")),
            ("ENV", &home.path().join(".shrc")),
            ("BASH_ENV", &home.path().join(".shrc")),
        ];

        let path = resolve(shell, Duration::from_secs(10), &envs).unwrap_or_else(|error| {
            panic!("{shell} でPATHを取れない: {error}");
        });

        assert!(
            path.starts_with("/patrol-test/a:/patrol-test/b:")
                || path.contains(":/patrol-test/a:/patrol-test/b:"),
            "{shell}: rcが足した2要素が、順序を保ちコロン区切りで入っていない: {path}"
        );
        assert!(!path.contains(' '), "{shell}: 空白区切りのまま: {path}");
        assert!(!path.contains('\n'), "{shell}: 改行が残っている: {path}");
    }

    #[test]
    fn a_real_sh_login_shell_resolves_the_path() {
        assert_real_shell_resolves(
            "/bin/sh",
            "PATH=/patrol-test/a:/patrol-test/b:$PATH; export PATH\n",
            ".profile",
        );
    }

    #[test]
    fn a_real_zsh_login_shell_resolves_the_path() {
        assert_real_shell_resolves(
            "/bin/zsh",
            "export PATH=/patrol-test/a:/patrol-test/b:$PATH\n",
            ".zshrc",
        );
    }

    /// fish's PATH is a list, and `${PATH}` is a syntax error. It reaches the child process as a colon-separated value.
    /// It cannot be verified where fish is not installed, so the test is skipped if fish is not found
    #[test]
    fn a_real_fish_login_shell_resolves_the_path() {
        let Some(fish) = [
            "/opt/homebrew/bin/fish",
            "/usr/local/bin/fish",
            "/usr/bin/fish",
        ]
        .into_iter()
        .find(|candidate| Path::new(candidate).exists()) else {
            eprintln!("skip: fish が入っていないため検証しない");
            return;
        };
        assert_real_shell_resolves(
            fish,
            "set -gx PATH /patrol-test/a /patrol-test/b $PATH\n",
            ".config/fish/config.fish",
        );
    }

    /// A clock that can be advanced. It goes to `now` of `LoginPath`
    fn fake_clock() -> (
        Arc<std::sync::Mutex<Instant>>,
        Box<dyn Fn() -> Instant + Send + Sync>,
    ) {
        let time = Arc::new(std::sync::Mutex::new(Instant::now()));
        let reader = time.clone();
        (time, Box::new(move || *reader.lock().unwrap()))
    }

    fn advance(time: &std::sync::Mutex<Instant>, by: Duration) {
        *time.lock().unwrap() += by;
    }

    fn runs(counter: &Path) -> usize {
        std::fs::read_to_string(counter).map_or(0, |text| text.lines().count())
    }

    #[tokio::test]
    async fn get_falls_back_to_the_inherited_path_when_the_shell_fails() {
        let directory = tempfile::tempdir().unwrap();
        let shell = fake_shell(directory.path(), "exit 1");
        let (_, now) = fake_clock();
        let path = LoginPath::with_shell(shell, Duration::from_secs(5), RETRY_INTERVAL, now);

        assert_eq!(path.get().await, None);
    }

    #[tokio::test]
    async fn get_resolves_once_and_every_caller_sees_the_result() {
        let directory = tempfile::tempdir().unwrap();
        let counter = directory.path().join("runs");
        let shell = fake_shell(
            directory.path(),
            &format!(
                "echo x >> '{}'; PATH=/resolved; eval \"$4\"",
                counter.display()
            ),
        );
        let (_, now) = fake_clock();
        let path = LoginPath::with_shell(shell, Duration::from_secs(5), RETRY_INTERVAL, now);

        let (first, second) = tokio::join!(path.get(), path.get());

        assert_eq!(
            (first.as_deref(), second.as_deref()),
            (Some("/resolved"), Some("/resolved"))
        );
        assert_eq!(runs(&counter), 1);
    }

    #[tokio::test]
    async fn a_failure_is_not_retried_within_the_interval_but_is_after_it() {
        let directory = tempfile::tempdir().unwrap();
        let counter = directory.path().join("runs");
        let shell = fake_shell(
            directory.path(),
            &format!("echo x >> '{}'; exit 1", counter.display()),
        );
        let (time, now) = fake_clock();
        let path =
            LoginPath::with_shell(shell, Duration::from_secs(5), Duration::from_secs(60), now);

        assert_eq!(path.get().await, None);
        assert_eq!(runs(&counter), 1);

        advance(&time, Duration::from_secs(59));
        assert_eq!(path.get().await, None);
        assert_eq!(runs(&counter), 1);

        advance(&time, Duration::from_secs(1));
        assert_eq!(path.get().await, None);
        assert_eq!(runs(&counter), 2);

        // Even after a failed retry, the next interval is counted again from that time
        advance(&time, Duration::from_secs(59));
        assert_eq!(path.get().await, None);
        assert_eq!(runs(&counter), 2);
    }

    #[tokio::test]
    async fn a_shell_that_recovers_after_a_failure_is_resolved_and_then_cached() {
        let directory = tempfile::tempdir().unwrap();
        let counter = directory.path().join("runs");
        // The first query fails because the rc file is broken, and the second and later succeed
        let shell = fake_shell(
            directory.path(),
            &format!(
                "echo x >> '{c}'\n[ \"$(wc -l < '{c}')\" -ge 2 ] || exit 1\nPATH=/recovered; eval \"$4\"",
                c = counter.display()
            ),
        );
        let (time, now) = fake_clock();
        let path =
            LoginPath::with_shell(shell, Duration::from_secs(5), Duration::from_secs(60), now);

        assert_eq!(path.get().await, None);
        advance(&time, Duration::from_secs(60));
        assert_eq!(path.get().await.as_deref(), Some("/recovered"));

        // A success is kept, and it is not queried again even after the interval has passed
        advance(&time, Duration::from_secs(600));
        assert_eq!(path.get().await.as_deref(), Some("/recovered"));
        assert_eq!(runs(&counter), 2);
    }
}
