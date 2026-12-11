//! ダイアログ(`DialogView`)。クエリエディタ・チャンネルエディタ・設定ファイル読み込みの確認と失敗の通知

use serde::Serialize;
use ts_rs::TS;

use crate::dialog::{
    ChannelEditorSession, DeleteStage, Dialog, EditorMode, Notice, QueryEditorSession,
    SYMBOL_PALETTE,
};
use crate::hosts::GitHubHost;
use crate::ids::{ChannelId, HostId, QueryId};
use crate::query_form::{Involvement, Kind};
use crate::settings_file::SettingsFileError;

use super::ViewContext;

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
pub enum DialogView {
    QueryEditor(QueryEditorView),
    ChannelEditor(ChannelEditorView),
    ImportConfirm(ImportConfirmView),
    /// `NoticeView` も `type` で種類を表すため、中身はフィールドに入れる(同じキーが重ならないように)
    Notice {
        notice: NoticeView,
    },
}

// MARK: - クエリエディタ

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct QueryEditorView {
    #[ts(type = "string")]
    pub query_id: QueryId,
    pub name: String,
    /// 取得元ホストの選択肢。ホストがgithub.comだけなら選ぶ余地がないためnull
    pub hosts: Option<Vec<HostOption>>,
    /// 選択中のホスト(`HostOption::value`)。nullはgithub.com
    #[ts(type = "string | null")]
    pub host_id: Option<HostId>,
    pub channels: Vec<ChannelOption>,
    #[ts(type = "string")]
    pub channel_id: ChannelId,
    pub condition: ConditionView,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct HostOption {
    /// `EditQuery` の `host` に渡す値。github.comはnull(クエリの `hostID` の未設定)
    #[ts(type = "string | null")]
    pub value: Option<HostId>,
    pub hostname: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ChannelOption {
    #[ts(type = "string")]
    pub id: ChannelId,
    pub name: String,
}

/// 条件の編集欄。フォームか、検索式の直書きか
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
pub enum ConditionView {
    Form {
        kind: Kind,
        /// 対象。nullは指定なし
        involvement: Option<Involvement>,
        /// カンマ区切りの入力テキスト
        include_labels_text: String,
        exclude_labels_text: String,
        repo: String,
        /// フォームから組み立てた検索式(読み取り専用の成果物)
        search_query: String,
    },
    Raw {
        search_query: String,
        /// フォームへ切り替えようとして、検索式を解析できなかった
        form_unavailable_hint: bool,
    },
}

// MARK: - チャンネルエディタ

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ChannelEditorView {
    #[ts(type = "string")]
    pub channel_id: ChannelId,
    pub name: String,
    pub symbol: String,
    /// アイコンの選択肢(SF Symbolの名前)
    pub symbol_palette: Vec<String>,
    pub shows_in_menu_bar: bool,
    pub notify_on_new_match: bool,
    pub notify_on_ci_change: bool,
    pub notify_on_review_decision: bool,
    pub notify_on_new_comment: bool,
    /// このチャンネルに所属するクエリの数
    pub member_count: usize,
    pub delete: ChannelDeleteView,
}

/// 削除の段階。所属先のないクエリを作らないため、所属クエリがあるチャンネルは移動先を選ばないと削除できない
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
pub enum ChannelDeleteView {
    /// 所属クエリがない。2段階クリックで `DeleteChannel` を送る(0件のチャンネルも削除できる)
    Direct,
    /// 所属クエリがある。「削除...」で移動先の選択へ進む
    NeedsDestination {
        /// 移動先にできる他のチャンネルがあるか。なければ削除できない
        can_begin: bool,
    },
    ChoosingDestination {
        destinations: Vec<ChannelOption>,
        #[ts(type = "string | null")]
        selected: Option<ChannelId>,
        /// 移動先を選び終えている(「移動して削除」を押せる)
        can_confirm: bool,
    },
}

// MARK: - 設定ファイルの読み込みの確認・失敗の通知

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ImportConfirmView {
    /// ファイルのチャンネル数(現在のものを置き換える)
    pub channel_count: usize,
    pub query_count: usize,
    /// 追加される未登録のホスト名
    pub added_hostnames: Vec<String>,
}

/// 設定ファイルの書き出し・読み込みの失敗。文言はUIが決める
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
pub enum NoticeView {
    ExportFailed { error: SettingsFileError },
    FileWriteFailed { message: String },
    FileReadFailed { message: String },
    ImportInvalid { error: SettingsFileError },
}

impl From<&Notice> for NoticeView {
    fn from(notice: &Notice) -> Self {
        match notice.clone() {
            Notice::ExportFailed { error } => Self::ExportFailed { error },
            Notice::FileWriteFailed { message } => Self::FileWriteFailed { message },
            Notice::FileReadFailed { message } => Self::FileReadFailed { message },
            Notice::ImportInvalid { error } => Self::ImportInvalid { error },
        }
    }
}

impl DialogView {
    /// 開いているダイアログの対象が見つからない場合は `None`(ダイアログを出さない)
    pub(super) fn build(ctx: &ViewContext<'_>, dialog: &Dialog) -> Option<Self> {
        Some(match dialog {
            Dialog::QueryEditor(session) => Self::QueryEditor(query_editor(ctx, session)),
            Dialog::ChannelEditor(session) => Self::ChannelEditor(channel_editor(ctx, session)?),
            Dialog::ImportConfirm(imported) => Self::ImportConfirm(ImportConfirmView {
                channel_count: imported.channels.len(),
                query_count: imported.queries.len(),
                added_hostnames: imported
                    .added_hosts
                    .iter()
                    .map(|host| host.hostname.clone())
                    .collect(),
            }),
            Dialog::Notice(notice) => Self::Notice {
                notice: notice.into(),
            },
        })
    }
}

fn query_editor(ctx: &ViewContext<'_>, session: &QueryEditorSession) -> QueryEditorView {
    let query = &session.query;
    let hosts = &ctx.state.hosts;
    QueryEditorView {
        query_id: query.id,
        name: query.name.clone(),
        hosts: (hosts.len() > 1).then(|| {
            hosts
                .iter()
                .map(|host| HostOption {
                    value: (host.id != GitHubHost::DOT_COM_ID).then_some(host.id),
                    hostname: host.hostname.clone(),
                })
                .collect()
        }),
        host_id: query.host_id,
        channels: channel_options(ctx, None),
        channel_id: query.channel_id,
        condition: match session.mode {
            EditorMode::Form => ConditionView::Form {
                kind: session.form.kind,
                involvement: session.form.involvement,
                include_labels_text: session.include_labels_text.clone(),
                exclude_labels_text: session.exclude_labels_text.clone(),
                repo: session.form.repo.clone(),
                search_query: query.search_query.clone(),
            },
            EditorMode::Raw => ConditionView::Raw {
                search_query: query.search_query.clone(),
                form_unavailable_hint: session.shows_form_unavailable_hint,
            },
        },
    }
}

fn channel_options(ctx: &ViewContext<'_>, except: Option<ChannelId>) -> Vec<ChannelOption> {
    ctx.state
        .channels
        .iter()
        .filter(|channel| Some(channel.id) != except)
        .map(|channel| ChannelOption {
            id: channel.id,
            name: channel.name.clone(),
        })
        .collect()
}

fn channel_editor(
    ctx: &ViewContext<'_>,
    session: &ChannelEditorSession,
) -> Option<ChannelEditorView> {
    let channel = ctx
        .state
        .channels
        .iter()
        .find(|channel| channel.id == session.channel_id)?;
    let member_count = ctx
        .state
        .configs
        .iter()
        .filter(|config| config.channel_id == channel.id)
        .count();
    let destinations = channel_options(ctx, Some(channel.id));
    let delete = match session.delete {
        DeleteStage::ChoosingDestination { destination } => {
            ChannelDeleteView::ChoosingDestination {
                destinations,
                selected: destination,
                can_confirm: destination.is_some(),
            }
        }
        DeleteStage::Idle if member_count == 0 => ChannelDeleteView::Direct,
        DeleteStage::Idle => ChannelDeleteView::NeedsDestination {
            can_begin: !destinations.is_empty(),
        },
    };
    Some(ChannelEditorView {
        channel_id: channel.id,
        name: channel.name.clone(),
        symbol: channel.symbol_name.clone(),
        symbol_palette: SYMBOL_PALETTE
            .iter()
            .map(|symbol| (*symbol).to_owned())
            .collect(),
        shows_in_menu_bar: channel.shows_in_menu_bar,
        notify_on_new_match: channel.notify_on_new_match,
        notify_on_ci_change: channel.notify_on_ci_change,
        notify_on_review_decision: channel.notify_on_review_decision,
        notify_on_new_comment: channel.notify_on_new_comment,
        member_count,
        delete,
    })
}
