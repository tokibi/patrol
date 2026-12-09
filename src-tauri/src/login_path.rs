//! ログインシェルのPATH。Finderやログイン項目から起動したGUIアプリは `PATH=/usr/bin:/bin:/usr/sbin:/sbin` しか
//! 受け取らないため、Homebrewやmiseに入れた `gh` が見つからない。ターミナルから起動したときと同じ `gh` を使えるように、
//! 起動時に1回だけユーザーのログインシェルへ PATH を問い合わせ、`ProcessCommandRunner` が子プロセスへ渡す。
//! Swift版にはない挙動で、意図して変えている(アプリ自身の環境変数は変えない)。
use std::io::Read as _;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use tokio::sync::OnceCell;

/// シェルへ問い合わせる最長の時間。超えたらシェルを終了して、継承したPATHに戻す
const TIMEOUT: Duration = Duration::from_secs(5);
/// `SHELL` がない場合に使うシェル
const DEFAULT_SHELL: &str = "/bin/zsh";

/// 解決済みのPATH。解決は最初の `get` で1回だけ走り、同時に呼んだものは完了を待つ。
/// 起動時にバックグラウンドで `get` を呼んでおけば、最初のtickが `gh` を起動する時点では解決が済んでいる
pub struct LoginPath {
    resolved: OnceCell<Option<String>>,
    shell: String,
    timeout: Duration,
}

impl LoginPath {
    /// `SHELL` のログインシェルに問い合わせる(なければ `/bin/zsh`)
    pub fn from_env() -> Self {
        Self::with_shell(
            std::env::var("SHELL").unwrap_or_else(|_| DEFAULT_SHELL.to_owned()),
            TIMEOUT,
        )
    }

    fn with_shell(shell: String, timeout: Duration) -> Self {
        Self {
            resolved: OnceCell::new(),
            shell,
            timeout,
        }
    }

    /// 問い合わせずに、PATHを決め打ちにする(テスト用)
    #[cfg(test)]
    pub fn fixed(path: Option<String>) -> Self {
        Self {
            resolved: OnceCell::new_with(Some(path)),
            shell: String::new(),
            timeout: TIMEOUT,
        }
    }

    /// 子プロセスへ渡すPATH。`None` は、解決できなかったので継承したPATHのままにすること
    pub async fn get(&self) -> Option<&str> {
        self.resolved
            .get_or_init(|| async {
                let shell = self.shell.clone();
                let timeout = self.timeout;
                let result = tokio::task::spawn_blocking(move || resolve(&shell, timeout))
                    .await
                    .unwrap_or_else(|error| Err(format!("問い合わせが異常終了した: {error}")));
                match result {
                    Ok(path) => Some(path),
                    Err(reason) => {
                        eprintln!("[patrol] ログインシェルのPATHを取れないため、継承したPATHを使う: {reason}");
                        None
                    }
                }
            })
            .await
            .as_deref()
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

    #[tokio::test]
    async fn get_falls_back_to_the_inherited_path_when_the_shell_fails() {
        let directory = tempfile::tempdir().unwrap();
        let shell = fake_shell(directory.path(), "exit 1");
        let path = LoginPath::with_shell(shell, Duration::from_secs(5));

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
        let path = LoginPath::with_shell(shell, Duration::from_secs(5));

        let (first, second) = tokio::join!(path.get(), path.get());

        assert_eq!((first, second), (Some("/resolved"), Some("/resolved")));
        assert_eq!(std::fs::read_to_string(counter).unwrap(), "x\n");
    }
}
