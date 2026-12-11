//! 操作の結果としてシェルが実行する処理。
//!
//! コアは判断だけを行い、OSに触れる処理(ポーリングの起動、ログイン項目、ショートカットの登録、
//! ファイルダイアログ)はシェルが担う。`Core::dispatch` などが、実行する順に並べて返す。

use crate::locale::Locale;
use crate::shell_settings::Shortcut;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// `PollingService::invalidate_schedule` を呼んでから、待機中のsleepを中断して次のtickを即座に実行する。
    /// ホスト別スケジュールを無効化するのは、期限前のホストも取得し直すため
    RefreshNow,
    /// ログイン時の自動起動を登録・解除する。失敗したときは、シェルが実際の状態を
    /// `Action::SyncLaunchAtLogin` で報告し、表示を戻す
    SetLaunchAtLogin(bool),
    /// グローバルショートカットを登録する。`None` は解除
    RegisterShortcut(Option<Shortcut>),
    /// 設定ファイルの内容を、保存ダイアログで選んだ場所へ書き出す。
    /// 書き込みに失敗したら `Action::SettingsFileFailed` で報告する
    ExportSettings { text: String },
    /// 読み込む設定ファイルを開くダイアログで選ばせ、内容を `Action::SettingsFileRead` で渡す。
    /// 読めなければ `Action::SettingsFileFailed` で報告する。選ばずに閉じたら何も渡さない
    ImportSettingsRequested,
    /// 言語が変わった。シェルが、ネイティブのメニューの表示を新しい言語にする
    ApplyLocale(Locale),
    /// アプリを終了する
    Quit,
}
