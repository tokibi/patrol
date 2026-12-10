//! `CommandRunner` のプロセス実装。Swift版の `ProcessCommandRunner` と同じ規則で外部コマンドを実行する。
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use patrol_core::auth::{CommandError, CommandRunner};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::Command;

use crate::login_path::LoginPath;

/// 子プロセスの実行時間の上限。`gh auth token` は通常は一瞬で終わるが、キーチェーンの許可待ちなどで終わらないことがある。
/// ポーリングは全ホストの取得完了を待つため、1つのコマンドが終わらないと全ホストの更新が止まる。
/// 上限を過ぎたら子プロセスを終了させ、そのホストだけ認証エラーとして扱う
const COMMAND_TIMEOUT: Duration = Duration::from_secs(30);

/// 子プロセスには、ログインシェルのPATH(`LoginPath`)を `PATH` として渡す。解決できなかった場合は継承したPATHのまま。
/// アプリ自身の環境変数は変えない(`set_var` は安全でなく、他のスレッドから見えるため)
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
        // 解決の完了を待つ(上限は `LoginPath` のタイムアウト)ので、最初の `gh auth token` から正しいPATHで動く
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
    // PATHの解決をenvに任せるため、実行ファイルが存在しない場合はenvが127で終了する
    let mut command = Command::new("/usr/bin/env");
    command.arg(executable).args(arguments);
    if let Some(path) = path {
        command.env("PATH", path);
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // 呼び出しが取り消されて子が残らないようにする保険(上限に達したときは下で明示的に終了させる)
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| CommandError::ExecutableNotFound)?;
    let stdout = child.stdout.take().expect("stdoutはpipedで生成している");
    let stderr = child.stderr.take().expect("stderrはpipedで生成している");

    // 出力がパイプバッファを超えるとデッドロックするため、終了を待つ間もパイプを読み続ける。
    // 出力の読み切りまでを含めて上限を掛ける(子が起動した孫がパイプを持ち続けても、終わらずに待たない)
    let finished = tokio::time::timeout(timeout, async {
        tokio::join!(read_all(stdout), read_all(stderr), child.wait())
    })
    .await;
    let Ok((stdout, stderr, status)) = finished else {
        // 上限に達した。終了させ、終了を回収して(ゾンビを残さず)、時間切れを失敗として返す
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

/// パイプを最後まで読む。読めなかった分は、出力がなかったものとして扱う
async fn read_all(mut pipe: impl AsyncRead + Unpin) -> Vec<u8> {
    let mut data = Vec::new();
    let _ = pipe.read_to_end(&mut data).await;
    data
}

/// 終了コード。シグナルで終了した場合は、Swiftの `terminationStatus` と同じくシグナル番号を返す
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

    /// 継承したPATHのまま動くランナー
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
        // 継承したPATHのままのランナーには見つからない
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
        // パイプバッファ(通常64KiB)を超える量を、stdoutとstderrの両方へ書く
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
        // `sh` が自分のPIDを書いてから `sleep` に置き換わるので、PIDは子プロセスのもの
        let script = format!("echo $$ > '{}'; exec sleep 30", pid_file.display());
        let runner = ProcessCommandRunner::with_timeout(
            Arc::new(LoginPath::fixed(None)),
            Duration::from_millis(300),
        );
        let started = std::time::Instant::now();

        let result = runner.run("sh", &["-c", &script]).await;

        // 30秒のsleepを待たずに戻る
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "{:?}",
            started.elapsed()
        );
        // 認証エラーとして扱われる(`gh` が見つからない扱いにはしない)
        let Err(CommandError::Failed { stderr, .. }) = result else {
            panic!("Failedになるはず: {result:?}");
        };
        assert!(stderr.contains("以内に終わらなかった"), "{stderr}");
        // 子は終了していて、回収済み(ゾンビならkill -0が成功する)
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
        // 引数はシェルを通らない(空白・クォート・$を含んでもそのまま渡る)
        let output = inherited()
            .run("printf", &["%s|", "a b", "$HOME", "'q'"])
            .await
            .unwrap();
        assert_eq!(output, "a b|$HOME|'q'|");
    }
}
