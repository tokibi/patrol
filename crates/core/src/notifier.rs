//! Conversion from diff events to macOS notification content (the Swift app's `Notifier.swift`).

use std::collections::HashSet;

use url::Url;

use crate::channels::ChannelConfig;
use crate::collections::first_by_key;
use crate::ids::ChannelId;
use crate::models::{PullRequest, WorkItem};
use crate::polling::Event;
use crate::queries::QueryConfig;

/// The kind of a notification subject line. The shell chooses the wording per language
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotificationTitle {
    NewMatch { channel: String },
    CiFailed,
    CiRecovered,
    ReviewApproved,
    ChangesRequested,
    NewComment,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationContent {
    pub title: NotificationTitle,
    pub body: String,
    pub url: Option<Url>,
}

/// The event kind used to deduplicate notifications
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum EmissionKind {
    NewMatch,
    CiFailed,
    CiRecovered,
    ReviewApproved,
    ChangesRequested,
    NewComment,
}

/// Routes each event to the channel of the query it came from,
/// filters it by the channel's toggles and converts it to macOS notification content.
/// An event whose channel id is not in the list (a deleted reference) is not notified.
/// To handle a duplicate match by several queries, only the first event for the same channel, item and event kind is kept.
pub fn contents(events: &[Event], channels: &[ChannelConfig]) -> Vec<NotificationContent> {
    let channel_by_id = first_by_key(channels, |channel: &ChannelConfig| channel.id);
    let mut emitted: HashSet<(ChannelId, EmissionKind, String)> = HashSet::new();

    // Filters by channel resolution, then toggle, then deduplication. Returns the channel only if the event passes all three
    let mut route = |query: &QueryConfig,
                     kind: EmissionKind,
                     item_id: &str,
                     is_enabled: fn(&ChannelConfig) -> bool|
     -> Option<&ChannelConfig> {
        let channel = *channel_by_id.get(&query.channel_id)?;
        if !is_enabled(channel) {
            return None;
        }
        emitted
            .insert((channel.id, kind, item_id.to_owned()))
            .then_some(channel)
    };

    events
        .iter()
        .filter_map(|event| match event {
            Event::NewMatch { query, item } => {
                let channel = route(query, EmissionKind::NewMatch, item.id(), |channel| {
                    channel.notify_on_new_match
                })?;
                Some(NotificationContent {
                    title: NotificationTitle::NewMatch {
                        channel: channel.name.clone(),
                    },
                    body: body_of(item),
                    url: Some(url_of(item).clone()),
                })
            }
            Event::CiFailed { query, pr } => {
                route(query, EmissionKind::CiFailed, &pr.id, |channel| {
                    channel.notify_on_ci_change
                })?;
                Some(pr_content(NotificationTitle::CiFailed, pr))
            }
            Event::CiRecovered { query, pr } => {
                route(query, EmissionKind::CiRecovered, &pr.id, |channel| {
                    channel.notify_on_ci_change
                })?;
                Some(pr_content(NotificationTitle::CiRecovered, pr))
            }
            Event::ReviewApproved { query, pr } => {
                route(query, EmissionKind::ReviewApproved, &pr.id, |channel| {
                    channel.notify_on_review_decision
                })?;
                Some(pr_content(NotificationTitle::ReviewApproved, pr))
            }
            Event::ChangesRequested { query, pr } => {
                route(query, EmissionKind::ChangesRequested, &pr.id, |channel| {
                    channel.notify_on_review_decision
                })?;
                Some(pr_content(NotificationTitle::ChangesRequested, pr))
            }
            Event::NewComment {
                query,
                item,
                comment,
            } => {
                route(query, EmissionKind::NewComment, item.id(), |channel| {
                    channel.notify_on_new_comment
                })?;
                Some(NotificationContent {
                    title: NotificationTitle::NewComment,
                    body: format!(
                        "{} {}: {}",
                        reference_of(item),
                        comment.author,
                        comment.excerpt
                    ),
                    url: Some(comment.url.clone().unwrap_or_else(|| url_of(item).clone())),
                })
            }
        })
        .collect()
}

fn pr_content(title: NotificationTitle, pr: &PullRequest) -> NotificationContent {
    NotificationContent {
        title,
        body: format!("{}#{} {}", pr.repository, pr.number, pr.title),
        url: Some(pr.url.clone()),
    }
}

fn body_of(item: &WorkItem) -> String {
    match item {
        WorkItem::PullRequest(pr) => format!("{}#{} {}", pr.repository, pr.number, pr.title),
        WorkItem::Issue(issue) => format!("{}#{} {}", issue.repository, issue.number, issue.title),
    }
}

fn url_of(item: &WorkItem) -> &Url {
    match item {
        WorkItem::PullRequest(pr) => &pr.url,
        WorkItem::Issue(issue) => &issue.url,
    }
}

/// A short "owner/name#number" reference (a comment notification leads with the excerpt, not the title)
fn reference_of(item: &WorkItem) -> String {
    match item {
        WorkItem::PullRequest(pr) => format!("{}#{}", pr.repository, pr.number),
        WorkItem::Issue(issue) => format!("{}#{}", issue.repository, issue.number),
    }
}

#[cfg(test)]
mod tests;
