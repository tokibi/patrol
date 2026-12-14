//! Settings operations (the Swift `SettingsView`)

use crate::action::FileFailure;
use crate::dialog::{Dialog, Notice};
use crate::hosts::GitHubHost;
use crate::ids::HostId;
use crate::locale::Language;
use crate::panel_state::{Screen, YamlDraft};
use crate::shell_settings::{Shortcut, WindowStyle};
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

    pub(super) fn set_window_style(&mut self, style: WindowStyle) -> Vec<Effect> {
        if self.shell_settings.window_style == style {
            return Vec::new();
        }
        self.shell_settings.set_window_style(style);
        vec![Effect::ApplyWindowStyle(style)]
    }

    pub(super) fn set_shortcut(&mut self, shortcut: Option<Shortcut>) -> Vec<Effect> {
        if self.shell_settings.shortcut == shortcut {
            return Vec::new();
        }
        self.shell_settings.set_shortcut(shortcut);
        vec![Effect::RegisterShortcut(shortcut)]
    }

    // MARK: - Shortcut recording

    /// Click on the recorder. While recording, the registration is removed so the pressed key does not toggle the panel
    /// (`Core::dispatch` tells the shell to do this when recording starts and ends)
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

    /// A key pressed while recording. A key that does not settle (no modifier key, a key not in the table) is ignored and recording continues
    pub(super) fn record_shortcut_key(&mut self, code: &str, modifiers: ModifierKeys) {
        if !self.panel.is_recording_shortcut() {
            return;
        }
        match shortcut_keys::record(code, modifiers) {
            Recorded::Rejected => {}
            // After Delete clears the value, KeyboardShortcuts also puts focus back on the field and continues recording
            // (`focus()` in `controlTextDidChange`). Only Esc cancels
            Recorded::Clear => self.shell_settings.set_shortcut(None),
            Recorded::Cancel => self.stop_recording_shortcut(),
            Recorded::Shortcut(shortcut) => {
                self.shell_settings.set_shortcut(Some(shortcut));
                self.stop_recording_shortcut();
            }
        }
    }

    // MARK: - Hosts

    /// A permanent input field makes its relation to the add button hard to notice, so "ホストを追加" opens the input field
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

    /// Adds the host name being entered. Does nothing if it is invalid or a duplicate (the state where the add button is disabled)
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

    /// Deletes a host other than github.com (queries that refer to it show an error)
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

    /// Changes the polling interval to the value of a choice. Does nothing for a value not in the choices or an unchanged value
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

    /// Saves the host change, applies it at once to the per-host display in the sidebar, and fetches again without waiting for the next tick
    fn save_hosts(&mut self, hosts: &[GitHubHost]) -> Vec<Effect> {
        self.host_store.save(hosts);
        self.state.hosts = self.host_store.load();
        vec![Effect::RefreshNow]
    }

    // MARK: - Settings file

    pub(super) fn export_settings(&mut self) -> Vec<Effect> {
        match self.state.settings_yaml() {
            Ok(text) => vec![Effect::ExportSettings { text }],
            Err(error) => {
                self.show_notice(Notice::ExportFailed { error });
                Vec::new()
            }
        }
    }

    pub(super) fn apply_settings_file(&mut self, text: String) {
        self.panel.open_settings();
        if let Screen::Settings { yaml_draft, .. } = &mut self.panel.screen {
            *yaml_draft = Some(YamlDraft { text, error: None });
        }
        self.apply_settings_yaml();
    }

    pub(super) fn edit_settings_yaml(&mut self, text: String) {
        let is_current = self
            .state
            .settings_yaml()
            .is_ok_and(|current| current == text);
        if let Screen::Settings { yaml_draft, .. } = &mut self.panel.screen {
            *yaml_draft = (!is_current).then_some(YamlDraft { text, error: None });
        }
    }

    pub(super) fn clear_yaml_draft(&mut self) {
        if let Screen::Settings { yaml_draft, .. } = &mut self.panel.screen {
            *yaml_draft = None;
        }
    }

    pub(super) fn apply_settings_yaml(&mut self) {
        let Screen::Settings {
            yaml_draft: Some(draft),
            ..
        } = &self.panel.screen
        else {
            return;
        };
        let text = draft.text.clone();
        match self.decode_settings_file(&text) {
            Ok(imported) => self.panel.dialog = Some(Dialog::ImportConfirm(imported)),
            Err(error) => {
                if let Screen::Settings {
                    yaml_draft: Some(draft),
                    ..
                } = &mut self.panel.screen
                {
                    draft.error = Some(error);
                }
            }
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
        let effects = self.apply_imported_settings(&imported);
        self.clear_yaml_draft();
        effects
    }

    fn show_notice(&mut self, notice: Notice) {
        self.panel.dialog = Some(Dialog::Notice(notice));
    }
}
