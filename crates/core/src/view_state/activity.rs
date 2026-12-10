//! アクティビティ(`ActivityView`)。選択中チャンネルのイベント履歴

use chrono::{DateTime, Datelike, FixedOffset, NaiveDate, Utc};
use serde::Serialize;
use ts_rs::TS;

use crate::ids::TimelineEventId;
use crate::panel_state::ActivityTab;
use crate::timeline::{TimelineEntry, TimelineEventKind};

use super::ViewContext;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ActivityView {
    pub tab: ActivityTab,
    /// 未読の行数(同時検知を畳んだ後)
    pub unread_count: usize,
    pub archived_count: usize,
    /// アーカイブできるか(未読タブで、未読があるとき)。一括のボタンと、行ごとのボタンの両方に使う。
    /// ボタンの表示(ホバー)はUI
    pub can_archive: bool,
    /// 選択中のタブの行を、発生日ごとにまとめたもの(新しい順)。空なら「なし」
    pub groups: Vec<ActivityDayGroup>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ActivityDayGroup {
    /// 日付のまとまりの識別子(Reactのkey用)
    pub key: String,
    pub day: DayBucket,
    pub entries: Vec<ActivityRow>,
}

/// 発生日のバケット。ローカルのタイムゾーンの暦日で決める。見出しの文言はUIが整形する
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(
    export,
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum DayBucket {
    Today,
    Yesterday,
    /// 直近6日(今日・昨日を除く)は曜日で示す
    Weekday {
        weekday: Weekday,
    },
    /// それ以前は月日。年をまたぐ場合だけ年も出す
    Date {
        year: i32,
        month: u32,
        day: u32,
        shows_year: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl From<chrono::Weekday> for Weekday {
    fn from(weekday: chrono::Weekday) -> Self {
        match weekday {
            chrono::Weekday::Mon => Self::Monday,
            chrono::Weekday::Tue => Self::Tuesday,
            chrono::Weekday::Wed => Self::Wednesday,
            chrono::Weekday::Thu => Self::Thursday,
            chrono::Weekday::Fri => Self::Friday,
            chrono::Weekday::Sat => Self::Saturday,
            chrono::Weekday::Sun => Self::Sunday,
        }
    }
}

impl DayBucket {
    /// 今日・昨日・直近6日の曜日・それ以前の月日の順に判定する(未来の日付は曜日になる)
    pub fn of(date: DateTime<Utc>, now: DateTime<Utc>, offset: FixedOffset) -> Self {
        let day = date.with_timezone(&offset).date_naive();
        let today = now.with_timezone(&offset).date_naive();
        match (today - day).num_days() {
            0 => Self::Today,
            1 => Self::Yesterday,
            days_ago if days_ago < 7 => Self::Weekday {
                weekday: day.weekday().into(),
            },
            _ => Self::Date {
                year: day.year(),
                month: day.month(),
                day: day.day(),
                shows_year: day.year() != today.year(),
            },
        }
    }

    /// 同じ見出しになる日を同じバケットとして畳むためのキー
    fn key(self) -> String {
        match self {
            Self::Today => "today".to_owned(),
            Self::Yesterday => "yesterday".to_owned(),
            Self::Weekday { weekday } => format!("weekday-{weekday:?}").to_lowercase(),
            Self::Date {
                year, month, day, ..
            } => {
                let date = NaiveDate::from_ymd_opt(year, month, day)
                    .map_or_else(String::new, |date| date.to_string());
                format!("date-{date}")
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ActivityRow {
    #[ts(type = "string")]
    pub id: TimelineEventId,
    pub kind: ActivityKind,
    /// 種別ラベルの右に添える補足(誰が・何件)
    pub detail: Option<ActivityDetail>,
    #[ts(type = "string")]
    pub occurred_at: DateTime<Utc>,
    pub title: String,
    pub url: String,
    /// "owner/name"
    pub repository: String,
    pub number: Option<i64>,
    /// コメントの抜粋(空でないときだけ)
    pub comment_excerpt: Option<String>,
    pub comment_author: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub enum ActivityKind {
    NewMatch,
    CiFailed,
    CiRecovered,
    ReviewApproved,
    ChangesRequested,
    NewComment,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(
    export,
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ActivityDetail {
    /// 承認・修正リクエストをしたレビュワー、コメントの投稿者
    User { login: String },
    /// CI失敗のcheck件数
    FailedChecks { count: i64 },
}

impl ActivityKind {
    /// 廃止済みの通知由来のイベント(`Notification`)は、読み込みで捨てられるため表示しない
    fn of(kind: TimelineEventKind) -> Option<Self> {
        match kind {
            TimelineEventKind::NewMatch => Some(Self::NewMatch),
            TimelineEventKind::CiFailed => Some(Self::CiFailed),
            TimelineEventKind::CiRecovered => Some(Self::CiRecovered),
            TimelineEventKind::ReviewApproved => Some(Self::ReviewApproved),
            TimelineEventKind::ChangesRequested => Some(Self::ChangesRequested),
            TimelineEventKind::NewComment => Some(Self::NewComment),
            TimelineEventKind::Notification => None,
        }
    }
}

/// 選択中チャンネルのアクティビティ行(未読か、アーカイブ済みのどちらか)。
/// アクティビティの表示有無に関わらず、見出しの未読数も同じ行から数える
pub(super) fn rows(ctx: &ViewContext<'_>, archived: bool) -> Vec<ActivityRow> {
    let channel = Some(ctx.state.effective_selected_channel_id());
    ctx.state
        .timeline_entries(channel, Some(archived))
        .iter()
        .filter_map(activity_row)
        .collect()
}

impl ActivityView {
    pub(super) fn build(ctx: &ViewContext<'_>) -> Self {
        let unread = rows(ctx, false);
        let archived = rows(ctx, true);
        let (unread_count, archived_count) = (unread.len(), archived.len());
        let tab = ctx.panel.activity_tab;
        let shown = match tab {
            ActivityTab::Unread => unread,
            ActivityTab::Archived => archived,
        };
        Self {
            tab,
            unread_count,
            archived_count,
            can_archive: tab == ActivityTab::Unread && unread_count > 0,
            groups: group_by_day(shown, ctx.now, ctx.offset),
        }
    }
}

fn activity_row(entry: &TimelineEntry) -> Option<ActivityRow> {
    let event = &entry.event;
    let kind = ActivityKind::of(event.kind)?;
    let detail = match kind {
        ActivityKind::ReviewApproved | ActivityKind::ChangesRequested => event
            .approved_by
            .clone()
            .map(|login| ActivityDetail::User { login }),
        ActivityKind::CiFailed => event
            .failed_check_count
            .map(|count| ActivityDetail::FailedChecks { count }),
        ActivityKind::NewComment => event
            .comment_author
            .clone()
            .map(|login| ActivityDetail::User { login }),
        ActivityKind::NewMatch | ActivityKind::CiRecovered => None,
    };
    Some(ActivityRow {
        id: event.id,
        kind,
        detail,
        occurred_at: event.occurred_at,
        title: event.title.clone(),
        url: event.url.to_string(),
        repository: event.repository.clone(),
        number: event.number,
        comment_excerpt: event
            .comment_excerpt
            .clone()
            .filter(|excerpt| !excerpt.is_empty()),
        comment_author: event.comment_author.clone(),
    })
}

/// 同じ日のバケットの行を1つのグループにまとめる(グループは最初に現れた順)。
/// 行が発生日の降順に並ばない場合(時計の巻き戻りなど)でも、keyがグループ間で重複しない
fn group_by_day(
    entries: Vec<ActivityRow>,
    now: DateTime<Utc>,
    offset: FixedOffset,
) -> Vec<ActivityDayGroup> {
    let mut groups: Vec<ActivityDayGroup> = Vec::new();
    for entry in entries {
        let day = DayBucket::of(entry.occurred_at, now, offset);
        if let Some(group) = groups.iter_mut().find(|group| group.day == day) {
            group.entries.push(entry);
        } else {
            groups.push(ActivityDayGroup {
                key: day.key(),
                day,
                entries: vec![entry],
            });
        }
    }
    groups
}
