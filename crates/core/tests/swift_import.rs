//! Swift版のUserDefaultsにある値(plistの型のまま)を取り込み、`Core::new` が読み戻せることを確かめる。
//!
//! 値は `swift_compat.rs` と同じく、Swift版の `JSONEncoder` の出力の形をした架空のもので、実データは含まない。

use patrol_core::locale::{InitialNames, Locale};
use std::collections::BTreeMap;
use std::sync::Arc;

use chrono::{TimeZone, Utc};
use patrol_core::ids::SequentialIdGenerator;
use patrol_core::kv_store::{KeyValueStore, MemoryStore};
use patrol_core::swift_import::{
    import_on_first_launch, ImportOutcome, PlistNumber, PlistValue, PreferencesSource, MARKER_KEY,
};
use patrol_core::timeline::TimelineStore;
use patrol_core::Core;

const CHANNELS_V1: &str = r#"[{"notifyOnReviewDecision":false,"showsInMenuBar":true,"notifyOnNewComment":false,"notifyOnCIChange":false,"id":"5C7A11E1-0000-4000-8000-000000000001","name":"デフォルト","notifyOnNewMatch":true,"symbolName":"tray.full"},{"notifyOnCIChange":false,"symbolName":"bell.slash","notifyOnNewMatch":false,"notifyOnReviewDecision":false,"showsInMenuBar":false,"name":"通知なし","id":"5C7A11E1-0000-4000-8000-000000000002","notifyOnNewComment":false},{"notifyOnCIChange":true,"notifyOnNewMatch":true,"notifyOnNewComment":true,"id":"CCCCCCCC-0000-4000-8000-000000000001","name":"仕事","symbolName":"flag","showsInMenuBar":true,"notifyOnReviewDecision":false}]"#;

const SECTIONS_V1: &str = r#"[{"id":"9DA9DE28-0000-4000-8000-000000000001","name":"レビュー依頼","channelID":"5C7A11E1-0000-4000-8000-000000000001","query":"is:open is:pr review-requested:@me"},{"id":"9DA9DE28-0000-4000-8000-000000000002","query":"is:open is:pr author:@me","name":"自分のPR","channelID":"5C7A11E1-0000-4000-8000-000000000002"},{"name":"アサインissue","query":"is:open is:issue assignee:@me","id":"9DA9DE28-0000-4000-8000-000000000003","channelID":"5C7A11E1-0000-4000-8000-000000000002"},{"name":"GHES","hostID":"AAAAAAAA-0000-4000-8000-000000000001","channelID":"CCCCCCCC-0000-4000-8000-000000000001","query":"is:open is:pr label:need_review","id":"00000000-0000-0000-0000-0000000000AB"}]"#;

const HOSTS_V1: &str = r#"[{"hostname":"github.com","pollInterval":60,"id":"9DA9DE28-0001-4000-8000-000000000001"},{"hostname":"ghes.example.com","pollInterval":300,"id":"AAAAAAAA-0000-4000-8000-000000000001"},{"hostname":"ghes2.example.com:8443","pollInterval":90.5,"id":"BBBBBBBB-0000-4000-8000-000000000002"}]"#;

const SNAPSHOT: &str = r#"{"hostIssues":[{"hostID":"9DA9DE28-0001-4000-8000-000000000001","hostname":"github.com","message":"接続エラー"}],"queries":[{"id":"9DA9DE28-0000-4000-8000-000000000001","items":[{"type":"pullRequest","value":{"checks":[{"name":"build \/ test","state":"failure","url":"https:\/\/github.com\/octocat\/hello\/actions\/runs\/1"},{"name":"lint","state":"success"}],"title":"Fix the bug","checksTotalCount":3,"latestComment":{"url":"https:\/\/github.com\/octocat\/hello\/pull\/12#issuecomment-1","createdAt":721692900.25,"excerpt":"nice work","isMine":false,"id":"IC_1","author":"alice"},"labels":[{"name":"bug","colorHex":"d73a4a"}],"updatedAt":721692800.25,"id":"PR_1","repository":"octocat\/hello","ciState":"FAILURE","reviewers":[{"avatarURL":"https:\/\/avatars.githubusercontent.com\/u/1","state":"changesRequested","login":"bob"},{"state":"requested","login":"carol"}],"url":"https:\/\/github.com\/octocat\/hello\/pull\/12","number":12,"reviewDecision":"CHANGES_REQUESTED","isDraft":false}},{"type":"issue","value":{"url":"https:\/\/github.com\/octocat\/hello\/issues\/34","repository":"octocat\/hello","labels":[],"updatedAt":721692800.25,"number":34,"title":"Broken","id":"I_1"}}]},{"errorMessage":"検索式が不正です","id":"9DA9DE28-0000-4000-8000-000000000002","items":[]}]}"#;

const TIMELINE_V1: &str = r#"[{"id":"EEEEEEEE-0000-4000-8000-000000000002","occurredAt":721692900.5,"repository":"octocat\/hello","title":"Fix the bug","kind":"ciFailed","failedCheckCount":1,"url":"https:\/\/github.com\/octocat\/hello\/pull\/12","number":12,"queryID":"9DA9DE28-0000-4000-8000-000000000001"},{"id":"EEEEEEEE-0000-4000-8000-000000000001","occurredAt":721692800.5,"repository":"octocat\/hello","title":"Broken","kind":"newMatch","url":"https:\/\/github.com\/octocat\/hello\/issues\/34","number":34,"queryID":"9DA9DE28-0000-4000-8000-000000000001"}]"#;

/// UserDefaultsにあるのと同じ型(JSONは `Data`、IDは文字列、幅は実数、フラグは真偽値)で値を持つ
struct SwiftDefaults(BTreeMap<&'static str, PlistValue>);

impl PreferencesSource for SwiftDefaults {
    fn keys(&self) -> Vec<String> {
        self.0.keys().map(|key| (*key).to_owned()).collect()
    }

    fn value(&self, key: &str) -> Option<PlistValue> {
        self.0.get(key).cloned()
    }
}

fn data(json: &str) -> PlistValue {
    PlistValue::Data(json.as_bytes().to_vec())
}

fn swift_defaults() -> SwiftDefaults {
    SwiftDefaults(BTreeMap::from([
        ("channels.v1", data(CHANNELS_V1)),
        ("channels.v1.mutedSeeded", PlistValue::Bool(true)),
        ("sections.v1", data(SECTIONS_V1)),
        ("hosts.v1", data(HOSTS_V1)),
        ("timeline.v1", data(TIMELINE_V1)),
        ("snapshot.v1", data(SNAPSHOT)),
        (
            "selectedChannelID",
            PlistValue::String("CCCCCCCC-0000-4000-8000-000000000001".to_owned()),
        ),
        (
            "collapsedSections",
            PlistValue::Array(vec![PlistValue::String(
                "9DA9DE28-0000-4000-8000-000000000002".to_owned(),
            )]),
        ),
        ("sidebarWidth", PlistValue::Number(PlistNumber::Real(200.0))),
        ("rightPaneVisible", PlistValue::Bool(true)),
        // OSのキーは取り込まない
        (
            "AppleShowScrollBars",
            PlistValue::String("WhenScrolling".to_owned()),
        ),
    ]))
}

fn core_on(store: &Arc<MemoryStore>) -> Core {
    Core::new(
        store.clone(),
        Box::new(|| Utc.timestamp_opt(1_800_000_000, 0).unwrap()),
        Box::new(SequentialIdGenerator::new()),
        Locale::Ja,
        |_| InitialNames {
            default_channel: "デフォルト".to_owned(),
            muted_channel: "通知なし".to_owned(),
            review_requests: "レビュー依頼".to_owned(),
            my_pull_requests: "自分のPR".to_owned(),
            assigned_issues: "アサインissue".to_owned(),
        },
    )
}

#[test]
fn the_core_reads_back_what_was_imported() {
    let store = Arc::new(MemoryStore::new());

    let outcome = import_on_first_launch(&swift_defaults(), store.as_ref());
    assert!(matches!(outcome, ImportOutcome::Imported(report) if report.imported == 10));
    let mut core = core_on(&store);

    // チャンネル(3つ。補完で増えない)と選択
    let view = core.view();
    let channels: Vec<_> = view
        .sidebar
        .groups
        .iter()
        .filter_map(|group| group.channel.as_ref().map(|channel| (group, channel)))
        .collect();
    let names: Vec<&str> = channels.iter().map(|(_, c)| c.name.as_str()).collect();
    assert_eq!(names, ["デフォルト", "通知なし", "仕事"]);
    let selected: Vec<&str> = channels
        .iter()
        .filter(|(group, _)| group.selected)
        .map(|(_, channel)| channel.name.as_str())
        .collect();
    assert_eq!(selected, ["仕事"]);
    // 前回のスナップショット(デフォルトチャンネルのクエリに2件)
    let default_count: usize = channels[0].0.queries.iter().map(|q| q.count).sum();
    assert_eq!(default_count, 2);
    // クエリ(4つ)とホスト(3つ)
    let input = core.begin_tick();
    assert_eq!(input.configs.len(), 4);
    assert_eq!(input.hosts.len(), 3);
    // タイムライン(2件、新しい順)
    let events = TimelineStore::new(store.clone()).load();
    assert_eq!(events.len(), 2);
    assert!(events[0].occurred_at > events[1].occurred_at);
}

#[test]
fn the_selected_channel_and_collapsed_sections_survive_the_import() {
    let store = Arc::new(MemoryStore::new());
    import_on_first_launch(&swift_defaults(), store.as_ref());

    assert_eq!(
        store.get("selectedChannelID").as_deref(),
        Some(r#""CCCCCCCC-0000-4000-8000-000000000001""#)
    );
    assert_eq!(
        store.get("collapsedSections").as_deref(),
        Some(r#"["9DA9DE28-0000-4000-8000-000000000002"]"#)
    );
    let core = core_on(&store);
    assert_eq!(
        core.view().sidebar.groups.iter().position(|g| g.selected),
        Some(2)
    );
    // 起動してもう一度取り込んでも、何も変わらない
    let before = store.get("channels.v1");
    assert_eq!(
        import_on_first_launch(&swift_defaults(), store.as_ref()),
        ImportOutcome::AlreadyImported
    );
    assert_eq!(store.get("channels.v1"), before);
    assert_eq!(store.get(MARKER_KEY).as_deref(), Some("true"));
}
