//! UIが表示するアプリ状態(Swift版の `AppState.swift`)。
//!
//! Swift版は `@Observable` クラスをビューが直接読むが、ここでは状態とロジックだけを持つ素の構造体にする。
//! `ViewState` への変換は別の段階で行う。

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use chrono::{DateTime, Utc};

use crate::channels::ChannelConfig;
use crate::collections::first_by_key;
use crate::hosts::GitHubHost;
use crate::ids::{ChannelId, QueryId, TimelineEventId};
use crate::kv_store::KeyValueStore;
use crate::models::{Snapshot, WorkItem};
use crate::queries::QueryConfig;
use crate::timeline::{TimelineEntry, TimelineEvent, TimelineEventKind};

/// 取得状態の種類。表示する文言はUI側が持つため、コアは種類だけを保持する
/// (Swift版の `authError(message:)` は文言を抱えていたが、再ログインの案内文はUIの責務)
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppStatus {
    SettingUp,
    Ok,
    NetworkError,
    AuthError,
    RateLimited { until: Option<DateTime<Utc>> },
}

/// メニューバーに並べるセグメント(アイコン+件数)。
/// `channel_id` はセグメントクリック→チャンネル選択の対応付けに使う
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadgeSegment {
    pub channel_id: ChannelId,
    pub symbol_name: String,
    pub count: usize,
}

/// UI層が表示する唯一のアプリ状態。
pub struct AppState {
    store: Arc<dyn KeyValueStore>,
    collapsed_query_ids: HashSet<QueryId>,

    pub snapshot: Option<Snapshot>,
    pub last_updated: Option<DateTime<Utc>>,
    pub status: AppStatus,
    /// 現在のクエリ定義。コントローラーが毎tick更新する(表示・バッジ計算に使う)
    pub configs: Vec<QueryConfig>,
    /// 現在のチャンネル定義。コントローラーが起動時・毎tick・設定変更時に更新する
    /// (メニューバーのセグメントと通知のルーティングに使う)
    pub channels: Vec<ChannelConfig>,
    /// 現在のAPIホスト一覧。コントローラーが起動時・毎tick・設定変更時に更新する
    /// (サイドバーのホスト別グループ表示に使う)
    pub hosts: Vec<GitHubHost>,
    /// タイムラインのイベント履歴(新しい順)。コントローラーが起動時・毎tickに更新する
    pub timeline_events: Vec<TimelineEvent>,
    /// サイドバーで選択中のチャンネルid(表示スコープ)。起動間で保持される。
    /// 生の保存値であり削除済みチャンネルを指し得るため、表示側は `effective_selected_channel_id` を使う
    selected_channel_id: Option<ChannelId>,
}

impl AppState {
    const SELECTED_CHANNEL_KEY: &'static str = "selectedChannelID";
    const COLLAPSED_QUERY_IDS_KEY: &'static str = "collapsedSections";

    pub fn new(store: Arc<dyn KeyValueStore>) -> Self {
        // UserDefaultsの `stringArray` / `string` に合わせ、型の違う値や壊れた値は未保存として扱う
        let collapsed_query_ids = store
            .get(Self::COLLAPSED_QUERY_IDS_KEY)
            .and_then(|json| serde_json::from_str::<Vec<String>>(&json).ok())
            .unwrap_or_default()
            .iter()
            .filter_map(|text| QueryId::parse(text))
            .collect();
        let selected_channel_id = store
            .get(Self::SELECTED_CHANNEL_KEY)
            .and_then(|json| serde_json::from_str::<Option<String>>(&json).ok())
            .flatten()
            .and_then(|text| ChannelId::parse(&text));
        Self {
            store,
            collapsed_query_ids,
            snapshot: None,
            last_updated: None,
            status: AppStatus::SettingUp,
            configs: Vec::new(),
            channels: Vec::new(),
            hosts: Vec::new(),
            timeline_events: Vec::new(),
            selected_channel_id,
        }
    }

    pub fn selected_channel_id(&self) -> Option<ChannelId> {
        self.selected_channel_id
    }

    /// チャンネル選択を更新して永続化する。存在しないid・Noneは先頭のチャンネルに置き換える
    /// (チャンネルが1つも存在しない場合は未選択に戻す)
    pub fn set_selected_channel(&mut self, id: Option<ChannelId>) {
        let resolved = match id {
            Some(id) if self.channels.iter().any(|channel| channel.id == id) => Some(id),
            _ => self.channels.first().map(|channel| channel.id),
        };
        self.selected_channel_id = resolved;
        // 未選択はJSONのnullで書く(`KeyValueStore` にはキーの削除がない。読み込みでは未保存と同じ扱い)
        if let Ok(json) = serde_json::to_string(&resolved) {
            self.store.set(Self::SELECTED_CHANNEL_KEY, &json);
        }
    }

    /// 表示スコープの実効チャンネルid。未選択・削除済み参照は先頭のチャンネルに読み替える。
    /// チャンネルが1つも存在しない場合は、どのチャンネルとも一致しない番兵(デフォルトチャンネルのid)を
    /// 返すため、参照側の照合・絞り込みの結果は自然に空になる(サイドバー無選択・フィード空・件数0)
    pub fn effective_selected_channel_id(&self) -> ChannelId {
        if let Some(id) = self.selected_channel_id {
            if self.channels.iter().any(|channel| channel.id == id) {
                return id;
            }
        }
        self.channels
            .first()
            .map_or(ChannelConfig::DEFAULT_CHANNEL_ID, |channel| channel.id)
    }

    /// 指定チャンネル所属のクエリ(保存順を保つ)
    pub fn query_configs_in_channel(&self, channel_id: ChannelId) -> Vec<QueryConfig> {
        self.configs
            .iter()
            .filter(|config| config.channel_id == channel_id)
            .cloned()
            .collect()
    }

    /// クエリグループの開閉状態。クエリidはチャンネルをまたいで一意であるため、選択中の
    /// チャンネルが変わっても同じクエリの状態を復元できる
    pub fn is_query_collapsed(&self, id: QueryId) -> bool {
        self.collapsed_query_ids.contains(&id)
    }

    /// クエリグループの開閉を切り替えて永続化する
    pub fn toggle_query_collapsed(&mut self, id: QueryId) {
        if !self.collapsed_query_ids.insert(id) {
            self.collapsed_query_ids.remove(&id);
        }
        self.persist_collapsed_query_ids();
    }

    /// ジャンプ先のクエリグループを開いて永続化する
    pub fn expand_query(&mut self, id: QueryId) {
        if self.collapsed_query_ids.remove(&id) {
            self.persist_collapsed_query_ids();
        }
    }

    /// 指定チャンネルにスコープしたアクティビティ(畳み前)。イベントはクエリに関連付けられ、
    /// チャンネルへの帰属はクエリの「現在の」所属で解決する(クエリのチャンネル移動に過去の
    /// イベントも追従する)。削除済みクエリのイベントは含めない。None指定はデフォルト扱い
    pub fn timeline_events_in_channel(
        &self,
        channel_id: Option<ChannelId>,
        archived: Option<bool>,
    ) -> Vec<TimelineEvent> {
        let resolved = channel_id.unwrap_or(ChannelConfig::DEFAULT_CHANNEL_ID);
        let channel_by_query_id: HashMap<QueryId, ChannelId> =
            first_by_key(&self.configs, |config: &QueryConfig| config.id)
                .into_iter()
                .map(|(id, config)| (id, config.channel_id))
                .collect();
        self.timeline_events
            .iter()
            .filter(|event| {
                let Some(query_id) = event.query_id else {
                    return false;
                };
                channel_by_query_id.get(&query_id) == Some(&resolved)
                    && archived.is_none_or(|archived| event.is_archived() == archived)
            })
            .cloned()
            .collect()
    }

    /// 表示の1行(`timeline_entries` が畳んだもの)にまとめられるイベントのID。行は先頭のイベントのIDで指す。
    /// 指定チャンネルの中で、同じ検知(同時刻・同種・同一アイテム)のイベントを集める
    pub fn timeline_entry_event_ids(
        &self,
        channel_id: Option<ChannelId>,
        id: TimelineEventId,
    ) -> HashSet<TimelineEventId> {
        let events = self.timeline_events_in_channel(channel_id, None);
        let Some(key) = events
            .iter()
            .find(|event| event.id == id)
            .map(TimelineDedupKey::new)
        else {
            return HashSet::new();
        };
        events
            .iter()
            .filter(|event| TimelineDedupKey::new(event) == key)
            .map(|event| event.id)
            .collect()
    }

    /// 指定チャンネルのアクティビティを表示1行単位に畳む。同じ検知(同時刻・同種・
    /// 同一アイテム)を複数クエリが検出した場合は1行にまとめ、クエリの現在名を併記する。
    /// 時刻が異なる場合は別の出来事とみなし、畳まない
    pub fn timeline_entries(
        &self,
        channel_id: Option<ChannelId>,
        archived: Option<bool>,
    ) -> Vec<TimelineEntry> {
        let name_by_query_id: HashMap<QueryId, &str> =
            first_by_key(&self.configs, |config: &QueryConfig| config.id)
                .into_iter()
                .map(|(id, config)| (id, config.name.as_str()))
                .collect();
        let mut groups: Vec<TimelineEntry> = Vec::new();
        let mut index_by_key: HashMap<TimelineDedupKey, usize> = HashMap::new();
        for event in self.timeline_events_in_channel(channel_id, archived) {
            let Some(name) = event
                .query_id
                .and_then(|query_id| name_by_query_id.get(&query_id))
            else {
                continue;
            };
            let key = TimelineDedupKey::new(&event);
            if let Some(&index) = index_by_key.get(&key) {
                let names = &mut groups[index].query_names;
                if !names.iter().any(|existing| existing == name) {
                    names.push((*name).to_owned());
                }
            } else {
                index_by_key.insert(key, groups.len());
                groups.push(TimelineEntry {
                    event,
                    query_names: vec![(*name).to_owned()],
                });
            }
        }
        groups
    }

    /// メニューバー表示がONのチャンネルを並び順に、それぞれの件数で並べる。
    /// 件数は所属クエリ横断のユニークなアイテム数(複数クエリの同一アイテムは1件)
    pub fn badge_segments(&self) -> Vec<BadgeSegment> {
        let Some(snapshot) = &self.snapshot else {
            return Vec::new();
        };
        let items_by_query_id = items_by_query_id(snapshot);
        self.channels
            .iter()
            .filter(|channel| channel.shows_in_menu_bar)
            .map(|channel| BadgeSegment {
                channel_id: channel.id,
                symbol_name: channel.symbol_name.clone(),
                count: self.unique_item_count(channel.id, &items_by_query_id),
            })
            .collect()
    }

    /// 指定チャンネルのユニークなアイテム数(バッジと同じ数え方)。スナップショット未取得は0
    pub fn channel_item_count(&self, channel_id: ChannelId) -> usize {
        self.snapshot.as_ref().map_or(0, |snapshot| {
            self.unique_item_count(channel_id, &items_by_query_id(snapshot))
        })
    }

    fn unique_item_count(
        &self,
        channel_id: ChannelId,
        items_by_query_id: &HashMap<QueryId, &Vec<WorkItem>>,
    ) -> usize {
        self.configs
            .iter()
            .filter(|config| config.channel_id == channel_id)
            .filter_map(|config| items_by_query_id.get(&config.id))
            .flat_map(|items| items.iter().map(WorkItem::id))
            .collect::<HashSet<&str>>()
            .len()
    }

    /// CI通知がONのチャンネルに所属するクエリ内にCI失敗PRがあるか(アイコンの警告表示に使う)
    pub fn has_ci_failure(&self) -> bool {
        let Some(snapshot) = &self.snapshot else {
            return false;
        };
        let ci_channel_ids: HashSet<ChannelId> = self
            .channels
            .iter()
            .filter(|channel| channel.notify_on_ci_change)
            .map(|channel| channel.id)
            .collect();
        let watched_query_ids: HashSet<QueryId> = self
            .configs
            .iter()
            .filter(|config| ci_channel_ids.contains(&config.channel_id))
            .map(|config| config.id)
            .collect();
        snapshot.queries.iter().any(|query| {
            watched_query_ids.contains(&query.id)
                && query
                    .items
                    .iter()
                    .any(|item| item.pull_request().is_some_and(|pr| pr.is_ci_failing()))
        })
    }

    fn persist_collapsed_query_ids(&self) {
        let mut ids: Vec<String> = self
            .collapsed_query_ids
            .iter()
            .map(ToString::to_string)
            .collect();
        ids.sort();
        if let Ok(json) = serde_json::to_string(&ids) {
            self.store.set(Self::COLLAPSED_QUERY_IDS_KEY, &json);
        }
    }
}

fn items_by_query_id(snapshot: &Snapshot) -> HashMap<QueryId, &Vec<WorkItem>> {
    first_by_key(&snapshot.queries, |query| query.id)
        .into_iter()
        .map(|(id, query)| (id, &query.items))
        .collect()
}

/// 「同じ検知」の判定キー(クエリ違いの重複畳みに使う)。GitHubのPR/issue番号は
/// 同一リポジトリ内で番号空間を共有するため、repository+numberでアイテムが定まる
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct TimelineDedupKey {
    occurred_at: DateTime<Utc>,
    kind: TimelineEventKind,
    repository: String,
    number: Option<i64>,
    comment_author: Option<String>,
    comment_excerpt: Option<String>,
}

impl TimelineDedupKey {
    fn new(event: &TimelineEvent) -> Self {
        Self {
            occurred_at: event.occurred_at,
            kind: event.kind,
            repository: event.repository.clone(),
            number: event.number,
            comment_author: event.comment_author.clone(),
            comment_excerpt: event.comment_excerpt.clone(),
        }
    }
}

#[cfg(test)]
mod tests;
