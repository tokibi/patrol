//! The contract for fetching from GitHub. Corresponds to `GitHubFetching` (PollingService.swift) of the Swift version,
//! `GitHubClientError` / `QueryFetchResult` (GitHubClient.swift), and `TokenError` (TokenProvider.swift).
//!
//! Polling depends only on this trait, and tests replace it with a test double.
//! Errors in the Swift version have no type, so failures that the Swift version threw as `URLError` or `DecodingError`
//! are grouped into `GitHubClientError::Transport`.
pub mod client;
mod decode;
pub mod transport;

use async_trait::async_trait;
use chrono::{DateTime, Utc};

use crate::models::WorkItem;
use crate::queries::QueryConfig;

/// A failure to get a token with `gh auth token`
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
    /// When data is null and only errors are returned (a list of messages)
    GraphQl(Vec<String>),
    /// Getting the token failed. Polling treats it as an authentication error
    Token(TokenError),
    /// The communication or the parsing of the response failed. Polling treats it as a network error
    Transport(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryFetchResult {
    /// None = fetching this query failed (the caller fills in the previous value)
    pub items: Option<Vec<WorkItem>>,
    pub error_message: Option<String>,
}

#[async_trait]
pub trait GitHubFetching: Send + Sync {
    async fn viewer_login(&self) -> Result<String, GitHubClientError>;
    /// Returns results in the same number and order as `configs` (a contract so the caller can match them with zip).
    async fn fetch_queries(
        &self,
        configs: &[QueryConfig],
    ) -> Result<Vec<QueryFetchResult>, GitHubClientError>;
}
