use serde::Deserialize;
use ts_rs::TS;

use crate::dialog::QueryEdit;
use crate::ids::{ChannelId, HostId, QueryId, TimelineEventId};
use crate::layout::PaneHandle;
use crate::locale::Language;
use crate::panel_state::ActivityTab;
use crate::shell_settings::Shortcut;
use crate::shortcut_keys::ModifierKeys;
use crate::sidebar_tree::{QueryDropTarget, SidebarGroup};

/// ユーザーの操作すべて。UIはこれをコアに渡すだけで、結果の判断はコアが行う。
/// ダイアログの中の操作(`EditQuery` など)は、開いているダイアログに対するもので、
/// 該当するダイアログが開いていなければ何も起きない
#[derive(Debug, Clone, PartialEq, Deserialize, TS)]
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
    // MARK: サイドバー
    /// チャンネル行のクリック。存在しないidは先頭のチャンネルになる
    SelectChannel {
        #[ts(type = "string")]
        channel_id: ChannelId,
    },
    /// チャンネル行のシェブロン。配下のクエリ行を開閉する(保存する)
    ToggleSidebarGroup {
        group: SidebarGroup,
    },
    /// クエリ行のクリック。メイン画面に戻り、必要ならチャンネルを切り替え、フィードの該当グループへジャンプする
    JumpToQuery {
        #[ts(type = "string")]
        query_id: QueryId,
    },
    /// UIがジャンプのスクロールを終えた
    ClearJumpTarget,
    /// クエリ行のドラッグ。ドロップ先はUIが座標から決めて渡す
    MoveQuery {
        #[ts(type = "string")]
        query_id: QueryId,
        target: QueryDropTarget,
    },
    /// チャンネル行(グループ)のドラッグ。`after` は、ドロップ先グループの下半分にいる
    MoveChannel {
        #[ts(type = "string")]
        channel_id: ChannelId,
        target: SidebarGroup,
        after: bool,
    },
    /// 見出しの「+」。チャンネルを作成して設定ダイアログを開く。`name` は新しいチャンネルの名前(文言はUIが言語に合わせて決める)
    AddChannel {
        name: String,
    },
    /// チャンネル行の「+」。そのチャンネル所属でクエリを作成してエディタを開く
    AddQuery {
        #[ts(type = "string")]
        channel_id: ChannelId,
        /// 新しいクエリの名前(文言はUIが言語に合わせて決める)
        name: String,
    },
    /// 今すぐ同期する
    RefreshNow,
    /// アプリを終了する。パネルが前面のときの⌘Q(Swift版の `PanelView` の見えないボタン)
    Quit,

    // MARK: フィード
    /// クエリ見出しのクリック。クエリグループを開閉する(保存する)
    ToggleQueryCollapsed {
        #[ts(type = "string")]
        query_id: QueryId,
    },
    /// PR行のクリック。check一覧を開閉する(セッション内のみ)。`pr_id` は `PullRequestRow::id`
    ToggleChecks {
        pr_id: String,
    },

    // MARK: アクティビティ
    SetActivityTab {
        tab: ActivityTab,
    },
    /// 指定チャンネルの未読アクティビティを一括アーカイブする
    ArchiveTimeline {
        #[ts(type = "string")]
        channel_id: ChannelId,
    },
    /// 選択中チャンネルのアクティビティの1行をアーカイブする。`id` は行のID(`ActivityRow::id`)
    ArchiveTimelineEntry {
        #[ts(type = "string")]
        id: TimelineEventId,
    },
    /// アクティビティの開閉ボタン(保存する)
    ToggleActivity,

    // MARK: ペイン幅
    /// ペイン境界やウィンドウ端のドラッグ中。`dx` はドラッグ開始からの累積移動量(右が正)
    DragPane {
        handle: PaneHandle,
        dx: f64,
    },
    /// ドラッグの確定。ペイン幅を保存する
    EndPaneDrag,

    // MARK: ダイアログ
    OpenQueryEditor {
        #[ts(type = "string")]
        query_id: QueryId,
    },
    OpenChannelEditor {
        #[ts(type = "string")]
        channel_id: ChannelId,
    },
    /// ダイアログを閉じる(背景クリック・閉じるボタン・「完了」・キャンセル)。
    /// クエリエディタを閉じると、検索式の変更を反映するため取得をやり直す
    CloseDialog,
    EditQuery {
        edit: QueryEdit,
    },
    /// 開いているクエリエディタのクエリを削除して閉じる(2段階の確認はUI)
    DeleteQuery,
    EditChannel {
        edit: ChannelEdit,
    },
    /// チャンネル削除の1段階目。所属クエリの移動先を選ぶ段階へ進む
    BeginChannelDelete,
    /// 移動先の選択。`null` は「選択してください」
    ChooseDeleteDestination {
        #[ts(type = "string | null")]
        channel_id: Option<ChannelId>,
    },
    CancelChannelDelete,
    /// 開いているチャンネルエディタのチャンネルを削除して閉じる。
    /// 所属クエリがあるときは、選んだ移動先へ付け替えてから削除する(移動先がなければ何もしない)
    DeleteChannel,

    // MARK: 設定
    OpenSettings,
    CloseSettings,
    /// サイドバー下部の「設定」行。開いていれば閉じる
    ToggleSettings,
    SetLaunchAtLogin {
        enabled: bool,
    },
    /// シェルが、実際のログイン項目の状態を報告する(起動時と、`SetLaunchAtLogin` の失敗後)
    SyncLaunchAtLogin {
        enabled: bool,
    },
    /// 設定画面の言語の選択。保存し、シェルにネイティブのメニューの言語を変えさせる
    SetLanguage {
        language: Language,
    },
    SetShortcut {
        shortcut: Option<Shortcut>,
    },
    /// 「ホストを追加」。入力欄を開く
    /// ショートカット欄のクリック。キー入力の記録を始める
    StartRecordingShortcut,
    /// 記録をやめる(欄がフォーカスを失った)。いまの設定は変えない
    StopRecordingShortcut,
    /// 記録中に押されたキー。`code` は `KeyboardEvent.code`。コアが、登録するショートカット・取り消し(Esc)・
    /// 解除(Delete)・無視(修飾キーなしなど)のどれかを決める
    RecordShortcutKey {
        code: String,
        modifiers: ModifierKeys,
    },
    StartAddingHost,
    /// 入力欄のテキストの変更
    EditNewHostname {
        text: String,
    },
    CancelAddingHost,
    /// 入力欄のホスト名を追加する。不正・重複のときは何もしない
    AddHost,
    RemoveHost {
        #[ts(type = "string")]
        host_id: HostId,
    },
    SetHostPollInterval {
        #[ts(type = "string")]
        host_id: HostId,
        seconds: f64,
    },
    /// 「書き出す…」
    ExportSettings,
    /// 「読み込む…」
    ImportSettings,
    /// シェルが、選ばれた設定ファイルの内容を渡す。検証を通ると確認ダイアログが開く
    SettingsFileRead {
        text: String,
    },
    /// シェルが、ファイルの読み書きの失敗を報告する
    SettingsFileFailed {
        failure: FileFailure,
        message: String,
    },
    /// 確認ダイアログの「置き換える」
    ConfirmImport,
}

/// チャンネルエディタへの編集。値は保存先へ即時反映し、メニューバーとサイドバーにも反映する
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
pub enum ChannelEdit {
    Name {
        name: String,
    },
    /// アイコン。パレットにないシンボルは無視する
    Symbol {
        symbol: String,
    },
    ShowsInMenuBar {
        enabled: bool,
    },
    NotifyOnNewMatch {
        enabled: bool,
    },
    NotifyOnCiChange {
        enabled: bool,
    },
    NotifyOnReviewDecision {
        enabled: bool,
    },
    NotifyOnNewComment {
        enabled: bool,
    },
}

/// ファイルの読み書きのうち、失敗した方
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub enum FileFailure {
    Write,
    Read,
}
