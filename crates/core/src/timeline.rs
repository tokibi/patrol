//! The activity (timeline) history and its persistence (the Swift app's `Timeline.swift`).

use std::collections::HashSet;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use url::Url;

use crate::ids::{QueryId, TimelineEventId};
use crate::kv_store::KeyValueStore;
use crate::models::{CheckState, PullRequest, ReviewerState, WorkItem};
use crate::polling::Event;
use crate::queries::QueryConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TimelineEventKind {
    NewMatch,
    CiFailed,
    CiRecovered,
    ReviewApproved,
    ChangesRequested,
    /// Someone else commented on a known PR/issue (a conversation comment or a submitted review)
    NewComment,
    /// The old kind for a notification that became unread (the notification system was retired in 2026-07). Deleting the kind would make
    /// decoding the whole stored array fail, so it stays only for decode compatibility (`load` discards such rows)
    Notification,
}

/// One event recorded in the timeline. It is linked to the id of the query it came from, and its channel
/// is resolved at display time from the query's "current" channel (when a query moves to another channel, its past
/// events move with it). Display values such as the title are cut out and kept at the time of recording,
/// so later changes to the item do not affect them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineEvent {
    pub id: TimelineEventId,
    /// The detection time (assigned by the recording side. Events detected in the same tick get the same time)
    #[serde(with = "crate::date")]
    pub occurred_at: DateTime<Utc>,
    pub kind: TimelineEventKind,
    /// The query it came from. Data stored before queries were linked (2026-07) decodes as None,
    /// and `load` discards it
    #[serde(rename = "queryID", default, skip_serializing_if = "Option::is_none")]
    pub query_id: Option<QueryId>,
    pub title: String,
    /// "owner/name" format
    pub repository: String,
    /// An event from a notification has no PR/issue number, so it is None
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<i64>,
    pub url: Url,
    /// The GitHub reason of an event from a notification (mention / review_requested and so on). None for PR/issue events
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The comment author and body excerpt for newComment and events from notifications (None if not fetched)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment_author: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment_excerpt: Option<String>,
    /// For reviewApproved / changesRequested, the login of the first reviewer in that state, if there is one.
    /// None for past data (from before this column was added)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approved_by: Option<String>,
    /// For ciFailed, the number of failed checks (at the time of detection). None for past data or when it cannot be fetched
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed_check_count: Option<i64>,
    /// The time it was archived. None means unread. Old stored data has no key, so it is restored as None
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "crate::date::option"
    )]
    pub archived_at: Option<DateTime<Utc>>,
}

impl TimelineEvent {
    pub fn is_archived(&self) -> bool {
        self.archived_at.is_some()
    }

    pub fn archived(&self, date: DateTime<Utc>) -> Self {
        Self {
            archived_at: Some(date),
            ..self.clone()
        }
    }

    /// Conversion from a diff event. Links it to the id of the query it came from.
    /// The Swift app defaulted `id` to `UUID()`, so here the caller passes it (using `IdGenerator`)
    pub fn make(event: &Event, at: DateTime<Utc>, id: TimelineEventId) -> Self {
        match event {
            Event::NewMatch { query, item } => match item {
                WorkItem::PullRequest(pr) => Self::make_pull_request(
                    id,
                    at,
                    TimelineEventKind::NewMatch,
                    query,
                    pr,
                    None,
                    None,
                ),
                WorkItem::Issue(issue) => Self::basic(
                    id,
                    at,
                    TimelineEventKind::NewMatch,
                    query,
                    Subject {
                        title: &issue.title,
                        repository: &issue.repository,
                        number: issue.number,
                        url: issue.url.clone(),
                    },
                ),
            },
            Event::CiFailed { query, pr } => Self::make_pull_request(
                id,
                at,
                TimelineEventKind::CiFailed,
                query,
                pr,
                None,
                Some(count(
                    pr.checks
                        .iter()
                        .filter(|check| check.state == CheckState::Failure)
                        .count(),
                )),
            ),
            Event::CiRecovered { query, pr } => Self::make_pull_request(
                id,
                at,
                TimelineEventKind::CiRecovered,
                query,
                pr,
                None,
                None,
            ),
            Event::ReviewApproved { query, pr } => Self::make_pull_request(
                id,
                at,
                TimelineEventKind::ReviewApproved,
                query,
                pr,
                first_reviewer(pr, ReviewerState::Approved),
                None,
            ),
            Event::ChangesRequested { query, pr } => Self::make_pull_request(
                id,
                at,
                TimelineEventKind::ChangesRequested,
                query,
                pr,
                first_reviewer(pr, ReviewerState::ChangesRequested),
                None,
            ),
            Event::NewComment {
                query,
                item,
                comment,
            } => {
                let (title, repository, number, item_url) = match item {
                    WorkItem::PullRequest(pr) => (&pr.title, &pr.repository, pr.number, &pr.url),
                    WorkItem::Issue(issue) => {
                        (&issue.title, &issue.repository, issue.number, &issue.url)
                    }
                };
                Self {
                    comment_author: Some(comment.author.clone()),
                    comment_excerpt: Some(comment.excerpt.clone()),
                    ..Self::basic(
                        id,
                        at,
                        TimelineEventKind::NewComment,
                        query,
                        Subject {
                            title,
                            repository,
                            number,
                            url: comment.url.clone().unwrap_or_else(|| item_url.clone()),
                        },
                    )
                }
            }
        }
    }

    fn make_pull_request(
        id: TimelineEventId,
        at: DateTime<Utc>,
        kind: TimelineEventKind,
        query: &QueryConfig,
        pr: &PullRequest,
        approved_by: Option<String>,
        failed_check_count: Option<i64>,
    ) -> Self {
        Self {
            approved_by,
            failed_check_count,
            ..Self::basic(
                id,
                at,
                kind,
                query,
                Subject {
                    title: &pr.title,
                    repository: &pr.repository,
                    number: pr.number,
                    url: pr.url.clone(),
                },
            )
        }
    }

    /// An event with only the basic fields, with no extra information such as notification, comment or CI
    fn basic(
        id: TimelineEventId,
        at: DateTime<Utc>,
        kind: TimelineEventKind,
        query: &QueryConfig,
        subject: Subject<'_>,
    ) -> Self {
        Self {
            id,
            occurred_at: at,
            kind,
            query_id: Some(query.id),
            title: subject.title.to_owned(),
            repository: subject.repository.to_owned(),
            number: Some(subject.number),
            url: subject.url,
            reason: None,
            comment_author: None,
            comment_excerpt: None,
            approved_by: None,
            failed_check_count: None,
            archived_at: None,
        }
    }
}

/// The subject of the event (the display values of the PR/issue. For a comment, the open target is replaced with the comment's position)
struct Subject<'a> {
    title: &'a str,
    repository: &'a str,
    number: i64,
    url: Url,
}

fn count(length: usize) -> i64 {
    i64::try_from(length).unwrap_or(i64::MAX)
}

/// The login of the first reviewer in that state
fn first_reviewer(pr: &PullRequest, state: ReviewerState) -> Option<String> {
    pr.reviewers
        .iter()
        .find(|reviewer| reviewer.state == state)
        .map(|reviewer| reviewer.login.clone())
}

/// One display row of the activity. When several queries detect the same detection (same time, same kind, same
/// item), it is folded into one row, and the current names of the queries that detected it are shown together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineEntry {
    /// The representative event (the first in stored order among the folded ones)
    pub event: TimelineEvent,
    /// The current names of the queries that detected this event (in stored order. The same name is merged into one)
    pub query_names: Vec<String>,
}

impl TimelineEntry {
    pub fn id(&self) -> TimelineEventId {
        self.event.id
    }
}

/// Persistence of the timeline history. The array is always kept newest first.
pub struct TimelineStore {
    store: Arc<dyn KeyValueStore>,
}

impl TimelineStore {
    pub const MAX_EVENTS: usize = 200;

    const KEY: &'static str = "timeline.v1";

    pub fn new(store: Arc<dyn KeyValueStore>) -> Self {
        Self { store }
    }

    pub fn load(&self) -> Vec<TimelineEvent> {
        let Some(events) = self
            .store
            .get(Self::KEY)
            .and_then(|json| serde_json::from_str::<Vec<TimelineEvent>>(&json).ok())
        else {
            return Vec::new();
        };
        // Leftovers of old formats are discarded on load:
        // - Rows of the retired notification system (2026-07) (they belong to no query, so they would stay and only be displayed)
        // - Rows from before queries were linked (2026-07) (they have no queryID, so the channel cannot be resolved)
        events
            .into_iter()
            .filter(|event| {
                event.kind != TimelineEventKind::Notification && event.query_id.is_some()
            })
            .collect()
    }

    /// Adds new events at the front (the newer side), trims to the limit and saves. Returns the whole list after saving.
    pub fn append(&self, events: Vec<TimelineEvent>) -> Vec<TimelineEvent> {
        let mut merged = events;
        merged.extend(self.load());
        merged.truncate(Self::MAX_EVENTS);
        self.save(&merged);
        merged
    }

    /// Archives the unread events with the given IDs and saves. The events themselves are not deleted.
    pub fn archive(&self, ids: &HashSet<TimelineEventId>, at: DateTime<Utc>) -> Vec<TimelineEvent> {
        let archived: Vec<TimelineEvent> = self
            .load()
            .into_iter()
            .map(|event| {
                if ids.contains(&event.id) && !event.is_archived() {
                    event.archived(at)
                } else {
                    event
                }
            })
            .collect();
        self.save(&archived);
        archived
    }

    fn save(&self, events: &[TimelineEvent]) {
        if let Ok(json) = serde_json::to_string(events) {
            self.store.set(Self::KEY, &json);
        }
    }
}

#[cfg(test)]
mod tests;
