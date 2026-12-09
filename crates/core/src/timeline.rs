//! アクティビティ(タイムライン)の履歴とその永続化(Swift版の `Timeline.swift`)。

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
    /// 既知のPR/issueに他人のコメントが付いた(会話・レビュー提出)
    NewComment,
    /// 旧・未読になった通知(通知系統は2026-07廃止)。kindを削除すると保存済み配列の
    /// デコードが丸ごと失敗するため、デコード互換のためにのみ残す(行はloadが破棄する)
    Notification,
}

/// タイムラインに記録する1件のイベント。発生元クエリのIDに関連付けられ、チャンネルへの帰属は
/// 表示時にクエリの「現在の」所属で解決する(クエリがチャンネルを移動すると過去の
/// イベントも一緒に移る)。タイトル等の表示値は記録時点で切り出して保持するため、
/// アイテムの後続変化の影響を受けない。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineEvent {
    pub id: TimelineEventId,
    /// 検知時刻(記録側が付与する。同一tickで検知されたイベントは同時刻になる)
    #[serde(with = "crate::date")]
    pub occurred_at: DateTime<Utc>,
    pub kind: TimelineEventKind,
    /// 発生元クエリ。クエリへの関連付けの導入(2026-07)前の保存データはNoneでデコードされ、
    /// loadが破棄する
    #[serde(rename = "queryID", default, skip_serializing_if = "Option::is_none")]
    pub query_id: Option<QueryId>,
    pub title: String,
    /// "owner/name" 形式
    pub repository: String,
    /// 通知由来のイベントはPR/issue番号を持たないためNone
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<i64>,
    pub url: Url,
    /// 通知由来のイベントのGitHub reason(mention / review_requested 等)。PR/issue系はNone
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// newComment・通知由来のイベントのコメント投稿者・本文抜粋(未取得はNone)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment_author: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment_excerpt: Option<String>,
    /// reviewApproved / changesRequested の際に該当ステートのレビュワーがいる場合は、その先頭のlogin。
    /// 過去データ(この列追加以前)はNone
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approved_by: Option<String>,
    /// ciFailed の際の失敗check件数(検知時点)。過去データや取得不能時はNone
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed_check_count: Option<i64>,
    /// アーカイブした時刻。Noneは未読を表す。旧保存データにはキーがないためNoneで復元される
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

    /// 差分イベントからの変換。発生元クエリのIDに関連付ける。
    /// Swift版は `id` の既定値を `UUID()` にしていたため、ここでは呼び出し側が渡す(`IdGenerator` を使う)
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

    /// 通知・コメント・CIなどの付加情報を持たない、基本の項目だけのイベント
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

/// イベントの題材(PR/issueの表示値。コメントの場合は開き先をコメント位置に差し替えたもの)
struct Subject<'a> {
    title: &'a str,
    repository: &'a str,
    number: i64,
    url: Url,
}

fn count(length: usize) -> i64 {
    i64::try_from(length).unwrap_or(i64::MAX)
}

/// 該当ステートのレビュワーの先頭のlogin
fn first_reviewer(pr: &PullRequest, state: ReviewerState) -> Option<String> {
    pr.reviewers
        .iter()
        .find(|reviewer| reviewer.state == state)
        .map(|reviewer| reviewer.login.clone())
}

/// アクティビティの表示1行。同じ検知(同時刻・同種・同一アイテム)を複数クエリが
/// 検出した場合は1行に畳み、検出したクエリの現在名を併記する。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineEntry {
    /// 代表イベント(畳んだ中で保存順の先頭)
    pub event: TimelineEvent,
    /// このイベントを検出したクエリの現在名(保存順。同名は1つにまとめる)
    pub query_names: Vec<String>,
}

impl TimelineEntry {
    pub fn id(&self) -> TimelineEventId {
        self.event.id
    }
}

/// タイムライン履歴の永続化。配列は常に新しい順で保持する。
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
        // 旧形式の残骸は読み込み時に破棄する:
        // - 廃止済み通知系統(2026-07)の行(どのクエリにも属さず表示のみ残るため)
        // - クエリへの関連付けの導入(2026-07)前の行(queryIDがなく、チャンネルを解決できないため)
        events
            .into_iter()
            .filter(|event| {
                event.kind != TimelineEventKind::Notification && event.query_id.is_some()
            })
            .collect()
    }

    /// 新規イベントを先頭(新しい側)に追加し、上限で切り詰めて保存する。保存後の全体を返す。
    pub fn append(&self, events: Vec<TimelineEvent>) -> Vec<TimelineEvent> {
        let mut merged = events;
        merged.extend(self.load());
        merged.truncate(Self::MAX_EVENTS);
        self.save(&merged);
        merged
    }

    /// 指定IDの未読イベントをアーカイブして保存する。イベント自体は削除しない。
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
