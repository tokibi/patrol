//! ログインシェルのPATH。Finderやログイン項目から起動したGUIアプリは `PATH=/usr/bin:/bin:/usr/sbin:/sbin` しか
//! 受け取らないため、Homebrewやmiseに入れた `gh` が見つからない。ターミナルから起動したときと同じ `gh` を使えるように、
//! 起動時に1回だけユーザーのログインシェルへ PATH を問い合わせ、`ProcessCommandRunner` が子プロセスへ渡す。
//! Swift版にはない挙動で、意図して変えている(アプリ自身の環境変数は変えない)。
use std::io::Read as _;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use tokio::sync::Mutex;

/// シェルへ問い合わせる最長の時間。超えたらシェルを終了して、継承したPATHに戻す
const TIMEOUT: Duration = Duration::from_secs(5);
/// 失敗したあとに問い合わせ直すまでの最短の間隔。rcが壊れていても、毎回のpollで `TIMEOUT` ぶん止まらないようにする
const RETRY_INTERVAL: Duration = Duration::from_secs(60);
/// `SHELL` がない場合に使うシェル
const DEFAULT_SHELL: &str = "/bin/zsh";

/// 問い合わせの結果。成功したPATHだけを覚え続け、失敗は時刻だけ覚えて間隔を空けて再試行する
#[derive(Default)]
struct Resolution {
    path: Option<String>,
    failed_at: Option<Instant>,
}

/// 解決済みのPATH。問い合わせは同時に1つだけ走り、同時に呼んだものは完了を待つ。
/// 起動時にバックグラウンドで `get` を呼んでおけば、最初のtickが `gh` を起動する時点では解決が済んでいる。
/// ログイン直後はrcが遅くて時間切れになりやすいので、失敗はセッション中ずっと覚えず、`RETRY_INTERVAL` 後の `get` で再度問い合わせる
pub struct LoginPath {
    resolution: Mutex<Resolution>,
    shell: String,
    timeout: Duration,
    retry_interval: Duration,
    now: Box<dyn Fn() -> Instant + Send + Sync>,
}

impl LoginPath {
    /// `SHELL` のログインシェルに問い合わせる(なければ `/bin/zsh`)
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

    /// 問い合わせずに、PATHを決め打ちにする(テスト用)。`None` は失敗したままで、再試行もしない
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

    /// 子プロセスへ渡すPATH。`None` は、解決できなかったので継承したPATHのままにすること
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
        let result = tokio::task::spawn_blocking(move || resolve(&shell, timeout))
            .await
            .unwrap_or_else(|error| Err(format!("問い合わせが異常終了した: {error}")));
        match result {
            Ok(path) => {
                resolution.path = Some(path);
                resolution.failed_at = None;
            }
            Err(reason) => {
                // 時刻は問い合わせの終了後に取る。時間切れの5秒は間隔に数えない
                resolution.failed_at = Some((self.now)());
                eprintln!(
                    "[patrol] ログインシェルのPATHを取れないため、継承したPATHを使う: {reason}"
                );
            }
        }
        resolution.path.clone()
    }
}

/// `<shell> -i -l -c` でPATHを出力させる。`-i` が要るのは、miseなどの有効化がインタラクティブ用のrcにあるため。
/// rcファイルが余計な出力をしても読み分けられるよう、PATHは2つの目印で挟む
fn resolve(shell: &str, timeout: Duration) -> Result<String, String> {
    let marker = uuid::Uuid::new_v4().simple().to_string();
    let (start, end) = (
        format!("PATROL_PATH_START_{marker}"),
        format!("PATROL_PATH_END_{marker}"),
    );
    let mut child = Command::new(shell)
        .args([
            "-i",
            "-l",
            "-c",
            &format!("printf '%s' \"{start}${{PATH}}{end}\""),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("{shell} を起動できない: {error}"))?;
    let mut stdout = child.stdout.take().ok_or("標準出力を取れない")?;

    // 読み取りは別スレッドで行い、時間切れならシェルを終了させる(孫プロセスがパイプを握り続けても待たない)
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

/// 目印の間の文字列だけを取り出す。前後にrcファイルの出力があってもよい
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
    use std::path::Path;
    use std::sync::Arc;

    use super::*;

    /// `$SHELL` の代わりになるスクリプトを作る。`-i -l -c <script>` で呼ばれるため、`$4` が実行すべき内容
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
            resolve(&shell, Duration::from_secs(5)),
            Ok("/fake/bin:/usr/bin".to_owned())
        );
    }

    #[test]
    fn the_shell_is_asked_for_an_interactive_login_command_with_stdin_closed() {
        let directory = tempfile::tempdir().unwrap();
        // 引数の並びと、標準入力が空であること(読もうとしてもすぐEOFになること)を確かめる
        let shell = fake_shell(
            directory.path(),
            "[ \"$1 $2 $3\" = '-i -l -c' ] || exit 9\nread line && exit 8\nPATH=/ok; eval \"$4\"",
        );

        assert_eq!(
            resolve(&shell, Duration::from_secs(5)),
            Ok("/ok".to_owned())
        );
    }

    #[test]
    fn a_shell_that_does_not_finish_is_killed_at_the_timeout() {
        let directory = tempfile::tempdir().unwrap();
        let shell = fake_shell(directory.path(), "exec sleep 30");

        let started = std::time::Instant::now();
        let result = resolve(&shell, Duration::from_millis(300));

        assert!(result.unwrap_err().contains("終わらなかった"));
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_shell_that_exits_non_zero_is_a_failure_even_if_it_printed_the_path() {
        let directory = tempfile::tempdir().unwrap();
        let shell = fake_shell(directory.path(), "eval \"$4\"; exit 3");

        assert!(resolve(&shell, Duration::from_secs(5)).is_err());
    }

    #[test]
    fn a_missing_shell_is_a_failure() {
        assert!(resolve("/nonexistent/shell", Duration::from_secs(1)).is_err());
    }

    /// 進められる時計。`LoginPath` の `now` に渡す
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

        // 再試行の失敗でも、次の間隔は改めて数え直す
        advance(&time, Duration::from_secs(59));
        assert_eq!(path.get().await, None);
        assert_eq!(runs(&counter), 2);
    }

    #[tokio::test]
    async fn a_shell_that_recovers_after_a_failure_is_resolved_and_then_cached() {
        let directory = tempfile::tempdir().unwrap();
        let counter = directory.path().join("runs");
        // 1回目はrcが壊れていて失敗し、2回目から成功する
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

        // 成功は覚え続け、間隔が過ぎても問い合わせ直さない
        advance(&time, Duration::from_secs(600));
        assert_eq!(path.get().await.as_deref(), Some("/recovered"));
        assert_eq!(runs(&counter), 2);
    }
}
