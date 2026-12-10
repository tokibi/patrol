//! パネル内モーダルダイアログ(Swift版 `PanelView` の `editingQueryID` / `editingChannelID` と、
//! `SettingsView` のアラート)。同時に開くダイアログは1つで、種類ごとの状態を判別可能な和で持つ。
//!
//! クエリエディタは、開いた時点のクエリの作業コピーとフォームの状態を持ち、編集のたびに保存先へ書く
//! (Swift版の `InlineQueryEditor` と `QueryEditorView` の `@State` に当たる)。

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::{ChannelId, HostId};
use crate::queries::QueryConfig;
use crate::query_form::{Involvement, Kind, QueryForm};
use crate::settings_file::ImportedSettings;

#[derive(Debug, Clone, PartialEq)]
pub enum Dialog {
    QueryEditor(QueryEditorSession),
    ChannelEditor(ChannelEditorSession),
    /// 設定ファイルの読み込みの確認(Swift版は `NSAlert`)。確定するまで何も保存しない
    ImportConfirm(ImportedSettings),
    /// 設定ファイルの書き出し・読み込みの失敗の通知(Swift版は `NSAlert`)
    Notice(Notice),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub kind: NoticeKind,
    /// エラーの説明(行番号つきの検証エラーなど)。文言のうち固定の部分はUIが持つ
    pub message: String,
}

/// 失敗の種類。見出しの文言はUIが決める
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub enum NoticeKind {
    /// 現在の設定をYAMLにできなかった
    ExportFailed,
    /// 書き出したYAMLをファイルに保存できなかった
    FileWriteFailed,
    /// 選んだファイルを読めなかった
    FileReadFailed,
    /// ファイルの内容が設定ファイルとして不正だった
    ImportInvalid,
}

// MARK: - チャンネルエディタ

/// チャンネルのアイコンに選べるSF Symbol(メニューバーでも判別しやすい、塗りの少ない図像)
pub const SYMBOL_PALETTE: [&str; 32] = [
    "tray.full",
    "eye",
    "paperplane",
    "smallcircle.filled.circle",
    "checkmark.circle",
    "exclamationmark.circle",
    "flag",
    "star",
    "tag",
    "bookmark",
    "bolt",
    "flame",
    "person.2",
    "bubble.left",
    "shippingbox",
    "hammer",
    "ladybug",
    "curlybraces",
    "terminal",
    "wrench.adjustable",
    "arrow.triangle.branch",
    "clock",
    "calendar",
    "folder",
    "doc.text",
    "envelope",
    "lock",
    "key",
    "server.rack",
    "cpu",
    "leaf",
    "sparkles",
];

/// チャンネル設定ダイアログ。名前やトグルの値は保存先(`AppState::channels`)が持ち、ここには削除の段階だけを置く
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelEditorSession {
    pub channel_id: ChannelId,
    pub delete: DeleteStage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteStage {
    Idle,
    /// 所属クエリの移動先を選んでいる(削除の1段階目)
    ChoosingDestination {
        destination: Option<ChannelId>,
    },
}

// MARK: - クエリエディタ

/// 条件の編集モード。フォームか、検索式の直書き(詳細)か
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub enum EditorMode {
    Form,
    Raw,
}

/// クエリエディタへの編集。値は保存先へ即時反映する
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
pub enum QueryEdit {
    Name {
        name: String,
    },
    /// 取得元ホスト。`null` はgithub.com(Swift版は `hostID` の未設定で表す)
    Host {
        #[ts(type = "string | null")]
        host_id: Option<HostId>,
    },
    Channel {
        #[ts(type = "string")]
        channel_id: ChannelId,
    },
    /// フォームモードの種別
    Kind {
        kind: Kind,
    },
    /// フォームモードの対象。`null` は指定なし
    Involvement {
        involvement: Option<Involvement>,
    },
    /// フォームモードのラベル(カンマ区切りの入力テキストそのまま)
    IncludeLabels {
        text: String,
    },
    ExcludeLabels {
        text: String,
    },
    /// フォームモードのリポジトリ
    Repo {
        repo: String,
    },
    /// 詳細モードの検索式
    SearchQuery {
        text: String,
    },
    /// 条件の編集モードの切り替え。詳細からフォームへは、検索式を解析できる場合だけ切り替わる
    Mode {
        mode: EditorMode,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct QueryEditorSession {
    /// 編集中のクエリの作業コピー(保存先と同じ内容)
    pub query: QueryConfig,
    pub mode: EditorMode,
    pub form: QueryForm,
    pub include_labels_text: String,
    pub exclude_labels_text: String,
    /// フォームに切り替えようとして、検索式を解析できなかった
    pub shows_form_unavailable_hint: bool,
}

impl QueryEditorSession {
    /// ダイアログを開く。検索式を解析できればフォームモード、できなければ詳細モードで始める
    pub fn open(query: QueryConfig) -> Self {
        let mut session = Self {
            query,
            mode: EditorMode::Form,
            form: QueryForm::default(),
            include_labels_text: String::new(),
            exclude_labels_text: String::new(),
            shows_form_unavailable_hint: false,
        };
        session.load_form_from_query();
        session
    }

    /// 編集を適用する。フォームモードでの変更は、検索式を組み立て直して作業コピーへ反映する
    pub fn apply(&mut self, edit: QueryEdit) {
        match edit {
            QueryEdit::Name { name } => self.query.name = name,
            QueryEdit::Host { host_id } => self.query.host_id = host_id,
            QueryEdit::Channel { channel_id } => self.query.channel_id = channel_id,
            QueryEdit::Kind { kind } => self.edit_form(|session| session.form.kind = kind),
            QueryEdit::Involvement { involvement } => {
                self.edit_form(|session| session.form.involvement = involvement);
            }
            QueryEdit::IncludeLabels { text } => self.edit_form(|session| {
                session.form.include_labels = parse_labels(&text);
                session.include_labels_text = text;
            }),
            QueryEdit::ExcludeLabels { text } => self.edit_form(|session| {
                session.form.exclude_labels = parse_labels(&text);
                session.exclude_labels_text = text;
            }),
            QueryEdit::Repo { repo } => self.edit_form(|session| session.form.repo = repo),
            QueryEdit::SearchQuery { text } => {
                // 検索式は1行。改行はフォームの解析(空白区切り)とYAMLの書き出しを壊すので、空白にする
                let text = text.replace(['\r', '\n'], " ");
                if self.mode == EditorMode::Raw && self.query.search_query != text {
                    self.query.search_query = text;
                    self.shows_form_unavailable_hint = false;
                }
            }
            QueryEdit::Mode { mode } => self.switch_mode(mode),
        }
    }

    /// フォームの項目を編集する。フォームを表示していないモードでは何もしない
    fn edit_form(&mut self, edit: impl FnOnce(&mut Self)) {
        if self.mode != EditorMode::Form {
            return;
        }
        let previous = self.form.clone();
        edit(self);
        self.rebuild_if_form_changed(&previous);
    }

    /// フォームが変わったら、検索式を組み立て直す(Swift版の `onChange(of: form)`)
    fn rebuild_if_form_changed(&mut self, previous: &QueryForm) {
        if self.mode == EditorMode::Form && self.form != *previous {
            self.query.search_query = self.form.build_query();
        }
    }

    fn switch_mode(&mut self, mode: EditorMode) {
        if mode == self.mode {
            return;
        }
        match mode {
            EditorMode::Raw => self.mode = EditorMode::Raw,
            EditorMode::Form => {
                // 詳細→フォーム: 解析できない検索式はフォームで表現できないため、詳細に留める
                if QueryForm::parsing(&self.query.search_query).is_some() {
                    self.load_form_from_query();
                    self.shows_form_unavailable_hint = false;
                } else {
                    self.shows_form_unavailable_hint = true;
                }
            }
        }
    }

    /// 検索式をフォームに読み込む(Swift版の `loadFormFromQuery`)。
    /// 読み込んだフォームが直前のフォームと違うと、`onChange(of: form)` が検索式を組み立て直すため、
    /// 解析結果が既定のフォームと違う検索式は、開いた時点で正規形に書き換わる。
    /// ラベルの入力テキストは、変わったときだけ `onChange` がフォームへ反映し直す
    fn load_form_from_query(&mut self) {
        let Some(parsed) = QueryForm::parsing(&self.query.search_query) else {
            self.mode = EditorMode::Raw;
            return;
        };
        let previous = self.form.clone();
        let previous_include = self.include_labels_text.clone();
        let previous_exclude = self.exclude_labels_text.clone();
        self.include_labels_text = parsed.include_labels.join(", ");
        self.exclude_labels_text = parsed.exclude_labels.join(", ");
        self.form = parsed;
        self.mode = EditorMode::Form;
        self.rebuild_if_form_changed(&previous);

        let before_sync = self.form.clone();
        if self.include_labels_text != previous_include {
            self.form.include_labels = parse_labels(&self.include_labels_text);
        }
        if self.exclude_labels_text != previous_exclude {
            self.form.exclude_labels = parse_labels(&self.exclude_labels_text);
        }
        self.rebuild_if_form_changed(&before_sync);
    }
}

/// カンマ区切りのラベルを分ける。空の要素は捨て、前後の空白(スペース・タブ)を削る
pub fn parse_labels(text: &str) -> Vec<String> {
    text.split(',')
        .map(|label| label.trim_matches(is_inline_whitespace).to_owned())
        .filter(|label| !label.is_empty())
        .collect()
}

/// Foundationの `CharacterSet.whitespaces`(スペース類とタブ。改行は含まない)
fn is_inline_whitespace(c: char) -> bool {
    matches!(
        c,
        '\t' | ' ' | '\u{00A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}' | '\u{202F}' | '\u{205F}' | '\u{3000}'
    )
}

#[cfg(test)]
mod tests;
