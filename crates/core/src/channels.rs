//! チャンネル定義とその永続化。

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::ids::ChannelId;
use crate::kv_store::KeyValueStore;
use crate::locale::InitialNames;

/// メニューバー表示とmacOS通知の出口となる単位。
/// クエリにマッチしたアイテム・差分イベントは所属チャンネルへルーティングされる。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", from = "ChannelConfigWire")]
pub struct ChannelConfig {
    pub id: ChannelId,
    pub name: String,
    /// メニューバーのセグメントに使うアイコン(SF Symbol名)
    pub symbol_name: String,
    /// メニューバーにセグメント(アイコン+件数)を表示する。オフ = 通知専用
    pub shows_in_menu_bar: bool,
    /// 新しくクエリにマッチしたら通知
    pub notify_on_new_match: bool,
    /// チェック失敗・回復で通知
    #[serde(rename = "notifyOnCIChange")]
    pub notify_on_ci_change: bool,
    /// 承認・要修正で通知
    pub notify_on_review_decision: bool,
    /// 新しいコメント(会話・レビュー提出)で通知
    pub notify_on_new_comment: bool,
}

/// `ChannelConfig` の読み込み用。キー欠落の補完をここで行う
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
            // notifyOnNewComment(Phase 18)導入以前の保存データにはキーがないため、OFF(既定値)とする。
            // キー欠落でデコード全体を失敗させると、チャンネル定義が丸ごと初期化されてしまう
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

    /// アイコン・メニューバー表示・通知は既定値(表示する・通知なし)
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

    /// 初回起動時にシードされる規定チャンネル。シード後は通常のチャンネルとして扱い、
    /// 削除した場合は復活しない(チャンネル0件も許容する。選択の読み替え先が存在しない場合の
    /// 番兵idとしても使う。AppState.effectiveSelectedChannelIDを参照)
    pub fn default_channel(names: &InitialNames) -> Self {
        Self {
            notify_on_new_match: true,
            ..Self::new(Self::DEFAULT_CHANNEL_ID, &names.default_channel)
        }
    }

    /// 「通知なし」規定チャンネル。アプリ内で確認するのみで通知が不要なクエリの受け皿
    /// (旧「未所属」の移行先)。補完は初回シードの一度だけで、ユーザーが削除した場合は復活しない。
    pub fn muted_channel(names: &InitialNames) -> Self {
        Self {
            symbol_name: "bell.slash".to_owned(),
            shows_in_menu_bar: false,
            ..Self::new(Self::MUTED_CHANNEL_ID, &names.muted_channel)
        }
    }
}

/// チャンネル定義の永続化。並び順はメニューバーのセグメント順。
pub struct ChannelConfigStore {
    store: Arc<dyn KeyValueStore>,
}

impl ChannelConfigStore {
    const KEY: &'static str = "channels.v1";
    /// 「通知なし」チャンネルをシード済みか。一度だけ補完し、以後は削除を尊重する
    const MUTED_SEEDED_KEY: &'static str = "channels.v1.mutedSeeded";

    pub fn new(store: Arc<dyn KeyValueStore>) -> Self {
        Self { store }
    }

    /// 規定チャンネルの補完はどちらも一度だけ行う。デフォルトチャンネルは保存データが存在しない初回に、
    /// 「通知なし」チャンネルは初回シードフラグに基づいて末尾に追加する。以後はどちらも削除を尊重し、
    /// チャンネル0件・全チャンネル非表示も許容する(メニューバーでは、バッジ対象が存在しない場合の
    /// フォールバックアイコンが到達性を守る。MenuBarLabel.renderを参照)。
    ///
    /// シードしたチャンネルは保存するため、名前はシードした時点の言語のまま残る(言語を変えても変わらない)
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
            // シードを保存しないと次回のloadで失われる(フラグのみ立ち、補完もされない)ため、
            // この場で永続化する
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
        // idは呼び出しごとに変わらない
        assert_eq!(channels, store.load(&crate::test_support::ja_names()));
        // シードは永続化され、別インスタンスのloadでも維持される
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
        // Phase 17以前の保存データ: mutedChannel が存在しない
        store.save(&[
            ChannelConfig::default_channel(&crate::test_support::ja_names()),
            custom.clone(),
        ]);

        let loaded = store.load(&crate::test_support::ja_names());

        // mutedChannelは末尾に補完される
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
        let _ = store.load(&crate::test_support::ja_names()); // シード(フラグが立つ)

        store.save(&[
            ChannelConfig::default_channel(&crate::test_support::ja_names()),
            custom.clone(),
        ]); // ユーザーがmutedChannelを削除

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

        // 並び順(=メニューバーのセグメント順)が保存される。シードは既存のmutedChannelを動かさない
        assert_eq!(store.load(&crate::test_support::ja_names()), channels);
    }

    #[test]
    fn deleted_default_channel_is_not_resurrected() {
        let (_, store) = new_store();
        let custom = test_data::channel();

        store.save(std::slice::from_ref(&custom)); // デフォルトチャンネルが削除済みの保存データ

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
        let _ = store.load(&crate::test_support::ja_names()); // シード(フラグが立つ)

        store.save(&[]); // ユーザーが全チャンネルを削除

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

        // 全チャンネル非表示も保存どおり(メニューバーはフォールバックアイコンが守る)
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
        // Phase 18以前の保存データには notifyOnNewComment キーがない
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
