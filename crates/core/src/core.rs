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

use crate::app_state::{AppState, AppStatus};
use crate::auth::{CommandRunner, HostTokenSource, TokenProvider};
use crate::channels::ChannelConfigStore;
use crate::github::client::GitHubClient;
use crate::github::transport::HttpTransport;
use crate::hosts::{GitHubHost, HostStore};
use crate::ids::{ChannelId, IdGenerator, TimelineEventId};
use crate::kv_store::KeyValueStore;
use crate::notifier::{self, NotificationContent};
use crate::polling::{Clock, PollingService, SnapshotStore, TickError, TickOutcome};
use crate::queries::{QueryConfig, QueryConfigStore};
use crate::settings_file::{self, ImportedSettings, SettingsFileError};
use crate::timeline::{TimelineEvent, TimelineStore};
use crate::{Action, ChannelView, ViewState};

/// 次のtickで取得する内容。毎tick、ストアから読み直した値を返す
#[derive(Debug, Clone, PartialEq)]
pub struct TickInput {
    pub configs: Vec<QueryConfig>,
    pub hosts: Vec<GitHubHost>,
}

/// 操作の結果としてシェルが実行する処理
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Effects {
    /// `PollingService::invalidate_schedule` を呼んでから、待機中のsleepを中断して次のtickを即座に実行する。
    /// ホスト別スケジュールを無効化するのは、期限前のホストも取得し直すため
    pub refresh_now: bool,
}

/// メニューバーに描くもの。描画(画像化・クリック範囲)はシェルが行う。
/// セグメントが空のときの代替アイコン(tray)もシェルが決める
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuBarState {
    /// 表示がONのチャンネルを並び順に並べたもの
    pub segments: Vec<MenuBarSegment>,
    /// 警告アイコンを先頭に出すか(セグメントの有無とは独立)
    pub has_ci_failure: bool,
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
    clock: Clock,
    ids: Box<dyn IdGenerator + Send + Sync>,
}

impl Core {
    /// 起動時の読み込みまで行う。初回tickの完了まで画面が空のままにならないよう、
    /// 前回tickの取得結果を即座に表示する。ダウンタイム中の変化を再起動時に一斉通知しないため、
    /// 差分検出には渡さない(`PollingService` は前回なしの状態から始まり、初回tickではイベントが出ない)
    pub fn new(
        store: Arc<dyn KeyValueStore>,
        clock: Clock,
        ids: Box<dyn IdGenerator + Send + Sync>,
    ) -> Self {
        let mut core = Self {
            state: AppState::new(Arc::clone(&store)),
            query_store: QueryConfigStore::new(Arc::clone(&store)),
            channel_store: ChannelConfigStore::new(Arc::clone(&store)),
            host_store: HostStore::new(Arc::clone(&store)),
            timeline_store: TimelineStore::new(Arc::clone(&store)),
            snapshot_store: SnapshotStore::new(store),
            clock,
            ids,
        };
        // Swift版は初回tickまでクエリ定義を読まないが、件数を出すには定義が要るため、ここでも読む
        core.reload_definitions();
        core.state.timeline_events = core.timeline_store.load();
        core.state.snapshot = core.snapshot_store.load();
        core
    }

    pub fn dispatch(&mut self, action: Action) -> Effects {
        match action {
            Action::SelectChannel { channel_id } => {
                self.state.set_selected_channel(Some(channel_id));
                Effects::default()
            }
            Action::RefreshNow => Effects { refresh_now: true },
            Action::ArchiveTimeline { channel_id } => {
                self.archive_timeline(Some(channel_id));
                Effects::default()
            }
        }
    }

    pub fn view(&self) -> ViewState {
        let selected = self.state.effective_selected_channel_id();
        ViewState {
            channels: self
                .state
                .channels
                .iter()
                .map(|channel| ChannelView {
                    id: channel.id,
                    name: channel.name.clone(),
                    symbol: channel.symbol_name.clone(),
                    count: self.state.channel_item_count(channel.id),
                    selected: channel.id == selected,
                })
                .collect(),
            status: (&self.state.status).into(),
            last_updated: self.state.last_updated,
        }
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
            has_ci_failure: self.state.has_ci_failure(),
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
        self.state.channels = self.channel_store.load();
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

    /// 現在のチャンネルとクエリとホストの設定を、YAMLテキストに変換する(設定ファイルの書き出し)
    pub fn export_settings_file(&self) -> Result<String, SettingsFileError> {
        settings_file::export(
            &self.channel_store.load(),
            &self.query_store.load(),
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
    pub fn apply_imported_settings(&mut self, imported: &ImportedSettings) -> Effects {
        self.host_store.save(&imported.hosts);
        self.channel_store.save(&imported.channels);
        self.query_store.save(&imported.queries);
        self.reload_definitions();
        Effects { refresh_now: true }
    }

    // MARK: - Private

    /// ストアからクエリ定義・ホスト一覧・チャンネル定義を読み直す
    fn reload_definitions(&mut self) {
        self.state.configs = self.query_store.load();
        self.state.hosts = self.host_store.load();
        self.state.channels = self.channel_store.load();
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
mod tests;
