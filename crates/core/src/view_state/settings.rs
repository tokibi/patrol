//! 設定画面(`SettingsView`)。ログイン時の自動起動・ショートカット・APIホスト・設定ファイル

use serde::Serialize;
use ts_rs::TS;

use crate::hosts::GitHubHost;
use crate::ids::HostId;
use crate::locale::Language;
use crate::shortcut_keys;

use super::ViewContext;

/// ホストのポーリング間隔の選択肢(秒)
pub const POLL_INTERVAL_CHOICES: [f64; 3] = [30.0, 60.0, 300.0];

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct SettingsView {
    /// 設定画面で選んだ言語。`system` のときの実際の言語は `ViewState.locale`
    pub language: Language,
    pub launch_at_login: bool,
    /// グローバルショートカット。未設定ならnull
    pub shortcut: Option<ShortcutView>,
    /// ショートカット欄がキー入力を待っている
    pub recording_shortcut: bool,
    pub hosts: Vec<HostView>,
    /// ポーリング間隔の選択肢(秒)。文言はUIが決める
    pub poll_interval_choices: Vec<f64>,
    pub add_host: AddHostView,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ShortcutView {
    /// キートップ1つずつの表記。修飾キーの記号(⌃⌥⇧⌘の順)のあとにキー。例: `["⌥", "⌘", "P"]`
    pub keys: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct HostView {
    #[ts(type = "string")]
    pub id: HostId,
    pub hostname: String,
    /// github.com。「デフォルト」と表示し、削除できない
    pub is_default: bool,
    /// ポーリング間隔(秒)。選択肢にない値(設定ファイルから来たものなど)もそのまま出す
    pub poll_interval: f64,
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
pub enum AddHostView {
    /// 「ホストを追加」のボタンだけを出す
    Closed,
    Open {
        /// 入力中のテキスト
        text: String,
        /// 追加されるホスト名(スキームとパスを除いた小文字)。不正・重複ならnullで、追加ボタンは無効
        hostname: Option<String>,
    },
}

impl SettingsView {
    pub(super) fn build(
        ctx: &ViewContext<'_>,
        add_host: Option<&str>,
        recording_shortcut: bool,
    ) -> Self {
        let hosts = &ctx.state.hosts;
        Self {
            language: ctx.language,
            launch_at_login: ctx.shell_settings.launch_at_login,
            shortcut: ctx.shell_settings.shortcut.map(|shortcut| ShortcutView {
                keys: shortcut_keys::keys(shortcut),
            }),
            recording_shortcut,
            hosts: hosts
                .iter()
                .map(|host| HostView {
                    id: host.id,
                    hostname: host.hostname.clone(),
                    is_default: host.id == GitHubHost::DOT_COM_ID,
                    poll_interval: host.poll_interval,
                })
                .collect(),
            poll_interval_choices: POLL_INTERVAL_CHOICES.to_vec(),
            add_host: add_host.map_or(AddHostView::Closed, |text| AddHostView::Open {
                text: text.to_owned(),
                hostname: normalized_hostname(text, hosts),
            }),
        }
    }
}

/// スキーム・パス・空白を取り除いたホスト名。不正・重複は `None`。
/// 文字集合の検証は `GitHubHost::is_valid_hostname` に委ねる
pub fn normalized_hostname(input: &str, hosts: &[GitHubHost]) -> Option<String> {
    let mut name = input.trim().to_lowercase();
    if let Some((_, rest)) = name.split_once("://") {
        name = rest.to_owned();
    }
    let name = name.split('/').find(|part| !part.is_empty()).unwrap_or("");
    (GitHubHost::is_valid_hostname(name) && !hosts.iter().any(|host| host.hostname == name))
        .then(|| name.to_owned())
}
