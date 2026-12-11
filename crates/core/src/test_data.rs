//! Common factories reused by the tests of each module (Swift's TestData).
//! What corresponds to Swift's arguments with default values returns the default value, and a test overrides it with struct update syntax.

use std::sync::atomic::{AtomicU64, Ordering};

use chrono::{DateTime, TimeZone, Utc};
use url::Url;
use uuid::Uuid;

use crate::channels::ChannelConfig;
use crate::hosts::GitHubHost;
use crate::ids::{ChannelId, HostId, QueryId};
use crate::models::{CiState, Issue, LatestComment, PullRequest, QuerySnapshot, ReviewDecision};
use crate::queries::QueryConfig;

pub fn at(unix_seconds: i64) -> DateTime<Utc> {
    Utc.timestamp_opt(unix_seconds, 0).unwrap()
}

pub fn url(text: &str) -> Url {
    Url::parse(text).unwrap()
}

/// A different ID on each call (like `UUID()` in Swift tests)
pub fn unique_uuid() -> Uuid {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    Uuid::from_u128(
        0xFEED_0000_0000_4000_8000_0000_0000_0000
            | u128::from(COUNTER.fetch_add(1, Ordering::Relaxed)),
    )
}

pub fn unique_host_id() -> HostId {
    HostId::new(unique_uuid())
}

pub fn pr() -> PullRequest {
    PullRequest {
        id: "PR_1".to_owned(),
        title: "Fix the bug".to_owned(),
        url: url("https://github.com/octocat/hello/pull/12"),
        repository: "octocat/hello".to_owned(),
        number: 12,
        updated_at: at(1_700_000_000),
        is_draft: false,
        ci_state: CiState::None,
        checks: Vec::new(),
        checks_total_count: 0,
        review_decision: ReviewDecision::None,
        reviewers: Vec::new(),
        labels: Vec::new(),
        latest_comment: None,
        latest_commented_review: None,
    }
}

pub fn pr_with_ci(ci_state: CiState) -> PullRequest {
    PullRequest { ci_state, ..pr() }
}

pub fn issue() -> Issue {
    Issue {
        id: "I_1".to_owned(),
        title: "Something is broken".to_owned(),
        url: url("https://github.com/octocat/hello/issues/34"),
        repository: "octocat/hello".to_owned(),
        number: 34,
        updated_at: at(1_700_000_000),
        labels: Vec::new(),
        latest_comment: None,
    }
}

pub fn latest_comment() -> LatestComment {
    LatestComment {
        id: "IC_1".to_owned(),
        author: "alice".to_owned(),
        excerpt: "nice work".to_owned(),
        url: Some(url(
            "https://github.com/octocat/hello/pull/12#issuecomment-IC_1",
        )),
        is_mine: false,
        created_at: at(1_700_000_100),
    }
}

pub const FIRST_QUERY_ID: QueryId = QueryId::from_u128(1);

pub fn query() -> QueryConfig {
    QueryConfig {
        id: FIRST_QUERY_ID,
        name: "レビュー待ち".to_owned(),
        search_query: "is:open is:pr review-requested:@me".to_owned(),
        host_id: None,
        channel_id: ChannelConfig::MUTED_CHANNEL_ID,
    }
}

pub fn query_snapshot() -> QuerySnapshot {
    QuerySnapshot {
        id: FIRST_QUERY_ID,
        items: Vec::new(),
        error: None,
    }
}

pub const CUSTOM_CHANNEL_ID: ChannelId =
    ChannelId::from_u128(0xCCCCCCCC_0000_4000_8000_000000000001);

pub fn channel() -> ChannelConfig {
    ChannelConfig {
        id: CUSTOM_CHANNEL_ID,
        name: "仕事".to_owned(),
        symbol_name: "tray.full".to_owned(),
        shows_in_menu_bar: true,
        notify_on_new_match: true,
        notify_on_ci_change: true,
        notify_on_review_decision: true,
        notify_on_new_comment: false,
    }
}

/// `ghes.example.com` (pollInterval 300). Used by the settings file tests
pub fn ghes() -> GitHubHost {
    GitHubHost {
        poll_interval: 300.0,
        ..GitHubHost::new(
            HostId::from_u128(0xAAAAAAAA_0000_4000_8000_000000000001),
            "ghes.example.com",
        )
    }
}
