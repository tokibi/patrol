//! The core itself (the part of the Swift `App/AppController.swift` that makes decisions).
//!
//! The Swift controller wired up the Core modules and ran the polling loop. Here
//! the loop itself (waiting, cancelling, tasks) stays in the shell, and the core handles only the decisions before and after a tick, and user operations.
//! It does not include migration (`migrateLegacy*`), because the Rust version assumes it imports data the Swift version has already migrated.
//!
//! The shell runs the loop in this order. The core holds no lock across an `await` (`Core` stays synchronous).
//! 1. Takes the lock and calls `begin_tick`
//! 2. Runs `PollingService::tick` outside the lock
//! 3. Takes the lock and calls `finish_tick`, then delivers the returned notifications
//! 4. Waits, cancellably, for the time of `PollingService::next_tick_delay`

use std::collections::HashSet;
use std::sync::Arc;

use chrono::{DateTime, FixedOffset, Offset, Utc};

use crate::app_state::{AppState, AppStatus};
use crate::auth::{CommandRunner, HostTokenSource, TokenProvider};
use crate::channels::ChannelConfigStore;
use crate::github::client::GitHubClient;
use crate::github::transport::HttpTransport;
use crate::hosts::{GitHubHost, HostStore};
use crate::ids::{ChannelId, IdGenerator, TimelineEventId};
use crate::kv_store::KeyValueStore;
use crate::locale::{InitialNames, Language, LanguageStore, Locale};
use crate::notifier::{self, NotificationContent};
use crate::panel_state::PanelState;
use crate::polling::{Clock, PollingService, SnapshotStore, TickError, TickOutcome};
use crate::queries::{QueryConfig, QueryConfigStore};
use crate::settings_file::{self, ImportedSettings, SettingsFileError};
use crate::shell_settings::{ShellSettings, WindowStyle};
use crate::timeline::{TimelineEvent, TimelineStore};
use crate::view_state::ViewContext;
use crate::{Action, Effect, ViewState};

mod dialog_ops;
mod settings_ops;
mod sidebar_ops;

/// The local UTC offset of a time (used to decide the calendar-day groups of the activity).
/// The core does not read the time zone itself, so the shell passes it
pub type LocalOffset = Box<dyn Fn(DateTime<Utc>) -> FixedOffset + Send + Sync>;

/// What to fetch on the next tick. Returns the value read again from the store every tick
#[derive(Debug, Clone, PartialEq)]
pub struct TickInput {
    pub configs: Vec<QueryConfig>,
    pub hosts: Vec<GitHubHost>,
}

/// What to draw in the menu bar. The shell does the drawing (making images, click areas).
/// The shell also decides the fallback icon (the logo) for when there are no segments
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuBarState {
    /// The channels whose display is ON, in order
    pub segments: Vec<MenuBarSegment>,
}

/// One segment of the menu bar (icon + count). The count is shown even when it is 0
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuBarSegment {
    /// Used to map a clicked segment to a channel selection
    pub channel_id: ChannelId,
    /// The name of the SF Symbol
    pub symbol: String,
    pub count: usize,
}

/// The core itself. Manages state, receives an `Action` to update it, and returns a `ViewState`.
pub struct Core {
    state: AppState,
    query_store: QueryConfigStore,
    channel_store: ChannelConfigStore,
    host_store: HostStore,
    timeline_store: TimelineStore,
    snapshot_store: SnapshotStore,
    panel: PanelState,
    shell_settings: ShellSettings,
    language_store: LanguageStore,
    language: Language,
    system_locale: Locale,
    initial_names: fn(Locale) -> InitialNames,
    clock: Clock,
    local_offset: LocalOffset,
    ids: Box<dyn IdGenerator + Send + Sync>,
}

impl Core {
    /// Also does the startup load. So that the screen is not empty until the first tick completes,
    /// it shows the fetch result of the previous tick at once. To avoid notifying all changes made during downtime at restart,
    /// it does not pass that result to diff detection (`PollingService` starts with no previous result, and the first tick emits no events).
    /// `system_locale` is the language chosen from the OS preferred language, used when the setting is `Language::System`.
    /// `initial_names` returns, in the language the core decided, the names used when a channel and a query are first created
    pub fn new(
        store: Arc<dyn KeyValueStore>,
        clock: Clock,
        ids: Box<dyn IdGenerator + Send + Sync>,
        system_locale: Locale,
        initial_names: fn(Locale) -> InitialNames,
    ) -> Self {
        let language_store = LanguageStore::new(Arc::clone(&store));
        let language = language_store.load();
        let mut core = Self {
            state: AppState::new(Arc::clone(&store)),
            query_store: QueryConfigStore::new(Arc::clone(&store)),
            channel_store: ChannelConfigStore::new(Arc::clone(&store)),
            host_store: HostStore::new(Arc::clone(&store)),
            timeline_store: TimelineStore::new(Arc::clone(&store)),
            snapshot_store: SnapshotStore::new(Arc::clone(&store)),
            panel: PanelState::new(Arc::clone(&store)),
            shell_settings: ShellSettings::new(store),
            language_store,
            language,
            system_locale,
            initial_names,
            clock,
            local_offset: Box::new(|_| Utc.fix()),
            ids,
        };
        // The Swift version does not read query definitions until the first tick, but the counts need them, so this reads them too
        core.reload_definitions();
        core.state.timeline_events = core.timeline_store.load();
        core.state.snapshot = core.snapshot_store.load();
        core
    }

    /// Replaces the source of the local UTC offset (UTC by default)
    #[must_use]
    pub fn with_local_offset(mut self, local_offset: LocalOffset) -> Self {
        self.local_offset = local_offset;
        self
    }

    /// The language of the screen, notifications and initial data. The stored choice, resolved against the OS language
    pub fn locale(&self) -> Locale {
        self.language.resolve(self.system_locale)
    }

    fn initial_names(&self) -> InitialNames {
        (self.initial_names)(self.locale())
    }

    /// Work the shell runs at startup.
    /// The OS holds the login item state, so the shell reports it with `Action::SyncLaunchAtLogin`
    pub fn startup_effects(&self) -> Vec<Effect> {
        std::iter::once(Effect::ApplyWindowStyle(self.shell_settings.window_style))
            .chain(
                self.shell_settings
                    .shortcut
                    .map(|shortcut| Effect::RegisterShortcut(Some(shortcut))),
            )
            .collect()
    }

    /// Handles an operation and returns the work the shell runs.
    /// While a shortcut is being recorded, the registration is removed so the pressed key does not toggle the panel, and restored when recording ends.
    /// Recording also ends when the user leaves the settings, so the core gives instructions in one go from the difference of the flag before and after the operation
    pub fn dispatch(&mut self, action: Action) -> Vec<Effect> {
        let was_recording = self.panel.is_recording_shortcut();
        let mut effects = self.apply(action);
        let is_recording = self.panel.is_recording_shortcut();
        if is_recording != was_recording {
            effects.push(Effect::RegisterShortcut(
                (!is_recording)
                    .then_some(self.shell_settings.shortcut)
                    .flatten(),
            ));
        }
        effects
    }

    fn apply(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::SelectChannel { channel_id } => self.select_channel(channel_id),
            Action::ToggleChannel { channel_id } => self.toggle_channel(channel_id),
            Action::ToggleSidebarGroup { group } => self.panel.toggle_group_collapsed(group),
            Action::JumpToQuery { query_id } => self.jump_to_query(query_id),
            Action::ClearJumpTarget => self.panel.jump_target = None,
            Action::MoveQuery { query_id, target } => self.move_query(query_id, target),
            Action::MoveChannel {
                channel_id,
                target,
                after,
            } => self.move_channel(channel_id, target, after),
            Action::AddChannel { name } => self.add_channel(name),
            Action::AddQuery { channel_id, name } => self.add_query(channel_id, name),
            Action::RefreshNow => return vec![Effect::RefreshNow],
            Action::Quit => return vec![Effect::Quit],
            Action::Dismiss => {
                return match self.shell_settings.window_style {
                    WindowStyle::Floating => vec![Effect::HidePanel],
                    WindowStyle::Standard => Vec::new(),
                };
            }
            Action::ToggleQueryCollapsed { query_id } => {
                self.state.toggle_query_collapsed(query_id);
            }
            Action::ToggleChecks { pr_id } => self.panel.toggle_checks(&pr_id),
            Action::SetActivityTab { tab } => self.panel.activity_tab = tab,
            Action::ArchiveTimeline => self.archive_timeline(),
            Action::ArchiveTimelineEntry { id } => self.archive_timeline_entry(id),
            Action::ToggleActivity => self.panel.toggle_activity(),
            Action::DragPane { handle, dx } => {
                self.panel
                    .drag_pane(handle, dx, self.shell_settings.window_style);
            }
            Action::EndPaneDrag => self.panel.end_drag(),
            Action::OpenQueryEditor { query_id } => self.open_query_editor(query_id),
            Action::OpenChannelEditor { channel_id } => self.open_channel_editor(channel_id),
            Action::CloseDialog => return self.close_dialog(),
            Action::EditQuery { edit } => self.edit_query(edit),
            Action::DeleteQuery => return self.delete_query(),
            Action::EditChannel { edit } => self.edit_channel(&edit),
            Action::BeginChannelDelete => self.begin_channel_delete(),
            Action::ChooseDeleteDestination { channel_id } => {
                self.choose_delete_destination(channel_id);
            }
            Action::CancelChannelDelete => self.cancel_channel_delete(),
            Action::DeleteChannel => self.delete_channel(),
            Action::OpenSettings => self.panel.open_settings(),
            Action::CloseSettings => self.panel.close_settings(),
            Action::ToggleSettings => self.panel.toggle_settings(),
            Action::SetLaunchAtLogin { enabled } => return self.set_launch_at_login(enabled),
            Action::SyncLaunchAtLogin { enabled } => {
                self.shell_settings.set_launch_at_login(enabled);
            }
            Action::SetLanguage { language } => return self.set_language(language),
            Action::SetWindowStyle { style } => return self.set_window_style(style),
            Action::SetShortcut { shortcut } => return self.set_shortcut(shortcut),
            Action::StartRecordingShortcut => self.start_recording_shortcut(),
            Action::StopRecordingShortcut => self.stop_recording_shortcut(),
            Action::RecordShortcutKey { code, modifiers } => {
                self.record_shortcut_key(&code, modifiers);
            }
            Action::StartAddingHost => self.start_adding_host(),
            Action::EditNewHostname { text } => self.edit_new_hostname(text),
            Action::CancelAddingHost => self.cancel_adding_host(),
            Action::AddHost => return self.add_host(),
            Action::RemoveHost { host_id } => return self.remove_host(host_id),
            Action::SetHostPollInterval { host_id, seconds } => {
                return self.set_host_poll_interval(host_id, seconds);
            }
            Action::ExportSettings => return self.export_settings(),
            Action::ImportSettings => return vec![Effect::ImportSettingsRequested],
            Action::EditSettingsYaml { text } => self.edit_settings_yaml(text),
            Action::RevertSettingsYaml => self.clear_yaml_draft(),
            Action::ApplySettingsYaml => self.apply_settings_yaml(),
            Action::SettingsFileRead { text } => self.apply_settings_file(text),
            Action::SettingsFileFailed { failure, message } => {
                self.settings_file_failed(failure, message);
            }
            Action::ConfirmImport => return self.confirm_import(),
        }
        Vec::new()
    }

    pub fn view(&self) -> ViewState {
        let now = (self.clock)();
        ViewState::build(&ViewContext {
            state: &self.state,
            panel: &self.panel,
            shell_settings: &self.shell_settings,
            locale: self.locale(),
            language: self.language,
            now,
            offset: (self.local_offset)(now),
        })
    }

    pub fn menu_bar(&self) -> MenuBarState {
        MenuBarState {
            segments: self
                .state
                .badge_segments()
                .into_iter()
                .map(|badge| MenuBarSegment {
                    channel_id: badge.channel_id,
                    symbol: badge.symbol_name,
                    count: badge.count,
                })
                .collect(),
        }
    }

    // MARK: - Tick

    /// Reading again every tick applies changes to query definitions, the host list and channel definitions from the next tick
    pub fn begin_tick(&mut self) -> TickInput {
        self.reload_definitions();
        TickInput {
            configs: self.state.configs.clone(),
            hosts: self.state.hosts.clone(),
        }
    }

    /// Applies the result of a tick. Returns the notifications the shell delivers
    pub fn finish_tick(&mut self, outcome: TickOutcome) -> Vec<NotificationContent> {
        match outcome {
            TickOutcome::Updated(snapshot, events) => {
                // The detection time is unified per tick, because it is the key used to fold duplicates of simultaneous detections when displaying
                let now = (self.clock)();
                self.state.last_updated = Some(now);
                self.state.status = AppStatus::Ok;
                // For showing at once on the next launch. Not passed to diff detection (see `new`)
                self.snapshot_store.save(&snapshot);
                self.state.snapshot = Some(snapshot);
                // The timeline records the raw events before the Notifier (independent of the macOS notification toggle)
                let timeline_events: Vec<TimelineEvent> = events
                    .iter()
                    .map(|event| {
                        let id = TimelineEventId::from(self.ids.new_uuid());
                        TimelineEvent::make(event, now, id)
                    })
                    .collect();
                if !timeline_events.is_empty() {
                    self.state.timeline_events = self.timeline_store.append(timeline_events);
                }
                notifier::contents(&events, &self.state.channels)
            }
            TickOutcome::Failed(error) => {
                self.state.status = match error {
                    TickError::Network => AppStatus::NetworkError,
                    TickError::Auth => AppStatus::AuthError,
                    TickError::RateLimited { until } => AppStatus::RateLimited { until },
                };
                Vec::new()
            }
        }
    }

    // MARK: - Operations

    /// Applies a change to channel definitions at once (called from the settings).
    /// The menu bar segments are derived from state, so this alone updates them without waiting for the next tick
    pub fn reload_channels(&mut self) {
        self.state.channels = self.channel_store.load(&self.initial_names());
    }

    /// Archives all unread activity of the displayed channels at once.
    /// Does not affect other channels or events that are already archived
    pub fn archive_timeline(&mut self) {
        let ids: HashSet<TimelineEventId> = self
            .state
            .timeline_events_in_channels(&self.state.displayed_channel_ids(), Some(false))
            .iter()
            .map(|event| event.id)
            .collect();
        let at = (self.clock)();
        self.state.timeline_events = self.timeline_store.archive(&ids, at);
    }

    /// Archives one row of the displayed channels' activity.
    /// Also archives the events of other queries that were folded into that row by simultaneous detection
    fn archive_timeline_entry(&mut self, id: TimelineEventId) {
        let channel_ids = self.state.displayed_channel_ids();
        let ids = self
            .state
            .timeline_entry_event_ids_in_channels(&channel_ids, id);
        let at = (self.clock)();
        self.state.timeline_events = self.timeline_store.archive(&ids, at);
    }

    /// Validates YAML text and converts it to an import result. It is the step before the confirmation dialog, so nothing is stored yet
    pub fn decode_settings_file(
        &mut self,
        text: &str,
    ) -> Result<ImportedSettings, SettingsFileError> {
        settings_file::decode(text, &self.host_store.load(), &mut *self.ids)
    }

    /// Replaces the current settings with the imported channels and queries, and adds hosts not yet registered.
    /// The change applies at once to the screen and polling (the return value makes the shell run the next tick immediately)
    pub fn apply_imported_settings(&mut self, imported: &ImportedSettings) -> Vec<Effect> {
        self.host_store.save(&imported.hosts);
        self.channel_store.save(&imported.channels);
        self.query_store.save(&imported.queries);
        self.reload_definitions();
        // The query or channel in an open editor may be replaced, so the dialog is closed
        self.panel.dialog = None;
        vec![Effect::RefreshNow]
    }

    // MARK: - Private

    /// Reads the query definitions, host list and channel definitions from the store again
    fn reload_definitions(&mut self) {
        self.state.configs = self.query_store.load(&self.initial_names());
        self.state.hosts = self.host_store.load();
        self.state.channels = self.channel_store.load(&self.initial_names());
    }
}

/// Builds `PollingService` in the same configuration as `AppController.run()`.
/// Creates a `GitHubClient` per host (the token is a `HostTokenSource`), and sends the token refresh after a 401
/// through the same `TokenProvider`. The shell implements and passes `HttpTransport`, which corresponds to `URLSession` in the Swift version, and
/// `CommandRunner`, which corresponds to running `gh`
pub fn polling_service(
    transport: Arc<dyn HttpTransport>,
    runner: Arc<dyn CommandRunner>,
    clock: Clock,
) -> PollingService {
    let provider = Arc::new(TokenProvider::new(runner));
    let client_provider = Arc::clone(&provider);
    PollingService::new(
        Box::new(move |host| {
            Arc::new(GitHubClient::new(
                host.endpoint(),
                Arc::clone(&transport),
                Arc::new(HostTokenSource::new(
                    Arc::clone(&client_provider),
                    host.hostname.clone(),
                )),
            ))
        }),
        provider,
        clock,
    )
}

#[cfg(test)]
mod fixture;
#[cfg(test)]
mod panel_tests;
#[cfg(test)]
mod tests;
