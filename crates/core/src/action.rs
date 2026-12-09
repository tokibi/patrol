use serde::Deserialize;
use ts_rs::TS;

use crate::ids::ChannelId;

/// ユーザーの操作すべて。UIはこれをコアに渡すだけで、結果の判断はコアが行う。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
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
pub enum Action {
    /// サイドバーでチャンネルを選ぶ。存在しないidは先頭のチャンネルになる
    SelectChannel {
        #[ts(type = "string")]
        channel_id: ChannelId,
    },
    /// 今すぐ同期する。実行はシェルが担う(`Effects::refresh_now`)
    RefreshNow,
    /// 指定チャンネルの未読アクティビティを一括アーカイブする
    ArchiveTimeline {
        #[ts(type = "string")]
        channel_id: ChannelId,
    },
}
