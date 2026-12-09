use chrono::{DateTime, Utc};
use serde::Serialize;
use ts_rs::TS;

use crate::app_state::AppStatus;
use crate::ids::ChannelId;

/// UIが描画するすべて。パネルの本来の状態はステップ6で足す。今はサイドバーの最小限だけを持つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ViewState {
    pub channels: Vec<ChannelView>,
    pub status: StatusView,
    /// 最後に取得へ成功した時刻。まだ成功していなければnull
    #[ts(type = "string | null")]
    pub last_updated: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ChannelView {
    #[ts(type = "string")]
    pub id: ChannelId,
    pub name: String,
    /// SF Symbolの名前
    pub symbol: String,
    /// 所属クエリ横断のユニークなアイテム数
    pub count: usize,
    pub selected: bool,
}

/// 取得状態の種類。文言はUIが決める
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(
    export,
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum StatusView {
    SettingUp,
    Ok,
    NetworkError,
    AuthError,
    RateLimited {
        /// 再開の見込み時刻。不明ならnull
        #[ts(type = "string | null")]
        until: Option<DateTime<Utc>>,
    },
}

impl From<&AppStatus> for StatusView {
    fn from(status: &AppStatus) -> Self {
        match status {
            AppStatus::SettingUp => Self::SettingUp,
            AppStatus::Ok => Self::Ok,
            AppStatus::NetworkError => Self::NetworkError,
            AppStatus::AuthError => Self::AuthError,
            AppStatus::RateLimited { until } => Self::RateLimited { until: *until },
        }
    }
}
