//! 差分イベントからmacOS通知の内容への変換(Swift版の `Notifier.swift`)。

use std::collections::HashSet;

use url::Url;

use crate::channels::ChannelConfig;
use crate::collections::first_by_key;
use crate::ids::ChannelId;
use crate::models::{PullRequest, WorkItem};
use crate::polling::Event;
use crate::queries::QueryConfig;

/// 通知の件名の種類。文言はシェルが言語ごとに決める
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

/// 通知の重複排除に使う、イベントの種別
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum EmissionKind {
    NewMatch,
    CiFailed,
    CiRecovered,
    ReviewApproved,
    ChangesRequested,
    NewComment,
}

/// イベントを発生元クエリの所属チャンネルへルーティングし、
/// チャンネルのトグルで選別してmacOS通知向けの内容に変換する。
/// 一覧に存在しないチャンネルid(削除済み参照)のイベントは通知しない。
/// 複数クエリの重複マッチに対処するため、同一チャンネル×同一アイテム×同種イベントは最初の1件のみ残す。
pub fn contents(events: &[Event], channels: &[ChannelConfig]) -> Vec<NotificationContent> {
    let channel_by_id = first_by_key(channels, |channel: &ChannelConfig| channel.id);
    let mut emitted: HashSet<(ChannelId, EmissionKind, String)> = HashSet::new();

    // チャンネル解決 → トグル → 重複排除の順に絞り込む。通った場合だけ、そのチャンネルを返す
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

/// "owner/name#番号" の短い参照(コメント通知の本文はタイトルではなく抜粋を主役にする)
fn reference_of(item: &WorkItem) -> String {
    match item {
        WorkItem::PullRequest(pr) => format!("{}#{}", pr.repository, pr.number),
        WorkItem::Issue(issue) => format!("{}#{}", issue.repository, issue.number),
    }
}

#[cfg(test)]
mod tests;
