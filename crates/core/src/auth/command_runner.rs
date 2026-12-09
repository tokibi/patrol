//! 外部コマンドの実行の抽象(Swift版の `CommandRunning`)。コアはプロセスを起動しない(clippyで禁止)ため、
//! 実行はシェルが実装する。Swift版の `ProcessCommandRunner` が担っていた次の規則は、実装側が守る。
//!
//! - PATHの解決を `/usr/bin/env` に任せる。実行ファイルが存在しない(起動できない、またはenvが127で終了する)場合は
//!   `ExecutableNotFound` とする
//! - 出力がパイプバッファを超えるとデッドロックするため、終了を待つ前にstdoutとstderrを読み切る
//! - 非0で終了した場合は、stderrの前後の空白を除いて `Failed` とする

use async_trait::async_trait;

/// コマンド実行の失敗。Swift版の `CommandError`(実行ファイルなし)と `CommandFailure`(非0終了)を1つにまとめている
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandError {
    ExecutableNotFound,
    Failed { exit_code: i32, stderr: String },
}

#[async_trait]
pub trait CommandRunner: Send + Sync {
    /// 成功時はstdoutを返す。実行ファイルが見つからない場合は `CommandError::ExecutableNotFound`、
    /// 非0で終了した場合は `CommandError::Failed` を返す。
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

    /// 結果列を順に返し、呼び出しを記録する `CommandRunner` のテストダブル(Swift版のFakeRunner)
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
