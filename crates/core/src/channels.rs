//! Channel definitions and their persistence.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::ids::ChannelId;
use crate::kv_store::KeyValueStore;
use crate::locale::InitialNames;

/// The unit that is the outlet for the menu bar display and macOS notifications.
/// Items and diff events that match a query are routed to the channel it belongs to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", from = "ChannelConfigWire")]
pub struct ChannelConfig {
    pub id: ChannelId,
    pub name: String,
    /// The icon used for the menu bar segment (an SF Symbol name)
    pub symbol_name: String,
    /// Shows a segment (icon + count) in the menu bar. Off = notifications only
    pub shows_in_menu_bar: bool,
    /// Notifies when a new item matches a query
    pub notify_on_new_match: bool,
    /// Notifies on check failure and recovery
    #[serde(rename = "notifyOnCIChange")]
    pub notify_on_ci_change: bool,
    /// Notifies on approval and requested changes
    pub notify_on_review_decision: bool,
    /// Notifies on a new comment (a conversation comment or a review submission)
    pub notify_on_new_comment: bool,
}

/// For reading `ChannelConfig`. Fills in missing keys here
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChannelConfigWire {
    id: ChannelId,
    name: String,
    symbol_name: String,
    shows_in_menu_bar: bool,
    notify_on_new_match: bool,
    #[serde(rename = "notifyOnCIChange")]
    notify_on_ci_change: bool,
    notify_on_review_decision: bool,
    notify_on_new_comment: Option<bool>,
}

impl From<ChannelConfigWire> for ChannelConfig {
    fn from(wire: ChannelConfigWire) -> Self {
        Self {
            id: wire.id,
            name: wire.name,
            symbol_name: wire.symbol_name,
            shows_in_menu_bar: wire.shows_in_menu_bar,
            notify_on_new_match: wire.notify_on_new_match,
            notify_on_ci_change: wire.notify_on_ci_change,
            notify_on_review_decision: wire.notify_on_review_decision,
            // Data saved before notifyOnNewComment (Phase 18) was introduced has no such key, so it is OFF (the default).
            // If a missing key made the whole decode fail, the channel definitions would be reset entirely
            notify_on_new_comment: wire.notify_on_new_comment.unwrap_or(false),
        }
    }
}

impl ChannelConfig {
    pub const DEFAULT_SYMBOL_NAME: &'static str = "tray.full";

    pub const DEFAULT_CHANNEL_ID: ChannelId =
        ChannelId::from_u128(0x5C7A11E1_0000_4000_8000_000000000001);
    pub const MUTED_CHANNEL_ID: ChannelId =
        ChannelId::from_u128(0x5C7A11E1_0000_4000_8000_000000000002);

    /// Icon, menu bar display and notifications are the defaults (shown, no notifications)
    pub fn new(id: ChannelId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            symbol_name: Self::DEFAULT_SYMBOL_NAME.to_owned(),
            shows_in_menu_bar: true,
            notify_on_new_match: false,
            notify_on_ci_change: false,
            notify_on_review_decision: false,
            notify_on_new_comment: false,
        }
    }

    /// The default channel seeded on first launch. After seeding it is treated as a normal channel,
    /// and it does not come back if deleted (0 channels is allowed. It is also used as the sentinel id for when there is no channel to fall back to
    /// for the selection. See AppState.effectiveSelectedChannelID)
    pub fn default_channel(names: &InitialNames) -> Self {
        Self {
            notify_on_new_match: true,
            ..Self::new(Self::DEFAULT_CHANNEL_ID, &names.default_channel)
        }
    }

    /// The "no notifications" default channel. A place for queries that only need checking in the app and need no notifications
    /// (the migration target for the old "unassigned"). It is filled in only once at the first seed, and does not come back if the user deletes it.
    pub fn muted_channel(names: &InitialNames) -> Self {
        Self {
            symbol_name: "bell.slash".to_owned(),
            shows_in_menu_bar: false,
            ..Self::new(Self::MUTED_CHANNEL_ID, &names.muted_channel)
        }
    }
}

/// Persistence of channel definitions. The order is the menu bar segment order.
pub struct ChannelConfigStore {
    store: Arc<dyn KeyValueStore>,
}

impl ChannelConfigStore {
    const KEY: &'static str = "channels.v1";
    /// Whether the "no notifications" channel has been seeded. Filled in only once, and later deletion is respected
    const MUTED_SEEDED_KEY: &'static str = "channels.v1.mutedSeeded";

    pub fn new(store: Arc<dyn KeyValueStore>) -> Self {
        Self { store }
    }

    /// Both default channels are filled in only once. The default channel is added on the first launch when no stored data exists,
    /// and the "no notifications" channel is added at the end based on the first-seed flag. After that both respect deletion,
    /// and 0 channels or all channels hidden are allowed (in the menu bar, the fallback icon for when there is nothing to badge
    /// keeps it reachable. See MenuBarLabel.render).
    ///
    /// Seeded channels are saved, so the name stays in the language at the time of seeding (it does not change when the language changes)
    pub fn load(&self, names: &InitialNames) -> Vec<ChannelConfig> {
        let mut channels: Vec<ChannelConfig> = Vec::new();
        let stored = self.store.get(Self::KEY);
        if let Some(decoded) = stored
            .as_deref()
            .and_then(|json| serde_json::from_str(json).ok())
        {
            channels = decoded;
        }
        if stored.is_none() {
            channels = vec![ChannelConfig::default_channel(names)];
        }
        if self.store.get(Self::MUTED_SEEDED_KEY).as_deref() != Some("true") {
            if !channels
                .iter()
                .any(|channel| channel.id == ChannelConfig::MUTED_CHANNEL_ID)
            {
                channels.push(ChannelConfig::muted_channel(names));
            }
            // If the seed is not saved it is lost at the next load (only the flag is set and nothing is filled in),
            // so it is persisted on the spot
            self.save(&channels);
            self.store.set(Self::MUTED_SEEDED_KEY, "true");
        }
        channels
    }

    pub fn save(&self, channels: &[ChannelConfig]) {
        if let Ok(json) = serde_json::to_string(channels) {
            self.store.set(Self::KEY, &json);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kv_store::MemoryStore;
    use crate::test_data;

    fn new_store() -> (Arc<MemoryStore>, ChannelConfigStore) {
        let memory = Arc::new(MemoryStore::new());
        let store = ChannelConfigStore::new(memory.clone());
        (memory, store)
    }

    #[test]
    fn load_returns_default_and_muted_channels_when_nothing_saved() {
        let (memory, store) = new_store();

        let channels = store.load(&crate::test_support::ja_names());

        assert_eq!(
            channels,
            vec![
                ChannelConfig::default_channel(&crate::test_support::ja_names()),
                ChannelConfig::muted_channel(&crate::test_support::ja_names())
            ]
        );
        // The ids do not change between calls
        assert_eq!(channels, store.load(&crate::test_support::ja_names()));
        // The seed is persisted and kept even when another instance loads
        assert_eq!(
            ChannelConfigStore::new(memory).load(&crate::test_support::ja_names()),
            channels
        );
    }

    #[test]
    fn default_channel_initial_values() {
        let channel = ChannelConfig::default_channel(&crate::test_support::ja_names());

        assert_eq!(channel.name, "デフォルト");
        assert_eq!(channel.symbol_name, "tray.full");
        assert!(channel.shows_in_menu_bar);
        assert!(channel.notify_on_new_match);
        assert!(!channel.notify_on_ci_change);
        assert!(!channel.notify_on_review_decision);
    }

    #[test]
    fn muted_channel_initial_values() {
        let channel = ChannelConfig::muted_channel(&crate::test_support::ja_names());

        assert_eq!(channel.name, "通知なし");
        assert_eq!(channel.symbol_name, "bell.slash");
        assert!(!channel.shows_in_menu_bar);
        assert!(!channel.notify_on_new_match);
        assert!(!channel.notify_on_ci_change);
        assert!(!channel.notify_on_review_decision);
    }

    #[test]
    fn load_seeds_muted_channel_at_tail_for_legacy_data() {
        let (_, store) = new_store();
        let custom = test_data::channel();
        // Data from before Phase 17: mutedChannel does not exist
        store.save(&[
            ChannelConfig::default_channel(&crate::test_support::ja_names()),
            custom.clone(),
        ]);

        let loaded = store.load(&crate::test_support::ja_names());

        // mutedChannel is filled in at the end
        assert_eq!(
            loaded,
            vec![
                ChannelConfig::default_channel(&crate::test_support::ja_names()),
                custom,
                ChannelConfig::muted_channel(&crate::test_support::ja_names())
            ]
        );
    }

    #[test]
    fn deleted_muted_channel_is_not_resurrected() {
        let (_, store) = new_store();
        let custom = test_data::channel();
        let _ = store.load(&crate::test_support::ja_names()); // Seed (the flag is set)

        store.save(&[
            ChannelConfig::default_channel(&crate::test_support::ja_names()),
            custom.clone(),
        ]); // The user deletes mutedChannel

        assert_eq!(
            store.load(&crate::test_support::ja_names()),
            vec![
                ChannelConfig::default_channel(&crate::test_support::ja_names()),
                custom
            ],
            "削除されたmutedChannelは復活しない"
        );
    }

    #[test]
    fn save_then_load_round_trips_including_order() {
        let (_, store) = new_store();
        let channels = vec![
            ChannelConfig {
                name: "CI監視".to_owned(),
                ..test_data::channel()
            },
            ChannelConfig::muted_channel(&crate::test_support::ja_names()),
            ChannelConfig::default_channel(&crate::test_support::ja_names()),
        ];

        store.save(&channels);

        // The order (= the menu bar segment order) is saved. Seeding does not move an existing mutedChannel
        assert_eq!(store.load(&crate::test_support::ja_names()), channels);
    }

    #[test]
    fn deleted_default_channel_is_not_resurrected() {
        let (_, store) = new_store();
        let custom = test_data::channel();

        store.save(std::slice::from_ref(&custom)); // Stored data in which the default channel has been deleted

        assert_eq!(
            store.load(&crate::test_support::ja_names()),
            vec![
                custom,
                ChannelConfig::muted_channel(&crate::test_support::ja_names())
            ],
            "削除されたデフォルトチャンネルは復活しない"
        );
    }

    #[test]
    fn load_allows_empty_channels() {
        let (_, store) = new_store();
        let _ = store.load(&crate::test_support::ja_names()); // Seed (the flag is set)

        store.save(&[]); // The user deletes all channels

        assert_eq!(
            store.load(&crate::test_support::ja_names()),
            Vec::<ChannelConfig>::new(),
            "チャンネル0件は許容され、規定チャンネルは復活しない"
        );
    }

    #[test]
    fn load_keeps_all_channels_hidden_as_saved() {
        let (_, store) = new_store();
        let default_channel = ChannelConfig {
            shows_in_menu_bar: false,
            ..ChannelConfig::default_channel(&crate::test_support::ja_names())
        };
        let custom = ChannelConfig {
            shows_in_menu_bar: false,
            ..test_data::channel()
        };

        store.save(&[default_channel, custom]);
        let loaded = store.load(&crate::test_support::ja_names());

        // All channels hidden is also kept as saved (the menu bar is protected by the fallback icon)
        assert!(!loaded[0].shows_in_menu_bar);
        assert!(!loaded[1].shows_in_menu_bar);
    }

    #[test]
    fn channel_codable_round_trip() {
        let channel = ChannelConfig {
            shows_in_menu_bar: false,
            notify_on_ci_change: false,
            notify_on_new_comment: true,
            ..test_data::channel()
        };

        let json = serde_json::to_string(&channel).unwrap();
        let decoded: ChannelConfig = serde_json::from_str(&json).unwrap();

        assert_eq!(decoded, channel);
    }

    #[test]
    fn decoding_legacy_json_without_new_comment_toggle() {
        // Data from before Phase 18 has no notifyOnNewComment key
        let legacy = r#"
        {"id": "CCCCCCCC-0000-4000-8000-000000000001", "name": "仕事",
         "symbolName": "tray.full", "showsInMenuBar": true,
         "notifyOnNewMatch": true, "notifyOnCIChange": true, "notifyOnReviewDecision": false}
        "#;

        let decoded: ChannelConfig = serde_json::from_str(legacy).unwrap();

        assert_eq!(decoded.name, "仕事");
        assert!(
            !decoded.notify_on_new_comment,
            "キーなしはOFF(既定値)で補完される"
        );
        assert!(decoded.notify_on_ci_change, "既存キーは通常通り読める");
    }

    #[test]
    fn built_in_channels_default_new_comment_off() {
        assert!(
            !ChannelConfig::default_channel(&crate::test_support::ja_names()).notify_on_new_comment
        );
        assert!(
            !ChannelConfig::muted_channel(&crate::test_support::ja_names()).notify_on_new_comment
        );
    }
}
