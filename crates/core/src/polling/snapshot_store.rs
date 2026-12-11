//! Persistence of the Snapshot fetched on the previous tick (the Swift app's `Polling/SnapshotStore.swift`).

use std::sync::Arc;

use crate::kv_store::KeyValueStore;
use crate::models::Snapshot;

/// Persists the Snapshot fetched on the previous tick. It is a cache that avoids an empty display right after launch,
/// not the base of the diff detection (independent of PollingService's in-memory previousSnapshot).
/// Its only purpose is "immediate display", so it is not passed to PollingService, to avoid firing changes made during downtime
/// as events at restart (it starts empty, and the first tick replaces state.snapshot with the canonical value).
/// Encoding failures are ignored (it is saved again on the next tick)
pub struct SnapshotStore {
    store: Arc<dyn KeyValueStore>,
}

impl SnapshotStore {
    const KEY: &'static str = "snapshot.v1";
    /// `KeyValueStore` cannot delete a key, so `clear` overwrites it with a value that cannot be loaded (JSON null).
    /// `load` treats an unloadable value as None, so it cannot be told apart from "not saved"
    const CLEARED: &'static str = "null";

    pub fn new(store: Arc<dyn KeyValueStore>) -> Self {
        Self { store }
    }

    pub fn load(&self) -> Option<Snapshot> {
        let json = self.store.get(Self::KEY)?;
        serde_json::from_str(&json).ok()
    }

    pub fn save(&self, snapshot: &Snapshot) {
        if let Ok(json) = serde_json::to_string(snapshot) {
            self.store.set(Self::KEY, &json);
        }
    }

    pub fn clear(&self) {
        self.store.set(Self::KEY, Self::CLEARED);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{HostId, QueryId};
    use crate::kv_store::MemoryStore;
    use crate::models::{
        Check, CheckState, CiState, HostErrorKind, HostIssue, Issue, LabelTag, PullRequest,
        QueryError, QuerySnapshot, ReviewDecision, Reviewer, ReviewerState, WorkItem,
    };
    use crate::test_data::{at, url};
    use crate::test_support as td;
    use proptest::prelude::*;

    fn store() -> (Arc<MemoryStore>, SnapshotStore) {
        let memory = Arc::new(MemoryStore::new());
        (memory.clone(), SnapshotStore::new(memory))
    }

    #[test]
    fn load_returns_nil_when_nothing_saved() {
        assert_eq!(store().1.load(), None);
    }

    #[test]
    fn load_returns_nil_for_corrupted_data() {
        let (memory, store) = store();
        memory.set("snapshot.v1", "not json");

        assert_eq!(store.load(), None);
    }

    #[test]
    fn round_trip_preserves_rich_pull_request_snapshot() {
        // The persisted data is used for immediate display at restart, so this ensures that the main runtime fields (check, reviewer,
        // label, latestComment) can be restored
        let comment = crate::models::LatestComment {
            id: "IC_1".to_owned(),
            author: "alice".to_owned(),
            excerpt: "nice".to_owned(),
            url: Some(url("https://github.com/o/r/pull/1#issuecomment-1")),
            is_mine: false,
            created_at: at(1_700_000_100),
        };
        let pr = PullRequest {
            id: "PR_1".to_owned(),
            title: "Fix".to_owned(),
            url: url("https://github.com/o/r/pull/1"),
            repository: "o/r".to_owned(),
            number: 1,
            updated_at: at(1_700_000_000),
            is_draft: false,
            ci_state: CiState::Failure,
            checks: vec![
                Check {
                    name: "build".to_owned(),
                    state: CheckState::Failure,
                    url: None,
                },
                Check {
                    name: "lint".to_owned(),
                    state: CheckState::Success,
                    url: None,
                },
            ],
            checks_total_count: 2,
            review_decision: ReviewDecision::ChangesRequested,
            reviewers: vec![Reviewer {
                login: "bob".to_owned(),
                avatar_url: None,
                state: ReviewerState::ChangesRequested,
            }],
            labels: vec![LabelTag {
                name: "bug".to_owned(),
                color_hex: "ff0000".to_owned(),
            }],
            latest_comment: Some(comment),
            latest_commented_review: None,
        };
        let issue = Issue {
            id: "I_1".to_owned(),
            title: "Broken".to_owned(),
            url: url("https://github.com/o/r/issues/9"),
            repository: "o/r".to_owned(),
            number: 9,
            updated_at: at(1_700_000_050),
            labels: Vec::new(),
            latest_comment: None,
        };
        let snapshot = Snapshot {
            queries: vec![QuerySnapshot {
                id: QueryId::from_u128(1),
                items: vec![
                    WorkItem::PullRequest(Box::new(pr)),
                    WorkItem::Issue(Box::new(issue)),
                ],
                error: None,
            }],
            host_issues: vec![HostIssue {
                host_id: HostId::from_u128(0x9DA9DE28_0001_4000_8000_000000000001),
                hostname: "github.com".to_owned(),
                kind: HostErrorKind::Network,
            }],
        };

        let (memory, store) = store();
        store.save(&snapshot);
        let loaded = SnapshotStore::new(memory).load();

        assert_eq!(
            loaded.as_ref(),
            Some(&snapshot),
            "PR/issue/hostIssueを含むSnapshotがそのまま復元される"
        );
    }

    #[test]
    fn clear_removes_everything() {
        let (_, store) = store();
        store.save(&Snapshot::default());

        store.clear();

        assert_eq!(store.load(), None);
    }

    #[test]
    fn saved_json_uses_the_swift_key_and_shape() {
        let (memory, store) = store();
        store.save(&td::snapshot(vec![td::query_snapshot(
            QueryId::from_u128(1),
            vec![td::pr_item("A")],
        )]));

        let json: serde_json::Value =
            serde_json::from_str(&memory.get("snapshot.v1").unwrap()).unwrap();
        assert_eq!(
            json["queries"][0]["id"],
            "00000000-0000-0000-0000-000000000001"
        );
        assert_eq!(json["queries"][0]["items"][0]["type"], "pullRequest");
        assert_eq!(json["hostIssues"], serde_json::json!([]));
    }

    #[test]
    fn reads_swift_encoded_reference_date_numbers() {
        // Swift's JSONEncoder writes a date as a Double of seconds since the reference date
        let json = r#"{"queries":[{"id":"00000000-0000-0000-0000-000000000001","items":[{"type":"issue","value":{"id":"I_1","title":"t","url":"https://github.com/o/r/issues/9","repository":"o/r","number":9,"updatedAt":721692800.5,"labels":[]}}]}],"hostIssues":[]}"#;
        let (memory, store) = store();
        memory.set("snapshot.v1", json);

        let loaded = store.load().unwrap();

        let WorkItem::Issue(issue) = &loaded.queries[0].items[0] else {
            panic!("issueのはず");
        };
        assert_eq!(
            issue.updated_at,
            chrono::DateTime::from_timestamp(1_700_000_000, 500_000_000).unwrap()
        );
    }

    proptest! {
        #[test]
        fn save_then_load_round_trips(ids in proptest::collection::vec("[A-Z]{1,4}", 0..5), message in proptest::option::of(".{0,10}")) {
            let snapshot = Snapshot {
                queries: vec![QuerySnapshot {
                    id: QueryId::from_u128(7),
                    items: ids.iter().map(|id| td::pr_item(id)).collect(),
                    error: message.map(|message| QueryError::Search { message }),
                }],
                host_issues: Vec::new(),
            };
            let (_, store) = store();
            store.save(&snapshot);
            prop_assert_eq!(store.load(), Some(snapshot));
        }
    }
}
