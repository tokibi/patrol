//! Query definitions and their persistence.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::channels::ChannelConfig;
use crate::ids::{ChannelId, HostId, QueryId};
use crate::kv_store::KeyValueStore;
use crate::locale::InitialNames;

/// A user-defined query. The unit of search conditions and routing to a channel.
/// The settings for the outputs (menu bar display, macOS notifications) belong to the channel it is in.
///
/// To stay compatible with existing stored data, the stored keys keep their old names (renamed from section to filter to query),
/// and only the names in the code have changed
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "QueryConfigWire")]
pub struct QueryConfig {
    pub id: QueryId,
    pub name: String,
    /// A GitHub search expression (the stored format is unified on this; the form UI generates it)
    #[serde(rename = "query")]
    pub search_query: String,
    /// The host to fetch from (`GitHubHost.id`). None means github.com
    #[serde(rename = "hostID", skip_serializing_if = "Option::is_none")]
    pub host_id: Option<HostId>,
    /// The channel it belongs to (`ChannelConfig.id`). Required (Phase 17 removed "unaffiliated")
    #[serde(rename = "channelID")]
    pub channel_id: ChannelId,
}

/// For loading `QueryConfig`. Fills in missing keys and nulls of old data here
#[derive(Deserialize)]
struct QueryConfigWire {
    id: QueryId,
    name: String,
    query: String,
    #[serde(rename = "hostID")]
    host_id: Option<HostId>,
    #[serde(rename = "channelID")]
    channel_id: Option<ChannelId>,
}

impl From<QueryConfigWire> for QueryConfig {
    fn from(wire: QueryConfigWire) -> Self {
        Self {
            id: wire.id,
            name: wire.name,
            search_query: wire.query,
            // Stored data from before hostID (Phase 9) has no key, so it is github.com (None)
            host_id: wire.host_id,
            // Old "unaffiliated" (Phase 16: no key means before introduction, null means unaffiliated) migrates to the "no notifications" channel.
            // Retired old keys (the notification and badge toggles, symbolName) are discarded without being read
            channel_id: wire.channel_id.unwrap_or(ChannelConfig::MUTED_CHANNEL_ID),
        }
    }
}

impl QueryConfig {
    /// The limit for bundling all queries into one GraphQL request with aliases
    pub const MAX_QUERIES: usize = 10;

    /// The host is github.com
    pub fn new(
        id: QueryId,
        name: impl Into<String>,
        search_query: impl Into<String>,
        channel_id: ChannelId,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            search_query: search_query.into(),
            host_id: None,
            channel_id,
        }
    }
}

/// Moves the queries in channel `source` to channel `destination` (the move when a channel is deleted).
/// The display order within a channel follows the stored order, so the moved queries keep their original relative order
/// and go at the end of the destination channel (the end of the whole list if the destination has no queries)
pub fn reassigning_channel(
    queries: &[QueryConfig],
    source: ChannelId,
    destination: ChannelId,
) -> Vec<QueryConfig> {
    let moved: Vec<QueryConfig> = queries
        .iter()
        .filter(|query| query.channel_id == source)
        .map(|query| QueryConfig {
            channel_id: destination,
            ..query.clone()
        })
        .collect();
    if moved.is_empty() {
        return queries.to_vec();
    }
    let mut rest: Vec<QueryConfig> = queries
        .iter()
        .filter(|query| query.channel_id != source)
        .cloned()
        .collect();
    let insertion_index = rest
        .iter()
        .rposition(|query| query.channel_id == destination)
        .map_or(rest.len(), |index| index + 1);
    rest.splice(insertion_index..insertion_index, moved);
    rest
}

/// Persistence of the query definitions.
pub struct QueryConfigStore {
    store: Arc<dyn KeyValueStore>,
}

impl QueryConfigStore {
    // The key stays as it is, to stay compatible with data stored in the days when it was named Section
    const KEY: &'static str = "sections.v1";

    pub fn new(store: Arc<dyn KeyValueStore>) -> Self {
        Self { store }
    }

    /// On the first run with nothing stored, saves the presets and returns them (as with the channel seed, the names stay in the language of the first run).
    /// Stored data that cannot be read returns the presets without saving, so it is not overwritten and lost
    pub fn load(&self, names: &InitialNames) -> Vec<QueryConfig> {
        let stored = self.store.get(Self::KEY);
        if let Some(decoded) = stored
            .as_deref()
            .and_then(|json| serde_json::from_str(json).ok())
        {
            return decoded;
        }
        let presets = Self::presets(names);
        if stored.is_none() {
            self.save(&presets);
        }
        presets
    }

    pub fn save(&self, queries: &[QueryConfig]) {
        if let Ok(json) = serde_json::to_string(queries) {
            self.store.set(Self::KEY, &json);
        }
    }

    /// The presets for the first launch (equivalent to the previous fixed three queries).
    /// The ids are fixed, and each call returns the same values (diff detection matches by id)
    pub fn presets(names: &InitialNames) -> Vec<QueryConfig> {
        let preset = |index: u128, name: &String, search_query: &str, channel_id: ChannelId| {
            QueryConfig::new(
                QueryId::from_u128(0x9DA9DE28_0000_4000_8000_000000000000 + index),
                name,
                search_query,
                channel_id,
            )
        };
        vec![
            preset(
                1,
                &names.review_requests,
                "is:open is:pr review-requested:@me",
                ChannelConfig::DEFAULT_CHANNEL_ID,
            ),
            preset(
                2,
                &names.my_pull_requests,
                "is:open is:pr author:@me",
                ChannelConfig::MUTED_CHANNEL_ID,
            ),
            preset(
                3,
                &names.assigned_issues,
                "is:open is:issue assignee:@me",
                ChannelConfig::MUTED_CHANNEL_ID,
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kv_store::MemoryStore;
    use crate::test_data;

    fn new_store() -> QueryConfigStore {
        QueryConfigStore::new(Arc::new(MemoryStore::new()))
    }

    #[test]
    fn load_returns_presets_when_nothing_saved() {
        let store = new_store();

        let queries = store.load(&crate::test_support::ja_names());

        let names: Vec<&str> = queries.iter().map(|query| query.name.as_str()).collect();
        assert_eq!(names, ["レビュー依頼", "自分のPR", "アサインissue"]);
        assert_eq!(
            queries[0].search_query,
            "is:open is:pr review-requested:@me"
        );
        assert_eq!(queries[1].search_query, "is:open is:pr author:@me");
        assert_eq!(queries[2].search_query, "is:open is:issue assignee:@me");
        // The preset ids do not change between calls (that would break diff detection)
        assert_eq!(queries, store.load(&crate::test_support::ja_names()));
        let english = crate::test_support::initial_names(crate::locale::Locale::En);
        assert_eq!(store.load(&english), queries);
    }

    #[test]
    fn save_then_load_round_trips() {
        let store = new_store();
        let custom = vec![QueryConfig {
            name: "レビュー待ち".to_owned(),
            search_query: "is:open is:pr review-requested:@me label:need_review".to_owned(),
            ..test_data::query()
        }];

        store.save(&custom);

        assert_eq!(store.load(&crate::test_support::ja_names()), custom);
    }

    #[test]
    fn config_codable_round_trip() {
        let query = QueryConfig {
            host_id: HostId::parse("AAAAAAAA-0000-4000-8000-000000000001"),
            channel_id: ChannelId::from_u128(0xCCCCCCCC_0000_4000_8000_000000000001),
            ..test_data::query()
        };

        let json = serde_json::to_string(&query).unwrap();
        let decoded: QueryConfig = serde_json::from_str(&json).unwrap();

        assert_eq!(decoded, query);
    }

    #[test]
    fn encoding_omits_retired_visibility_flag() {
        let json = serde_json::to_value(test_data::query()).unwrap();

        assert!(json.get("isVisible").is_none());
    }

    #[test]
    fn decoding_legacy_json_ignores_retired_keys_and_fills_defaults() {
        // Display and notification toggles and symbolName left in the old stored format are skipped
        let legacy = r#"
        {"id": "00000000-0000-0000-0000-000000000001", "name": "旧クエリ",
         "query": "is:open is:pr author:@me", "symbolName": "flag",
         "isVisible": false,
         "notifyOnNewMatch": true, "notifyOnCIChange": false,
         "notifyOnReviewDecision": false, "includeInBadge": true}
        "#;

        let decoded: QueryConfig = serde_json::from_str(legacy).unwrap();

        assert_eq!(decoded.name, "旧クエリ");
        assert_eq!(
            decoded.host_id, None,
            "hostIDなしの旧データはgithub.com(None)扱い"
        );
        assert_eq!(
            decoded.channel_id,
            ChannelConfig::MUTED_CHANNEL_ID,
            "channelIDなしの旧データ(旧・未所属)は通知なしチャンネルへ移行"
        );
    }

    #[test]
    fn decoding_json_without_retired_toggle_keys() {
        // Data stored in Phase 16 or later has no keys for the three notification toggles or the badge toggle
        let json = r#"
        {"id": "00000000-0000-0000-0000-000000000001", "name": "新形式",
         "query": "is:open is:pr author:@me"}
        "#;

        let decoded: QueryConfig = serde_json::from_str(json).unwrap();

        assert_eq!(decoded.name, "新形式");
        assert_eq!(decoded.channel_id, ChannelConfig::MUTED_CHANNEL_ID);
    }

    #[test]
    fn decoding_null_channel_id_falls_back_to_muted_channel() {
        // An unaffiliated query from Phase 16 is stored with channelID: null
        let json = r#"
        {"id": "00000000-0000-0000-0000-000000000001", "name": "旧・未所属",
         "query": "is:open is:pr author:@me", "channelID": null}
        "#;

        let decoded: QueryConfig = serde_json::from_str(json).unwrap();

        assert_eq!(decoded.channel_id, ChannelConfig::MUTED_CHANNEL_ID);
    }

    #[test]
    fn presets_have_fixed_ids() {
        let ids: Vec<String> = QueryConfigStore::presets(&crate::test_support::ja_names())
            .iter()
            .map(|query| query.id.to_string())
            .collect();

        assert_eq!(
            ids,
            [
                "9DA9DE28-0000-4000-8000-000000000001",
                "9DA9DE28-0000-4000-8000-000000000002",
                "9DA9DE28-0000-4000-8000-000000000003",
            ]
        );
    }

    #[test]
    fn presets_channel_affiliation() {
        let presets = QueryConfigStore::presets(&crate::test_support::ja_names());

        assert_eq!(
            presets[0].channel_id,
            ChannelConfig::DEFAULT_CHANNEL_ID,
            "レビュー依頼はデフォルトチャンネル所属"
        );
        assert_eq!(
            presets[1].channel_id,
            ChannelConfig::MUTED_CHANNEL_ID,
            "自分のPRは通知なしチャンネル所属"
        );
        assert_eq!(
            presets[2].channel_id,
            ChannelConfig::MUTED_CHANNEL_ID,
            "アサインissueは通知なしチャンネル所属"
        );
    }

    /// When a channel is deleted, its queries move to the destination channel
    mod channel_reassign {
        use super::*;

        const CHANNEL_A: ChannelId = ChannelId::from_u128(0x0000000A_0000_0000_0000_000000000000);
        const CHANNEL_B: ChannelId = ChannelId::from_u128(0x0000000B_0000_0000_0000_000000000000);
        const CHANNEL_C: ChannelId = ChannelId::from_u128(0x0000000C_0000_0000_0000_000000000000);

        /// Each query gets a different id (to verify with the set of `id`s that none is added or removed)
        fn query(index: u128, name: &str, channel_id: ChannelId) -> QueryConfig {
            QueryConfig::new(QueryId::from_u128(index), name, "is:open", channel_id)
        }

        fn names_in(channel_id: ChannelId, queries: &[QueryConfig]) -> Vec<&str> {
            queries
                .iter()
                .filter(|query| query.channel_id == channel_id)
                .map(|query| query.name.as_str())
                .collect()
        }

        #[test]
        fn moves_members_to_end_of_destination_keeping_order() {
            let queries = vec![
                query(1, "a1", CHANNEL_A),
                query(2, "b1", CHANNEL_B),
                query(3, "c1", CHANNEL_C),
                query(4, "a2", CHANNEL_A),
                query(5, "b2", CHANNEL_B),
            ];

            let result = reassigning_channel(&queries, CHANNEL_B, CHANNEL_A);

            // Display order within a channel = the stored order filtered to that channel.
            // Moved queries go at the end of the destination channel and keep their original relative order
            assert_eq!(names_in(CHANNEL_A, &result), ["a1", "a2", "b1", "b2"]);
            // The order in other channels does not change
            assert_eq!(names_in(CHANNEL_C, &result), ["c1"]);
            // No queries remain in the channel being deleted
            assert!(result.iter().all(|query| query.channel_id != CHANNEL_B));
            // No queries are added or removed
            let ids = |queries: &[QueryConfig]| {
                let mut ids: Vec<QueryId> = queries.iter().map(|query| query.id).collect();
                ids.sort();
                ids
            };
            assert_eq!(ids(&result), ids(&queries));
        }

        #[test]
        fn appends_to_end_when_destination_has_no_queries() {
            let queries = vec![
                query(1, "a1", CHANNEL_A),
                query(2, "b1", CHANNEL_B),
                query(3, "a2", CHANNEL_A),
            ];

            let result = reassigning_channel(&queries, CHANNEL_B, CHANNEL_C);

            assert_eq!(names_in(CHANNEL_C, &result), ["b1"]);
            assert_eq!(names_in(CHANNEL_A, &result), ["a1", "a2"]);
            // If the destination has no queries, they go at the end of the whole list
            assert_eq!(result.last().map(|query| query.name.as_str()), Some("b1"));
        }

        #[test]
        fn returns_unchanged_when_source_has_no_queries() {
            let queries = vec![query(1, "a1", CHANNEL_A), query(2, "c1", CHANNEL_C)];

            assert_eq!(reassigning_channel(&queries, CHANNEL_B, CHANNEL_A), queries);
        }
    }
}

#[cfg(test)]
mod preset_saving_tests {
    use super::*;
    use crate::kv_store::MemoryStore;

    #[test]
    fn unreadable_saved_data_is_not_overwritten_by_the_presets() {
        let memory = Arc::new(MemoryStore::new());
        memory.set("sections.v1", "not json");
        let store = QueryConfigStore::new(memory.clone());

        let queries = store.load(&crate::test_support::ja_names());

        assert_eq!(queries.len(), 3);
        assert_eq!(memory.get("sections.v1").as_deref(), Some("not json"));
    }
}
