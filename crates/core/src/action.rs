use serde::Deserialize;
use ts_rs::TS;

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
    SelectChannel { channel_id: String },
}
