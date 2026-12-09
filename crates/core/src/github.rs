//! GitHubからの取得の契約。Swift版の `GitHubFetching`(PollingService.swift)と
//! `GitHubClientError` / `QueryFetchResult`(GitHubClient.swift)、`TokenError`(TokenProvider.swift)に対応する。
//!
//! ポーリングはこのtraitだけに依存し、テストではテストダブルに差し替える。
//! Swift版のエラーは型を持たないため、Swift版で `URLError` や `DecodingError` として投げられていた失敗は
//! `GitHubClientError::Transport` にまとめる。
pub mod client;
mod decode;
pub mod transport;

use async_trait::async_trait;
use chrono::{DateTime, Utc};

use crate::models::WorkItem;
use crate::queries::QueryConfig;

/// `gh auth token` によるトークン取得の失敗
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenError {
    GhNotInstalled,
    NotLoggedIn(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitHubClientError {
    Unauthorized,
    RateLimited {
        reset_at: Option<DateTime<Utc>>,
    },
    Http {
        status: u16,
    },
    /// dataがnullで、errorsのみが返された場合(メッセージ一覧)
    GraphQl(Vec<String>),
    /// トークンの取得に失敗した。ポーリングは認証エラーとして扱う
    Token(TokenError),
    /// 通信、またはレスポンスの解析に失敗した。ポーリングはネットワークエラーとして扱う
    Transport(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryFetchResult {
    /// None = このクエリの取得失敗(呼び出し側が前回値で補完する)
    pub items: Option<Vec<WorkItem>>,
    pub error_message: Option<String>,
}

#[async_trait]
pub trait GitHubFetching: Send + Sync {
    async fn viewer_login(&self) -> Result<String, GitHubClientError>;
    /// `configs` と同数・同順の結果を返すこと(呼び出し側がzipで対応付ける契約)。
    async fn fetch_queries(
        &self,
        configs: &[QueryConfig],
    ) -> Result<Vec<QueryFetchResult>, GitHubClientError>;
}
