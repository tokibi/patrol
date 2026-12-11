//! Factories reused by the tests of polling, timeline, notifications and app state (Swift's TestData).
//! The shared default values are in `test_data`, and this module holds only thin functions that combine them.

use chrono::{DateTime, Utc};

use crate::channels::ChannelConfig;
use crate::ids::{ChannelId, QueryId};
use crate::locale::{InitialNames, Locale};
use crate::models::{
    CiState, Issue, LatestComment, PullRequest, QuerySnapshot, ReviewDecision, Snapshot, WorkItem,
};
use crate::queries::QueryConfig;
use crate::test_data;

pub fn pr(id: &str) -> PullRequest {
    PullRequest {
        id: id.to_owned(),
        ..test_data::pr()
    }
}

pub fn pr_with(id: &str, ci_state: CiState, review_decision: ReviewDecision) -> PullRequest {
    PullRequest {
        ci_state,
        review_decision,
        ..pr(id)
    }
}

pub fn pr_item(id: &str) -> WorkItem {
    WorkItem::PullRequest(Box::new(pr(id)))
}

pub fn issue(id: &str) -> Issue {
    Issue {
        id: id.to_owned(),
        ..test_data::issue()
    }
}

pub fn issue_item(id: &str) -> WorkItem {
    WorkItem::Issue(Box::new(issue(id)))
}

pub fn comment(id: &str) -> LatestComment {
    LatestComment {
        id: id.to_owned(),
        url: Some(test_data::url(&format!(
            "https://github.com/octocat/hello/pull/12#issuecomment-{id}"
        ))),
        ..test_data::latest_comment()
    }
}

pub fn comment_at(id: &str, created_at: DateTime<Utc>) -> LatestComment {
    LatestComment {
        created_at,
        ..comment(id)
    }
}

pub fn query_with(id: u128, name: &str, channel_id: ChannelId) -> QueryConfig {
    QueryConfig {
        id: QueryId::from_u128(id),
        name: name.to_owned(),
        channel_id,
        ..test_data::query()
    }
}

/// The same toggles as `test_data::channel()`, changing only the end of the id (`id` is `CCCCCCCC-0000-4000-8000-0000000000XX`)
pub fn channel(id: u128, name: &str) -> ChannelConfig {
    ChannelConfig {
        id: ChannelId::from_u128(0xCCCC_CCCC_0000_4000_8000_0000_0000_0000 + id),
        name: name.to_owned(),
        ..test_data::channel()
    }
}

pub fn snapshot(queries: Vec<QuerySnapshot>) -> Snapshot {
    Snapshot {
        queries,
        host_issues: Vec::new(),
    }
}

pub fn query_snapshot(id: QueryId, items: Vec<WorkItem>) -> QuerySnapshot {
    QuerySnapshot {
        id,
        items,
        error: None,
    }
}

pub fn initial_names(locale: Locale) -> InitialNames {
    let names = match locale {
        Locale::Ja => [
            "デフォルト",
            "通知なし",
            "レビュー依頼",
            "自分のPR",
            "アサインissue",
        ],
        Locale::En => [
            "Default",
            "Muted",
            "Review requests",
            "My pull requests",
            "Assigned issues",
        ],
    };
    InitialNames {
        default_channel: names[0].to_owned(),
        muted_channel: names[1].to_owned(),
        review_requests: names[2].to_owned(),
        my_pull_requests: names[3].to_owned(),
        assigned_issues: names[4].to_owned(),
    }
}

pub fn ja_names() -> InitialNames {
    initial_names(Locale::Ja)
}
