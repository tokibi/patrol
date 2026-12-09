//! `CommandRunner` のプロセス実装。Swift版の `ProcessCommandRunner` と同じ規則で外部コマンドを実行する。
use std::process::{Command, Stdio};
use std::sync::Arc;

use async_trait::async_trait;
use patrol_core::auth::{CommandError, CommandRunner};

use crate::login_path::LoginPath;

/// 子プロセスには、ログインシェルのPATH(`LoginPath`)を `PATH` として渡す。解決できなかった場合は継承したPATHのまま。
/// アプリ自身の環境変数は変えない(`set_var` は安全でなく、他のスレッドから見えるため)
pub struct ProcessCommandRunner {
    path: Arc<LoginPath>,
}

impl ProcessCommandRunner {
    pub fn new(path: Arc<LoginPath>) -> Self {
        Self { path }
    }
}

#[async_trait]
impl CommandRunner for ProcessCommandRunner {
    async fn run(&self, executable: &str, arguments: &[&str]) -> Result<String, CommandError> {
        // 生成から終了待ちまでをブロッキングのスレッド内に閉じる(Swift版のTask.detachedと同じ)
        // 解決の完了を待つ(上限は `LoginPath` のタイムアウト)ので、最初の `gh auth token` から正しいPATHで動く
        let path = self.path.get().await.map(str::to_owned);
        let executable = executable.to_owned();
        let arguments: Vec<String> = arguments
            .iter()
            .map(|&argument| argument.to_owned())
            .collect();
        tokio::task::spawn_blocking(move || run_blocking(&executable, &arguments, path.as_deref()))
            .await
            .unwrap_or(Err(CommandError::ExecutableNotFound))
    }
}

fn run_blocking(
    executable: &str,
    arguments: &[String],
    path: Option<&str>,
) -> Result<String, CommandError> {
    // PATHの解決をenvに任せるため、実行ファイルが存在しない場合はenvが127で終了する
    let mut command = Command::new("/usr/bin/env");
    command.arg(executable).args(arguments);
    if let Some(path) = path {
        command.env("PATH", path);
    }
    let child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| CommandError::ExecutableNotFound)?;

    // 出力がパイプバッファを超えるとデッドロックするため、終了を待つ前にパイプを読み切る
    // (`wait_with_output` はstdoutとstderrを同時に読み切ってから終了を待つ)
    let output = child
        .wait_with_output()
        .map_err(|_| CommandError::ExecutableNotFound)?;

    match exit_code(&output.status) {
        0 => Ok(String::from_utf8_lossy(&output.stdout).into_owned()),
        127 => Err(CommandError::ExecutableNotFound),
        exit_code => Err(CommandError::Failed {
            exit_code,
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        }),
    }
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
    async fn arguments_are_passed_through_env_without_a_shell() {
        // 引数はシェルを通らない(空白・クォート・$を含んでもそのまま渡る)
        let output = inherited()
            .run("printf", &["%s|", "a b", "$HOME", "'q'"])
            .await
            .unwrap();
        assert_eq!(output, "a b|$HOME|'q'|");
    }
}
