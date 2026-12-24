//! App state the UI shows (the Swift `AppState.swift`).
//!
//! The Swift version has views read an `@Observable` class directly. Here this is a plain struct that holds only state and logic.
//! The conversion to `ViewState` happens in a separate step.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::channels::ChannelConfig;
use crate::collections::first_by_key;
use crate::hosts::GitHubHost;
use crate::ids::{ChannelId, QueryId, TimelineEventId};
use crate::kv_store::KeyValueStore;
use crate::models::{Snapshot, WorkItem};
use crate::queries::QueryConfig;
use crate::settings_file::{self, SettingsFileError};
use crate::timeline::{TimelineEntry, TimelineEvent, TimelineEventKind};

/// The kind of fetch state. The UI side owns the text to show, so the core holds only the kind
/// (the Swift `authError(message:)` carried text, but the re-login guidance is the UI's job)
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppStatus {
    SettingUp,
    Ok,
    NetworkError,
    AuthError,
    RateLimited { until: Option<DateTime<Utc>> },
}

/// A segment (icon + count) in the menu bar.
/// `channel_id` maps a segment click to a channel selection
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadgeSegment {
    pub channel_id: ChannelId,
    pub symbol_name: String,
    pub count: usize,
}

/// The stored form of the displayed channels. One channel is a string, which older versions and the Swift app import
/// also use; several channels are an array
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum StoredChannels {
    One(String),
    Several(Vec<String>),
}

impl StoredChannels {
    /// None for no channel, which is written as JSON null
    fn of(ids: &[ChannelId]) -> Option<Self> {
        match ids {
            [] => None,
            [id] => Some(Self::One(id.to_string())),
            several => Some(Self::Several(
                several.iter().map(ToString::to_string).collect(),
            )),
        }
    }

    /// Unparsable ids are skipped
    fn ids(self) -> Vec<ChannelId> {
        let texts = match self {
            Self::One(text) => vec![text],
            Self::Several(texts) => texts,
        };
        texts
            .iter()
            .filter_map(|text| ChannelId::parse(text))
            .collect()
    }
}

/// The only app state the UI layer shows.
pub struct AppState {
    store: Arc<dyn KeyValueStore>,
    collapsed_query_ids: HashSet<QueryId>,

    pub snapshot: Option<Snapshot>,
    pub last_updated: Option<DateTime<Utc>>,
    pub status: AppStatus,
    /// The current query definitions. The controller updates them every tick (used for display and badge counts)
    pub configs: Vec<QueryConfig>,
    /// The current channel definitions. The controller updates them at startup, every tick and on settings changes
    /// (used for menu bar segments and notification routing)
    pub channels: Vec<ChannelConfig>,
    /// The current list of API hosts. The controller updates it at startup, every tick and on settings changes
    /// (used to group by host in the sidebar)
    pub hosts: Vec<GitHubHost>,
    /// The timeline event history (newest first). The controller updates it at startup and every tick
    pub timeline_events: Vec<TimelineEvent>,
    /// The ids of the channels shown in the panel (the display scope). They persist across launches.
    /// These are the raw values, which can point to deleted channels, so readers use `displayed_channel_ids`
    stored_channel_ids: Vec<ChannelId>,
}

impl AppState {
    /// The name dates from when one channel could be shown, and stays so that stored values are still read
    const DISPLAYED_CHANNELS_KEY: &'static str = "selectedChannelID";
    const COLLAPSED_QUERY_IDS_KEY: &'static str = "collapsedSections";

    pub fn new(store: Arc<dyn KeyValueStore>) -> Self {
        // Matching UserDefaults `stringArray` / `string`, a value of another type or a broken value is treated as not stored
        let collapsed_query_ids = store
            .get(Self::COLLAPSED_QUERY_IDS_KEY)
            .and_then(|json| serde_json::from_str::<Vec<String>>(&json).ok())
            .unwrap_or_default()
            .iter()
            .filter_map(|text| QueryId::parse(text))
            .collect();
        let stored_channel_ids = store
            .get(Self::DISPLAYED_CHANNELS_KEY)
            .and_then(|json| serde_json::from_str::<Option<StoredChannels>>(&json).ok())
            .flatten()
            .map(StoredChannels::ids)
            .unwrap_or_default();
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
            stored_channel_ids,
        }
    }

    pub fn settings_yaml(&self) -> Result<String, SettingsFileError> {
        settings_file::export(&self.channels, &self.configs, &self.hosts)
    }

    /// The channels shown in the panel, in channel order. Deleted channels are left out, and if none remains,
    /// the first channel is shown. Empty only when there is no channel at all
    pub fn displayed_channel_ids(&self) -> Vec<ChannelId> {
        let stored: Vec<ChannelId> = self
            .channels
            .iter()
            .map(|channel| channel.id)
            .filter(|id| self.stored_channel_ids.contains(id))
            .collect();
        if stored.is_empty() {
            self.channels
                .first()
                .map(|channel| channel.id)
                .into_iter()
                .collect()
        } else {
            stored
        }
    }

    /// Shows only the given channel and persists it. An unknown id is replaced by the first channel
    pub fn show_only_channel(&mut self, id: ChannelId) {
        let shown = self
            .channels
            .iter()
            .find(|channel| channel.id == id)
            .or_else(|| self.channels.first())
            .map(|channel| channel.id);
        self.set_displayed_channels(shown.into_iter().collect());
    }

    /// Adds the channel to the displayed ones, or removes it, and persists the result.
    /// The only displayed channel stays, and an unknown id changes nothing
    pub fn toggle_displayed_channel(&mut self, id: ChannelId) {
        if !self.channels.iter().any(|channel| channel.id == id) {
            return;
        }
        // Starts from the effective set, so the ids of deleted channels are dropped
        let displayed = self.displayed_channel_ids();
        let toggled: Vec<ChannelId> = self
            .channels
            .iter()
            .map(|channel| channel.id)
            .filter(|other| displayed.contains(other) != (*other == id))
            .collect();
        if !toggled.is_empty() {
            self.set_displayed_channels(toggled);
        }
    }

    fn set_displayed_channels(&mut self, ids: Vec<ChannelId>) {
        // No channel is written as JSON null (`KeyValueStore` has no key deletion. When loaded, it is treated the same as not stored)
        if let Ok(json) = serde_json::to_string(&StoredChannels::of(&ids)) {
            self.store.set(Self::DISPLAYED_CHANNELS_KEY, &json);
        }
        self.stored_channel_ids = ids;
    }

    /// The queries that belong to the given channel (keeps the stored order)
    pub fn query_configs_in_channel(&self, channel_id: ChannelId) -> Vec<QueryConfig> {
        self.configs
            .iter()
            .filter(|config| config.channel_id == channel_id)
            .cloned()
            .collect()
    }

    /// The open or closed state of query groups. Query ids are unique across channels, so the state of the same query
    /// is restored even when the selected channel changes
    pub fn is_query_collapsed(&self, id: QueryId) -> bool {
        self.collapsed_query_ids.contains(&id)
    }

    /// Toggles a query group open or closed and persists it
    pub fn toggle_query_collapsed(&mut self, id: QueryId) {
        if !self.collapsed_query_ids.insert(id) {
            self.collapsed_query_ids.remove(&id);
        }
        self.persist_collapsed_query_ids();
    }

    /// Opens the query group that is the jump target and persists it
    pub fn expand_query(&mut self, id: QueryId) {
        if self.collapsed_query_ids.remove(&id) {
            self.persist_collapsed_query_ids();
        }
    }

    /// The activity scoped to the given channels (before folding). An event is linked to a query,
    /// and its channel is resolved from the query's current membership (past events follow when a query moves to
    /// another channel). Events of deleted queries are not included
    pub fn timeline_events_in_channels(
        &self,
        channel_ids: &[ChannelId],
        archived: Option<bool>,
    ) -> Vec<TimelineEvent> {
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
                channel_by_query_id
                    .get(&query_id)
                    .is_some_and(|channel_id| channel_ids.contains(channel_id))
                    && archived.is_none_or(|archived| event.is_archived() == archived)
            })
            .cloned()
            .collect()
    }

    /// The ids of the events folded into one displayed row (what `timeline_entries_in_channels` folds). A row is identified by the id of its first event.
    /// Collects events of the same detection (same time, same kind, same item) within the given channels
    pub fn timeline_entry_event_ids_in_channels(
        &self,
        channel_ids: &[ChannelId],
        id: TimelineEventId,
    ) -> HashSet<TimelineEventId> {
        let events = self.timeline_events_in_channels(channel_ids, None);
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

    /// Folds the activity of the given channels into one displayed row each. When several queries detect the same thing (same time,
    /// same kind, same item), they become one row, with the current query names listed together.
    /// Different times count as different events and are not folded
    pub fn timeline_entries_in_channels(
        &self,
        channel_ids: &[ChannelId],
        archived: Option<bool>,
    ) -> Vec<TimelineEntry> {
        let name_by_query_id: HashMap<QueryId, &str> =
            first_by_key(&self.configs, |config: &QueryConfig| config.id)
                .into_iter()
                .map(|(id, config)| (id, config.name.as_str()))
                .collect();
        let mut groups: Vec<TimelineEntry> = Vec::new();
        let mut index_by_key: HashMap<TimelineDedupKey, usize> = HashMap::new();
        for event in self.timeline_events_in_channels(channel_ids, archived) {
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

    /// Lists the channels whose menu bar display is ON, in order, each with its count.
    /// The count is the number of unique items across the queries of the channel (the same item in several queries counts once)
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

    /// The number of unique items in the given channel (counted the same way as the badge). 0 if no snapshot has been fetched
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

/// The key that decides "the same detection" (used to fold duplicates across queries). GitHub PR/issue numbers
/// share a number space within a repository, so repository+number identifies an item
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
