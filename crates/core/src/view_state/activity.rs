//! The activity (`ActivityView`). The event history of the selected channel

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
    /// The number of unread rows (after folding simultaneous detections)
    pub unread_count: usize,
    pub archived_count: usize,
    /// Whether archiving is possible (on the unread tab, when there is something unread). Used for both the bulk button and the per-row button.
    /// Showing the button (on hover) is up to the UI
    pub can_archive: bool,
    /// The rows of the selected tab, grouped by day of occurrence (newest first). Empty means "none"
    pub groups: Vec<ActivityDayGroup>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ActivityDayGroup {
    /// The identifier of a date group (for React's key)
    pub key: String,
    pub day: DayBucket,
    pub entries: Vec<ActivityRow>,
}

/// A bucket for the day of occurrence. Decided by the calendar day in the local time zone. The UI formats the heading text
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
    /// The last 6 days (excluding today and yesterday) are shown by weekday
    Weekday {
        weekday: Weekday,
    },
    /// Before that, the month and day. The year is shown only when it crosses a year boundary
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
    /// Decides in the order of today, yesterday, weekday for the last 6 days, then month and day (a future date becomes a weekday)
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

    /// A key that merges days with the same heading into the same bucket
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
    /// A supplement beside the kind label (who, and how many)
    pub detail: Option<ActivityDetail>,
    #[ts(type = "string")]
    pub occurred_at: DateTime<Utc>,
    pub title: String,
    pub url: String,
    /// "owner/name"
    pub repository: String,
    pub number: Option<i64>,
    /// A comment excerpt (only when it is not empty)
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
    /// The reviewer who approved or requested changes, and the comment author
    User { login: String },
    /// The number of failed checks for a CI failure
    FailedChecks { count: i64 },
}

impl ActivityKind {
    /// A retired event from a notification (`Notification`) is not shown, because it is discarded on load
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

/// The activity rows of the selected channel (either unread or archived).
/// Whether or not the activity is shown, the header's unread count is also counted from the same rows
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

/// Merges the rows of the same day's bucket into one group (groups are in order of first appearance).
/// Even when the rows are not in descending order of day (for example, when the clock goes back), keys do not repeat across groups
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
