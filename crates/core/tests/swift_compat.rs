//! Has the Rust version's store read the stored-format JSON that the Swift version wrote, through `KeyValueStore`.
//!
//! The JSON is the actual output of the Swift version's `JSONEncoder` (including key order, the `\/` escape, and `60` for `pollInterval`).
//! The values are made up and contain no real data.

use patrol_core::locale::InitialNames;
use std::sync::Arc;

use patrol_core::channels::{ChannelConfig, ChannelConfigStore};
use patrol_core::hosts::{GitHubHost, HostStore};
use patrol_core::ids::{ChannelId, HostId, QueryId};
use patrol_core::kv_store::{KeyValueStore, MemoryStore};
use patrol_core::models::{
    CheckState, CiState, HostErrorKind, QueryError, ReviewDecision, Snapshot, WorkItem,
};
use patrol_core::queries::QueryConfigStore;

const CHANNELS_V1: &str = r#"[{"notifyOnReviewDecision":false,"showsInMenuBar":true,"notifyOnNewComment":false,"notifyOnCIChange":false,"id":"5C7A11E1-0000-4000-8000-000000000001","name":"デフォルト","notifyOnNewMatch":true,"symbolName":"tray.full"},{"notifyOnCIChange":false,"symbolName":"bell.slash","notifyOnNewMatch":false,"notifyOnReviewDecision":false,"showsInMenuBar":false,"name":"通知なし","id":"5C7A11E1-0000-4000-8000-000000000002","notifyOnNewComment":false},{"notifyOnCIChange":true,"notifyOnNewMatch":true,"notifyOnNewComment":true,"id":"CCCCCCCC-0000-4000-8000-000000000001","name":"仕事","symbolName":"flag","showsInMenuBar":true,"notifyOnReviewDecision":false}]"#;

const SECTIONS_V1: &str = r#"[{"id":"9DA9DE28-0000-4000-8000-000000000001","name":"レビュー依頼","channelID":"5C7A11E1-0000-4000-8000-000000000001","query":"is:open is:pr review-requested:@me"},{"id":"9DA9DE28-0000-4000-8000-000000000002","query":"is:open is:pr author:@me","name":"自分のPR","channelID":"5C7A11E1-0000-4000-8000-000000000002"},{"name":"アサインissue","query":"is:open is:issue assignee:@me","id":"9DA9DE28-0000-4000-8000-000000000003","channelID":"5C7A11E1-0000-4000-8000-000000000002"},{"name":"GHES","hostID":"AAAAAAAA-0000-4000-8000-000000000001","channelID":"CCCCCCCC-0000-4000-8000-000000000001","query":"is:open is:pr label:need_review","id":"00000000-0000-0000-0000-0000000000AB"}]"#;

const HOSTS_V1: &str = r#"[{"hostname":"github.com","pollInterval":60,"id":"9DA9DE28-0001-4000-8000-000000000001"},{"hostname":"ghes.example.com","pollInterval":300,"id":"AAAAAAAA-0000-4000-8000-000000000001"},{"hostname":"ghes2.example.com:8443","pollInterval":90.5,"id":"BBBBBBBB-0000-4000-8000-000000000002"}]"#;

const SNAPSHOT: &str = r#"{"hostIssues":[{"hostID":"9DA9DE28-0001-4000-8000-000000000001","hostname":"github.com","message":"接続エラー"}],"queries":[{"id":"9DA9DE28-0000-4000-8000-000000000001","items":[{"type":"pullRequest","value":{"checks":[{"name":"build \/ test","state":"failure","url":"https:\/\/github.com\/octocat\/hello\/actions\/runs\/1"},{"name":"lint","state":"success"}],"title":"Fix the bug","checksTotalCount":3,"latestComment":{"url":"https:\/\/github.com\/octocat\/hello\/pull\/12#issuecomment-1","createdAt":721692900.25,"excerpt":"nice work","isMine":false,"id":"IC_1","author":"alice"},"labels":[{"name":"bug","colorHex":"d73a4a"}],"updatedAt":721692800.25,"id":"PR_1","repository":"octocat\/hello","ciState":"FAILURE","reviewers":[{"avatarURL":"https:\/\/avatars.githubusercontent.com\/u/1","state":"changesRequested","login":"bob"},{"state":"requested","login":"carol"}],"url":"https:\/\/github.com\/octocat\/hello\/pull\/12","number":12,"reviewDecision":"CHANGES_REQUESTED","isDraft":false}},{"type":"issue","value":{"url":"https:\/\/github.com\/octocat\/hello\/issues\/34","repository":"octocat\/hello","labels":[],"updatedAt":721692800.25,"number":34,"title":"Broken","id":"I_1"}}]},{"errorMessage":"検索式が不正です","id":"9DA9DE28-0000-4000-8000-000000000002","items":[]}]}"#;

fn store_with(entries: &[(&str, &str)]) -> Arc<MemoryStore> {
    let memory = Arc::new(MemoryStore::new());
    for (key, value) in entries {
        memory.set(key, value);
    }
    memory
}

#[test]
fn reads_channels_written_by_the_swift_app() {
    // A bool in the Swift version's UserDefaults is copied as JSON `true`
    let memory = store_with(&[
        ("channels.v1", CHANNELS_V1),
        ("channels.v1.mutedSeeded", "true"),
    ]);

    let channels = ChannelConfigStore::new(memory).load(&ja_names());

    assert_eq!(channels.len(), 3);
    assert_eq!(channels[0], ChannelConfig::default_channel(&ja_names()));
    assert_eq!(channels[1], ChannelConfig::muted_channel(&ja_names()));
    assert_eq!(channels[2].name, "仕事");
    assert_eq!(channels[2].symbol_name, "flag");
    assert!(channels[2].notify_on_ci_change);
    assert!(channels[2].notify_on_new_comment);
    assert!(!channels[2].notify_on_review_decision);
}

#[test]
fn channels_without_the_seeded_flag_keep_their_order_and_get_nothing_twice() {
    // Even if the flag was not copied, nothing is filled in when mutedChannel already exists
    let memory = store_with(&[("channels.v1", CHANNELS_V1)]);
    let store = ChannelConfigStore::new(memory.clone());

    let first = store.load(&ja_names());
    let second = store.load(&ja_names());

    assert_eq!(first.len(), 3);
    assert_eq!(first, second);
    assert_eq!(
        memory.get("channels.v1.mutedSeeded").as_deref(),
        Some("true")
    );
}

#[test]
fn reads_queries_written_by_the_swift_app() {
    let memory = store_with(&[("sections.v1", SECTIONS_V1)]);

    let queries = QueryConfigStore::new(memory).load(&ja_names());

    assert_eq!(queries.len(), 4);
    assert_eq!(
        &queries[..3],
        QueryConfigStore::presets(&ja_names()).as_slice()
    );
    let ghes = &queries[3];
    assert_eq!(ghes.name, "GHES");
    assert_eq!(ghes.search_query, "is:open is:pr label:need_review");
    assert_eq!(
        ghes.host_id,
        HostId::parse("aaaaaaaa-0000-4000-8000-000000000001")
    );
    assert_eq!(
        ghes.channel_id,
        ChannelId::parse("CCCCCCCC-0000-4000-8000-000000000001").unwrap()
    );
    assert_eq!(
        ghes.id,
        QueryId::parse("00000000-0000-0000-0000-0000000000ab").unwrap()
    );
}

#[test]
fn reads_hosts_written_by_the_swift_app() {
    let memory = store_with(&[("hosts.v1", HOSTS_V1)]);

    let hosts = HostStore::new(memory).load();

    let summary: Vec<(&str, f64)> = hosts
        .iter()
        .map(|host| (host.hostname.as_str(), host.poll_interval))
        .collect();
    assert_eq!(
        summary,
        [
            ("github.com", 60.0),
            ("ghes.example.com", 300.0),
            ("ghes2.example.com:8443", 90.5)
        ]
    );
    assert_eq!(hosts[0], GitHubHost::dot_com());
}

#[test]
fn saved_json_keeps_the_swift_keys_uppercase_ids_and_integer_seconds() {
    let memory = store_with(&[("hosts.v1", HOSTS_V1), ("sections.v1", SECTIONS_V1)]);
    let hosts = HostStore::new(memory.clone());
    let queries = QueryConfigStore::new(memory.clone());

    hosts.save(&hosts.load());
    queries.save(&queries.load(&ja_names()));

    let saved_hosts: serde_json::Value =
        serde_json::from_str(&memory.get("hosts.v1").unwrap()).unwrap();
    let original_hosts: serde_json::Value = serde_json::from_str(HOSTS_V1).unwrap();
    assert_eq!(saved_hosts, original_hosts);
    // An integer number of seconds is written as `60`, not `60.0` (the same as the Swift output)
    assert!(memory
        .get("hosts.v1")
        .unwrap()
        .contains(r#""pollInterval":60}"#));
    let saved_queries: serde_json::Value =
        serde_json::from_str(&memory.get("sections.v1").unwrap()).unwrap();
    let original_queries: serde_json::Value = serde_json::from_str(SECTIONS_V1).unwrap();
    assert_eq!(saved_queries, original_queries);
    // UUIDs in the stored JSON are written back in uppercase, even if they were lowercase when read
    assert!(memory
        .get("sections.v1")
        .unwrap()
        .contains("00000000-0000-0000-0000-0000000000AB"));
}

#[test]
fn reads_the_snapshot_written_by_the_swift_app() {
    let snapshot: Snapshot = serde_json::from_str(SNAPSHOT).unwrap();

    assert_eq!(snapshot.queries.len(), 2);
    assert_eq!(snapshot.host_issues[0].kind, HostErrorKind::Network);
    assert_eq!(
        snapshot.queries[1].error,
        Some(QueryError::Search {
            message: "検索式が不正です".to_owned()
        })
    );
    let WorkItem::PullRequest(pr) = &snapshot.queries[0].items[0] else {
        panic!("先頭はPR");
    };
    assert_eq!(pr.ci_state, CiState::Failure);
    assert_eq!(pr.review_decision, ReviewDecision::ChangesRequested);
    assert_eq!(pr.checks[0].state, CheckState::Failure);
    assert_eq!(pr.checks[1].url, None);
    assert_eq!(pr.checks_total_count, 3);
    assert_eq!(
        pr.reviewers[0].avatar_url.as_ref().map(url::Url::as_str),
        Some("https://avatars.githubusercontent.com/u/1")
    );
    // Reads a Double of seconds from the reference date (2001-01-01) as Unix time (including 0.25 seconds)
    assert_eq!(pr.updated_at.timestamp(), 1_700_000_000);
    assert_eq!(pr.updated_at.timestamp_subsec_millis(), 250);
    let comment = pr.latest_comment.as_ref().unwrap();
    assert_eq!(comment.created_at.timestamp(), 1_700_000_100);
    assert!(snapshot.queries[0].items[1].pull_request().is_none());

    // Reading again what the Rust version wrote (dates in ISO 8601) gives the same result
    let rewritten = serde_json::to_string(&snapshot).unwrap();
    assert!(rewritten.contains("2023-11-14T22:13:20.250Z"));
    assert_eq!(
        serde_json::from_str::<Snapshot>(&rewritten).unwrap(),
        snapshot
    );
}

#[test]
fn legacy_defaults_still_apply_through_the_stores() {
    // Old stored form: no notifyOnNewComment (channel), no hostID or channelID (query), no pollInterval (host)
    let memory = store_with(&[
        (
            "channels.v1",
            r#"[{"id":"CCCCCCCC-0000-4000-8000-000000000001","name":"仕事","symbolName":"tray.full","showsInMenuBar":true,"notifyOnNewMatch":true,"notifyOnCIChange":true,"notifyOnReviewDecision":false}]"#,
        ),
        ("channels.v1.mutedSeeded", "true"),
        (
            "sections.v1",
            r#"[{"id":"00000000-0000-0000-0000-000000000001","name":"旧","query":"is:open","isVisible":true}]"#,
        ),
        (
            "hosts.v1",
            r#"[{"id":"11111111-0000-4000-8000-000000000001","hostname":"ghes.example.com","notifyOnNewNotification":false}]"#,
        ),
    ]);

    let channels = ChannelConfigStore::new(memory.clone()).load(&ja_names());
    let queries = QueryConfigStore::new(memory.clone()).load(&ja_names());
    let hosts = HostStore::new(memory).load();

    assert!(!channels[0].notify_on_new_comment);
    assert_eq!(queries[0].channel_id, ChannelConfig::MUTED_CHANNEL_ID);
    assert_eq!(queries[0].host_id, None);
    assert_eq!(hosts[1].poll_interval, GitHubHost::DEFAULT_POLL_INTERVAL);
}

fn ja_names() -> InitialNames {
    InitialNames {
        default_channel: "デフォルト".to_owned(),
        muted_channel: "通知なし".to_owned(),
        review_requests: "レビュー依頼".to_owned(),
        my_pull_requests: "自分のPR".to_owned(),
        assigned_issues: "アサインissue".to_owned(),
    }
}
