use serde::Serialize;
use ts_rs::TS;

/// UIが描画するすべて。ステップ1では往復の確認用の最小限のプレースホルダー。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ViewState {
    pub channels: Vec<ChannelView>,
    pub selected_channel_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ChannelView {
    pub id: String,
    pub name: String,
    pub symbol: String,
    pub count: u32,
}
