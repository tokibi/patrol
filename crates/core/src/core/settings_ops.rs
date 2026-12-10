//! 設定画面の操作(Swift版 `SettingsView`)

use crate::action::FileFailure;
use crate::dialog::{Dialog, Notice};
use crate::hosts::GitHubHost;
use crate::ids::HostId;
use crate::locale::Language;
use crate::panel_state::Screen;
use crate::shell_settings::Shortcut;
use crate::shortcut_keys::{self, ModifierKeys, Recorded};
use crate::view_state::{normalized_hostname, POLL_INTERVAL_CHOICES};
use crate::Effect;

use super::Core;

impl Core {
    pub(super) fn set_launch_at_login(&mut self, enabled: bool) -> Vec<Effect> {
        if self.shell_settings.launch_at_login == enabled {
            return Vec::new();
        }
        self.shell_settings.set_launch_at_login(enabled);
        vec![Effect::SetLaunchAtLogin(enabled)]
    }

    pub(super) fn set_language(&mut self, language: Language) -> Vec<Effect> {
        self.language = language;
        self.language_store.save(language);
        vec![Effect::ApplyLocale(self.locale())]
    }

    pub(super) fn set_shortcut(&mut self, shortcut: Option<Shortcut>) -> Vec<Effect> {
        if self.shell_settings.shortcut == shortcut {
            return Vec::new();
        }
        self.shell_settings.set_shortcut(shortcut);
        vec![Effect::RegisterShortcut(shortcut)]
    }

    // MARK: - ショートカットの記録

    /// レコーダーのクリック。記録中は、押したキーがパネルを開閉しないよう、登録を外す
    /// (`Core::dispatch` が、記録の開始と終了に合わせてシェルに登録を指示する)
    pub(super) fn start_recording_shortcut(&mut self) {
        if let Screen::Settings {
            recording_shortcut, ..
        } = &mut self.panel.screen
        {
            *recording_shortcut = true;
        }
    }

    pub(super) fn stop_recording_shortcut(&mut self) {
        if let Screen::Settings {
            recording_shortcut, ..
        } = &mut self.panel.screen
        {
            *recording_shortcut = false;
        }
    }

    /// 記録中に押されたキー。決まらないキー(修飾キーなし、表にないキー)は無視して、記録を続ける
    pub(super) fn record_shortcut_key(&mut self, code: &str, modifiers: ModifierKeys) {
        if !self.panel.is_recording_shortcut() {
            return;
        }
        match shortcut_keys::record(code, modifiers) {
            Recorded::Rejected => {}
            // KeyboardShortcutsは、Deleteで値を消した後も欄にフォーカスを戻し、記録を続ける
            // (`controlTextDidChange` の `focus()`)。取り消すのはEscだけ
            Recorded::Clear => self.shell_settings.set_shortcut(None),
            Recorded::Cancel => self.stop_recording_shortcut(),
            Recorded::Shortcut(shortcut) => {
                self.shell_settings.set_shortcut(Some(shortcut));
                self.stop_recording_shortcut();
            }
        }
    }

    // MARK: - ホスト

    /// 入力欄を常設すると追加ボタンとの関係に気づきにくいため、「ホストを追加」で入力欄を開く
    pub(super) fn start_adding_host(&mut self) {
        if let Screen::Settings { add_host, .. } = &mut self.panel.screen {
            add_host.get_or_insert_with(String::new);
        }
    }

    pub(super) fn edit_new_hostname(&mut self, text: String) {
        if let Screen::Settings {
            add_host: Some(current),
            ..
        } = &mut self.panel.screen
        {
            *current = text;
        }
    }

    pub(super) fn cancel_adding_host(&mut self) {
        if let Screen::Settings { add_host, .. } = &mut self.panel.screen {
            *add_host = None;
        }
    }

    /// 入力中のホスト名を追加する。不正・重複(追加ボタンが無効の状態)のときは何もしない
    pub(super) fn add_host(&mut self) -> Vec<Effect> {
        let Screen::Settings {
            add_host: Some(text),
            ..
        } = &self.panel.screen
        else {
            return Vec::new();
        };
        let Some(hostname) = normalized_hostname(text, &self.state.hosts) else {
            return Vec::new();
        };
        let mut hosts = self.host_store.load();
        hosts.push(GitHubHost::new(HostId::from(self.ids.new_uuid()), hostname));
        if let Screen::Settings { add_host, .. } = &mut self.panel.screen {
            *add_host = None;
        }
        self.save_hosts(&hosts)
    }

    /// github.com以外のホストを削除する(参照中のクエリはエラー表示になる)
    pub(super) fn remove_host(&mut self, host_id: HostId) -> Vec<Effect> {
        if host_id == GitHubHost::DOT_COM_ID {
            return Vec::new();
        }
        let mut hosts = self.host_store.load();
        let before = hosts.len();
        hosts.retain(|host| host.id != host_id);
        if hosts.len() == before {
            return Vec::new();
        }
        self.save_hosts(&hosts)
    }

    /// ポーリング間隔を選択肢の値に変える。選択肢にない値や、変わらない値は何もしない
    pub(super) fn set_host_poll_interval(&mut self, host_id: HostId, seconds: f64) -> Vec<Effect> {
        if !POLL_INTERVAL_CHOICES.contains(&seconds) {
            return Vec::new();
        }
        let mut hosts = self.host_store.load();
        let Some(host) = hosts.iter_mut().find(|host| host.id == host_id) else {
            return Vec::new();
        };
        if host.poll_interval == seconds {
            return Vec::new();
        }
        host.poll_interval = seconds;
        self.save_hosts(&hosts)
    }

    /// ホストの変更を保存し、サイドバーのホスト別表示へ即反映して、次のtickを待たずに取得し直す
    fn save_hosts(&mut self, hosts: &[GitHubHost]) -> Vec<Effect> {
        self.host_store.save(hosts);
        self.state.hosts = self.host_store.load();
        vec![Effect::RefreshNow]
    }

    // MARK: - 設定ファイル

    pub(super) fn export_settings(&mut self) -> Vec<Effect> {
        match self.export_settings_file() {
            Ok(text) => vec![Effect::ExportSettings { text }],
            Err(error) => {
                self.show_notice(Notice::ExportFailed { error });
                Vec::new()
            }
        }
    }

    /// 読み込んだ内容を検証し、通れば確認ダイアログを開く。確定するまで何も保存しない
    pub(super) fn settings_file_read(&mut self, text: &str) {
        match self.decode_settings_file(text) {
            Ok(imported) => self.panel.dialog = Some(Dialog::ImportConfirm(imported)),
            Err(error) => self.show_notice(Notice::ImportInvalid { error }),
        }
    }

    pub(super) fn settings_file_failed(&mut self, failure: FileFailure, message: String) {
        self.show_notice(match failure {
            FileFailure::Write => Notice::FileWriteFailed { message },
            FileFailure::Read => Notice::FileReadFailed { message },
        });
    }

    pub(super) fn confirm_import(&mut self) -> Vec<Effect> {
        let Some(Dialog::ImportConfirm(imported)) = self.panel.dialog.take() else {
            return Vec::new();
        };
        self.apply_imported_settings(&imported)
    }

    fn show_notice(&mut self, notice: Notice) {
        self.panel.dialog = Some(Dialog::Notice(notice));
    }
}
