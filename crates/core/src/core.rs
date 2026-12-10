//! コア本体(Swift版の `App/AppController.swift` のうち、判断にあたる部分)。
//!
//! Swift版のコントローラーはCoreの部品を結線し、ポーリングループを回していた。ここでは
//! ループそのもの(待機・中断・タスク)をシェルに残し、tickの前後の判断と、ユーザー操作だけを持つ。
//! 移行(`migrateLegacy*`)は含めない。Rust版は、Swift版がすでに移行したデータを取り込む前提のため。
//!
//! シェルは次の順でループを回す。コアはどのロックも `await` をまたいで保持しない(`Core` は同期のまま)。
//! 1. ロックを取って `begin_tick` を呼ぶ
//! 2. ロックの外で `PollingService::tick` を実行する
//! 3. ロックを取って `finish_tick` を呼び、返った通知を配信する
//! 4. `PollingService::next_tick_delay` の時間だけ、中断できる待機をする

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
use crate::shell_settings::ShellSettings;
use crate::timeline::{TimelineEvent, TimelineStore};
use crate::view_state::ViewContext;
use crate::{Action, Effect, ViewState};

mod dialog_ops;
mod settings_ops;
mod sidebar_ops;

/// 時刻のローカルのUTCオフセット(アクティビティの日付のまとまりを暦日で決めるのに使う)。
/// コアはタイムゾーンを直接読まないため、シェルが渡す
pub type LocalOffset = Box<dyn Fn(DateTime<Utc>) -> FixedOffset + Send + Sync>;

/// 次のtickで取得する内容。毎tick、ストアから読み直した値を返す
#[derive(Debug, Clone, PartialEq)]
pub struct TickInput {
    pub configs: Vec<QueryConfig>,
    pub hosts: Vec<GitHubHost>,
}

/// メニューバーに描くもの。描画(画像化・クリック範囲)はシェルが行う。
/// セグメントが空のときの代替アイコン(tray)もシェルが決める
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuBarState {
    /// 表示がONのチャンネルを並び順に並べたもの
    pub segments: Vec<MenuBarSegment>,
}

/// メニューバーの1セグメント(アイコン+件数)。件数は0でも表示する
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuBarSegment {
    /// クリックされたセグメントからチャンネル選択への対応付けに使う
    pub channel_id: ChannelId,
    /// SF Symbolの名前
    pub symbol: String,
    pub count: usize,
}

/// コア本体。状態を管理し、`Action` を受けて更新し、`ViewState` を返す。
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
    /// 起動時の読み込みまで行う。初回tickの完了まで画面が空のままにならないよう、
    /// 前回tickの取得結果を即座に表示する。ダウンタイム中の変化を再起動時に一斉通知しないため、
    /// 差分検出には渡さない(`PollingService` は前回なしの状態から始まり、初回tickではイベントが出ない)。
    /// `system_locale` はOSの優先言語から決めた言語で、設定が `Language::System` のときに使う。
    /// `initial_names` は、チャンネルとクエリを初めて作るときの名前を、コアが決めた言語で返す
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
        // Swift版は初回tickまでクエリ定義を読まないが、件数を出すには定義が要るため、ここでも読む
        core.reload_definitions();
        core.state.timeline_events = core.timeline_store.load();
        core.state.snapshot = core.snapshot_store.load();
        core
    }

    /// ローカルのUTCオフセットの取得元を差し替える(既定はUTC)
    #[must_use]
    pub fn with_local_offset(mut self, local_offset: LocalOffset) -> Self {
        self.local_offset = local_offset;
        self
    }

    /// 画面・通知・初期データの言語。保存した選択を、OSの言語に照らして決めたもの
    pub fn locale(&self) -> Locale {
        self.language.resolve(self.system_locale)
    }

    fn initial_names(&self) -> InitialNames {
        (self.initial_names)(self.locale())
    }

    /// 起動時にシェルが実行する処理。保存済みのグローバルショートカットを登録させる。
    /// ログイン項目はOSが状態を持つため、シェルが `Action::SyncLaunchAtLogin` で報告する
    pub fn startup_effects(&self) -> Vec<Effect> {
        self.shell_settings
            .shortcut
            .map(|shortcut| Effect::RegisterShortcut(Some(shortcut)))
            .into_iter()
            .collect()
    }

    /// 操作を処理し、シェルが実行する処理を返す。
    /// ショートカットの記録中は、押したキーがパネルの開閉に使われないよう登録を外し、記録が終わったら戻す。
    /// 記録は設定画面を離れても終わるため、操作の前後のフラグの差で一括して指示する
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
            Action::ToggleQueryCollapsed { query_id } => {
                self.state.toggle_query_collapsed(query_id);
            }
            Action::ToggleChecks { pr_id } => self.panel.toggle_checks(&pr_id),
            Action::SetActivityTab { tab } => self.panel.activity_tab = tab,
            Action::ArchiveTimeline { channel_id } => self.archive_timeline(Some(channel_id)),
            Action::ArchiveTimelineEntry { id } => self.archive_timeline_entry(id),
            Action::ToggleActivity => self.panel.toggle_activity(),
            Action::DragPane { handle, dx } => self.panel.drag_pane(handle, dx),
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
            Action::SettingsFileRead { text } => self.settings_file_read(&text),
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

    /// 毎tick読み直すことで、クエリ定義・ホスト一覧・チャンネル定義の変更を次のtickから反映する
    pub fn begin_tick(&mut self) -> TickInput {
        self.reload_definitions();
        TickInput {
            configs: self.state.configs.clone(),
            hosts: self.state.hosts.clone(),
        }
    }

    /// tickの結果を反映する。シェルが配信する通知を返す
    pub fn finish_tick(&mut self, outcome: TickOutcome) -> Vec<NotificationContent> {
        match outcome {
            TickOutcome::Updated(snapshot, events) => {
                // 同時検知の重複を表示時に畳む際の判定キーになるため、検知時刻はtickで1つに揃える
                let now = (self.clock)();
                self.state.last_updated = Some(now);
                self.state.status = AppStatus::Ok;
                // 次回起動時の即時表示用。差分検出には渡さない(`new` を参照)
                self.snapshot_store.save(&snapshot);
                self.state.snapshot = Some(snapshot);
                // タイムラインはNotifierの前段の生イベントを記録する(macOS通知トグルと独立)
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

    /// チャンネル定義の変更を即時反映する(設定画面から呼ばれる)。
    /// メニューバーのセグメントはstateから導出されるため、これのみで次のtickを待たずに反映される
    pub fn reload_channels(&mut self) {
        self.state.channels = self.channel_store.load(&self.initial_names());
    }

    /// 指定チャンネルの未読アクティビティを一括アーカイブする。
    /// 他チャンネルと、すでにアーカイブ済みのイベントには影響しない
    pub fn archive_timeline(&mut self, channel_id: Option<ChannelId>) {
        let ids: HashSet<TimelineEventId> = self
            .state
            .timeline_events_in_channel(channel_id, Some(false))
            .iter()
            .map(|event| event.id)
            .collect();
        let at = (self.clock)();
        self.state.timeline_events = self.timeline_store.archive(&ids, at);
    }

    /// 選択中チャンネルのアクティビティの1行をアーカイブする。
    /// 同時検知で1行に畳まれた、他のクエリのイベントも一緒にアーカイブする
    fn archive_timeline_entry(&mut self, id: TimelineEventId) {
        let channel = Some(self.state.effective_selected_channel_id());
        let ids = self.state.timeline_entry_event_ids(channel, id);
        let at = (self.clock)();
        self.state.timeline_events = self.timeline_store.archive(&ids, at);
    }

    /// 現在のチャンネルとクエリとホストの設定を、YAMLテキストに変換する(設定ファイルの書き出し)
    pub fn export_settings_file(&self) -> Result<String, SettingsFileError> {
        settings_file::export(
            &self.channel_store.load(&self.initial_names()),
            &self.query_store.load(&self.initial_names()),
            &self.host_store.load(),
        )
    }

    /// YAMLテキストを検証し、読み込み結果に変換する。確認ダイアログの前段階のため、この時点では何も保存しない
    pub fn decode_settings_file(
        &mut self,
        text: &str,
    ) -> Result<ImportedSettings, SettingsFileError> {
        settings_file::decode(text, &self.host_store.load(), &mut *self.ids)
    }

    /// 読み込んだチャンネルとクエリで現在の設定を置き換え、未登録のホストを追加する。
    /// 変更は画面とポーリングに即時反映する(戻り値でシェルに次のtickを即時実行させる)
    pub fn apply_imported_settings(&mut self, imported: &ImportedSettings) -> Vec<Effect> {
        self.host_store.save(&imported.hosts);
        self.channel_store.save(&imported.channels);
        self.query_store.save(&imported.queries);
        self.reload_definitions();
        // 開いているエディタの対象は置き換わり得るため、ダイアログは閉じる
        self.panel.dialog = None;
        vec![Effect::RefreshNow]
    }

    // MARK: - Private

    /// ストアからクエリ定義・ホスト一覧・チャンネル定義を読み直す
    fn reload_definitions(&mut self) {
        self.state.configs = self.query_store.load(&self.initial_names());
        self.state.hosts = self.host_store.load();
        self.state.channels = self.channel_store.load(&self.initial_names());
    }
}

/// `AppController.run()` と同じ構成で `PollingService` を作る。
/// ホストごとに `GitHubClient`(トークンは `HostTokenSource`)を作り、401後のトークン更新も
/// 同じ `TokenProvider` を通す。Swift版の `URLSession` に当たる `HttpTransport` と、
/// `gh` の実行に当たる `CommandRunner` はシェルが実装して渡す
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
