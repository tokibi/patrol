//! The settings screen (`SettingsView`). Launch at login, the shortcut, API hosts and the settings file

use serde::Serialize;
use ts_rs::TS;

use crate::hosts::GitHubHost;
use crate::ids::HostId;
use crate::locale::Language;
use crate::shortcut_keys;

use super::ViewContext;

/// The choices for a host's polling interval (seconds)
pub const POLL_INTERVAL_CHOICES: [f64; 3] = [30.0, 60.0, 300.0];

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct SettingsView {
    /// The language chosen on the settings screen. When it is `system`, the actual language is `ViewState.locale`
    pub language: Language,
    pub launch_at_login: bool,
    /// The global shortcut. null if not set
    pub shortcut: Option<ShortcutView>,
    /// The shortcut field is waiting for a key press
    pub recording_shortcut: bool,
    pub hosts: Vec<HostView>,
    /// The choices for the polling interval (seconds). The UI decides the wording
    pub poll_interval_choices: Vec<f64>,
    pub add_host: AddHostView,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ShortcutView {
    /// The notation of each key cap. The key after the modifier symbols (in the order ⌃⌥⇧⌘). Example: `["⌥", "⌘", "P"]`
    pub keys: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct HostView {
    #[ts(type = "string")]
    pub id: HostId,
    pub hostname: String,
    /// github.com. Shown as "Default" and cannot be deleted
    pub is_default: bool,
    /// The polling interval (seconds). A value that is not among the choices (such as one from a settings file) is shown as it is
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
    /// Shows only the "Add Host" button
    Closed,
    Open {
        /// The text being typed
        text: String,
        /// The hostname to add (lowercase, without scheme and path). null if invalid or duplicate, and the add button is disabled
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

/// The hostname without scheme, path and whitespace. `None` if invalid or duplicate.
/// The check of the character set is left to `GitHubHost::is_valid_hostname`
pub fn normalized_hostname(input: &str, hosts: &[GitHubHost]) -> Option<String> {
    let mut name = input.trim().to_lowercase();
    if let Some((_, rest)) = name.split_once("://") {
        name = rest.to_owned();
    }
    let name = name.split('/').find(|part| !part.is_empty()).unwrap_or("");
    (GitHubHost::is_valid_hostname(name) && !hosts.iter().any(|host| host.hostname == name))
        .then(|| name.to_owned())
}
