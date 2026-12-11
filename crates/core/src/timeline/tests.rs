use proptest::prelude::*;

use super::*;
use crate::ids::{IdGenerator, SequentialIdGenerator};
use crate::kv_store::MemoryStore;
use crate::models::{Check, LatestComment, PullRequest, Reviewer};
use crate::test_data::{self, at};
use crate::test_support as td;

fn date() -> DateTime<Utc> {
    at(1_800_000_000)
}

fn next_id() -> TimelineEventId {
    // Uses a different ID for each test (`unique_uuid` is a sequence number per call)
    TimelineEventId::new(test_data::unique_uuid())
}

fn make(event: &Event) -> TimelineEvent {
    TimelineEvent::make(event, date(), next_id())
}

fn pr_with(id: &str, title: &str, repository: &str, number: i64) -> PullRequest {
    PullRequest {
        title: title.to_owned(),
        repository: repository.to_owned(),
        number,
        url: test_data::url(&format!("https://github.com/{repository}/pull/{number}")),
        ..td::pr(id)
    }
}

#[test]
fn make_from_new_match_with_pull_request_binds_source_query() {
    let query = test_data::query();
    let pr = pr_with("PR_9", "Add feature", "octocat/hello", 42);

    let event = make(&Event::NewMatch {
        query: query.clone(),
        item: WorkItem::PullRequest(Box::new(pr.clone())),
    });

    assert_eq!(event.kind, TimelineEventKind::NewMatch);
    assert_eq!(event.occurred_at, date());
    assert_eq!(event.query_id, Some(query.id), "発生元クエリのIDに紐付ける");
    assert_eq!(event.title, "Add feature");
    assert_eq!(event.repository, "octocat/hello");
    assert_eq!(event.number, Some(42));
    assert_eq!(event.url, pr.url);
    assert!(!event.is_archived(), "新規イベントは未読として作成する");
}

#[test]
fn make_from_new_match_with_issue() {
    let query = test_data::query();
    let issue = crate::models::Issue {
        title: "Broken".to_owned(),
        number: 7,
        ..td::issue("I_9")
    };

    let event = make(&Event::NewMatch {
        query: query.clone(),
        item: WorkItem::Issue(Box::new(issue.clone())),
    });

    assert_eq!(event.kind, TimelineEventKind::NewMatch);
    assert_eq!(event.query_id, Some(query.id));
    assert_eq!(event.title, "Broken");
    assert_eq!(event.number, Some(7));
    assert_eq!(event.url, issue.url);
}

#[test]
fn make_maps_pull_request_event_kinds() {
    let query = test_data::query();
    let pr = Box::new(test_data::pr());
    let cases = [
        (
            Event::CiFailed {
                query: query.clone(),
                pr: pr.clone(),
            },
            TimelineEventKind::CiFailed,
        ),
        (
            Event::CiRecovered {
                query: query.clone(),
                pr: pr.clone(),
            },
            TimelineEventKind::CiRecovered,
        ),
        (
            Event::ReviewApproved {
                query: query.clone(),
                pr: pr.clone(),
            },
            TimelineEventKind::ReviewApproved,
        ),
        (
            Event::ChangesRequested {
                query: query.clone(),
                pr: pr.clone(),
            },
            TimelineEventKind::ChangesRequested,
        ),
    ];

    for (source, expected) in cases {
        let event = make(&source);
        assert_eq!(event.kind, expected);
        assert_eq!(
            event.query_id,
            Some(query.id),
            "PR系イベントも発生元クエリに紐付ける"
        );
        assert_eq!(event.title, pr.title);
        assert_eq!(event.repository, pr.repository);
        assert_eq!(event.number, Some(pr.number));
        assert_eq!(event.url, pr.url);
    }
}

#[test]
fn make_from_new_comment_records_comment_snapshot() {
    let query = test_data::query();
    let pr = pr_with("PR_9", "T", "o/r", 9);
    let comment = LatestComment {
        author: "alice".to_owned(),
        excerpt: "nice".to_owned(),
        ..td::comment("C1")
    };

    let event = make(&Event::NewComment {
        query: query.clone(),
        item: WorkItem::PullRequest(Box::new(pr)),
        comment: comment.clone(),
    });

    assert_eq!(event.kind, TimelineEventKind::NewComment);
    assert_eq!(event.query_id, Some(query.id));
    assert_eq!(event.title, "T");
    assert_eq!(event.repository, "o/r");
    assert_eq!(event.number, Some(9));
    assert_eq!(
        Some(&event.url),
        comment.url.as_ref(),
        "開き先はコメント位置"
    );
    assert_eq!(event.comment_author.as_deref(), Some("alice"));
    assert_eq!(event.comment_excerpt.as_deref(), Some("nice"));
}

#[test]
fn make_from_new_comment_falls_back_to_item_url_when_comment_has_none() {
    let issue = td::issue("I_1");
    let comment = LatestComment {
        author: "bob".to_owned(),
        excerpt: "hi".to_owned(),
        url: None,
        ..td::comment("C2")
    };

    let event = make(&Event::NewComment {
        query: test_data::query(),
        item: WorkItem::Issue(Box::new(issue.clone())),
        comment,
    });

    assert_eq!(event.url, issue.url);
}

#[test]
fn make_counts_failed_checks_for_ci_failed() {
    let check = |name: &str, state| Check {
        name: name.to_owned(),
        state,
        url: None,
    };
    let pr = PullRequest {
        checks: vec![
            check("build", CheckState::Failure),
            check("lint", CheckState::Success),
            check("test", CheckState::Failure),
            check("e2e", CheckState::Cancelled),
            check("deploy", CheckState::Success),
        ],
        ..td::pr("A")
    };

    let failed = make(&Event::CiFailed {
        query: test_data::query(),
        pr: Box::new(pr.clone()),
    });
    let recovered = make(&Event::CiRecovered {
        query: test_data::query(),
        pr: Box::new(pr),
    });

    assert_eq!(failed.failed_check_count, Some(2));
    assert_eq!(recovered.failed_check_count, None);
}

#[test]
fn make_records_the_first_reviewer_in_the_matching_state() {
    let reviewer = |login: &str, state| Reviewer {
        login: login.to_owned(),
        avatar_url: None,
        state,
    };
    let pr = Box::new(PullRequest {
        reviewers: vec![
            reviewer("pending", ReviewerState::Requested),
            reviewer("carol", ReviewerState::ChangesRequested),
            reviewer("alice", ReviewerState::Approved),
            reviewer("bob", ReviewerState::Approved),
        ],
        ..td::pr("A")
    });
    let query = test_data::query();

    let approved = make(&Event::ReviewApproved {
        query: query.clone(),
        pr: pr.clone(),
    });
    let changes = make(&Event::ChangesRequested {
        query: query.clone(),
        pr: pr.clone(),
    });
    let nobody = make(&Event::ReviewApproved {
        query,
        pr: Box::new(PullRequest {
            reviewers: vec![],
            ..*pr
        }),
    });

    assert_eq!(approved.approved_by.as_deref(), Some("alice"));
    assert_eq!(changes.approved_by.as_deref(), Some("carol"));
    assert_eq!(nobody.approved_by, None);
}

#[test]
fn legacy_notification_rows_still_decode() {
    // A row recorded by the notification system (retired 2026-07). Removing the kind would make decoding the whole array fail
    // and lose the whole history, so only decode compatibility is kept (`load` discards the row itself)
    let legacy = r#"[{"id":"22222222-2222-2222-2222-222222222222","occurredAt":700000000,
        "kind":"notification","title":"You were mentioned","repository":"o/r",
        "url":"https://github.com/o/r/pull/1","reason":"mention",
        "commentAuthor":"octocat","commentExcerpt":"LGTM"}]"#;

    let events: Vec<TimelineEvent> = serde_json::from_str(legacy).unwrap();

    assert_eq!(
        events.first().map(|event| event.kind),
        Some(TimelineEventKind::Notification)
    );
    assert_eq!(
        events.first().and_then(|event| event.reason.as_deref()),
        Some("mention")
    );
}

#[test]
fn legacy_rows_without_query_binding_still_decode() {
    // A row from before queries were linked (2026-07). Decoding itself succeeds even without queryID
    // (retired keys such as channelID are ignored, and `load` discards the row)
    let legacy = r#"[{"id":"11111111-1111-1111-1111-111111111111","occurredAt":700000000,
        "kind":"newMatch","sectionName":"旧クエリ","channelID":"CCCCCCCC-0000-4000-8000-000000000001",
        "channelName":"旧チャンネル","title":"t","repository":"o/r","number":1,
        "url":"https://github.com/o/r/pull/1"}]"#;

    let events: Vec<TimelineEvent> = serde_json::from_str(legacy).unwrap();

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].query_id, None);
    assert_eq!(events[0].number, Some(1));
    assert!(!events[0].is_archived(), "旧保存データは未読として扱う");
}

#[test]
fn json_shape_matches_swift_codable() {
    let query = test_data::query();
    let event = make(&Event::NewMatch {
        query: query.clone(),
        item: td::pr_item("A"),
    })
    .archived(at(1_800_000_100));

    let json = serde_json::to_value(&event).unwrap();

    assert_eq!(json["kind"], "newMatch");
    assert_eq!(json["queryID"], "00000000-0000-0000-0000-000000000001");
    assert_eq!(json["number"], 12);
    assert_eq!(json["archivedAt"], "2027-01-15T08:01:40Z");
    assert_eq!(json["occurredAt"], "2027-01-15T08:00:00Z");
    for omitted in [
        "reason",
        "commentAuthor",
        "commentExcerpt",
        "approvedBy",
        "failedCheckCount",
    ] {
        assert!(json.get(omitted).is_none(), "{omitted}はnilなので省略する");
    }
    let round_trip: TimelineEvent = serde_json::from_value(json).unwrap();
    assert_eq!(round_trip, event);
}

#[test]
fn every_kind_uses_its_swift_raw_value() {
    for (kind, raw) in [
        (TimelineEventKind::NewMatch, "newMatch"),
        (TimelineEventKind::CiFailed, "ciFailed"),
        (TimelineEventKind::CiRecovered, "ciRecovered"),
        (TimelineEventKind::ReviewApproved, "reviewApproved"),
        (TimelineEventKind::ChangesRequested, "changesRequested"),
        (TimelineEventKind::NewComment, "newComment"),
        (TimelineEventKind::Notification, "notification"),
    ] {
        assert_eq!(serde_json::to_value(kind).unwrap(), raw);
    }
}

// MARK: - TimelineStore

fn store() -> (Arc<MemoryStore>, TimelineStore) {
    let memory = Arc::new(MemoryStore::new());
    (memory.clone(), TimelineStore::new(memory))
}

fn event_for(number: i64, seconds: i64, query: &QueryConfig) -> TimelineEvent {
    let pr = PullRequest {
        number,
        ..td::pr(&format!("PR_{number}"))
    };
    TimelineEvent::make(
        &Event::NewMatch {
            query: query.clone(),
            item: WorkItem::PullRequest(Box::new(pr)),
        },
        at(seconds),
        next_id(),
    )
}

fn event(number: i64, seconds: i64) -> TimelineEvent {
    event_for(number, seconds, &test_data::query())
}

fn numbers(events: &[TimelineEvent]) -> Vec<Option<i64>> {
    events.iter().map(|event| event.number).collect()
}

#[test]
fn load_returns_empty_when_nothing_saved() {
    assert_eq!(store().1.load(), vec![]);
}

#[test]
fn load_returns_empty_for_corrupted_data() {
    let (memory, store) = store();
    memory.set("timeline.v1", "not json");

    assert_eq!(store.load(), vec![]);
}

#[test]
fn load_drops_rows_without_query_binding() {
    // A row from before queries were linked (2026-07) cannot resolve its channel and would stay
    // without being shown in any channel, so it is discarded on load
    let legacy = r#"[{"id":"11111111-1111-1111-1111-111111111111","occurredAt":700000000,
        "kind":"newMatch","sectionName":"旧クエリ","title":"t","repository":"o/r",
        "number":1,"url":"https://github.com/o/r/pull/1"},
        {"id":"22222222-2222-2222-2222-222222222222","occurredAt":700000001,
        "kind":"newMatch","queryID":"00000000-0000-0000-0000-000000000001","title":"t2",
        "repository":"o/r","number":2,"url":"https://github.com/o/r/pull/2"}]"#;
    let (memory, store) = store();
    memory.set("timeline.v1", legacy);

    let events = store.load();

    assert_eq!(numbers(&events), vec![Some(2)], "queryIDを持つ行だけが残る");
}

#[test]
fn load_drops_retired_notification_rows() {
    // Leftovers of the retired notification system belong to no query and would stay only to be displayed,
    // so they are discarded on load (rows linked to a query are kept)
    let legacy = r#"[{"id":"11111111-1111-1111-1111-111111111111","occurredAt":700000001,
        "kind":"notification","title":"You were mentioned","repository":"o/r",
        "url":"https://github.com/o/r/pull/1","reason":"mention"},
        {"id":"22222222-2222-2222-2222-222222222222","occurredAt":700000000,
        "kind":"newMatch","queryID":"00000000-0000-0000-0000-000000000001","title":"t",
        "repository":"o/r","number":1,"url":"https://github.com/o/r/pull/1"}]"#;
    let (memory, store) = store();
    memory.set("timeline.v1", legacy);

    let events = store.load();

    let kinds: Vec<_> = events.iter().map(|event| event.kind).collect();
    assert_eq!(
        kinds,
        vec![TimelineEventKind::NewMatch],
        "通知行だけが落ち、他の行は残る"
    );
}

#[test]
fn a_notification_row_with_a_query_binding_is_still_dropped() {
    let legacy = r#"[{"id":"11111111-1111-1111-1111-111111111111","occurredAt":700000001,
        "kind":"notification","queryID":"00000000-0000-0000-0000-000000000001","title":"t",
        "repository":"o/r","url":"https://github.com/o/r/pull/1"}]"#;
    let (memory, store) = store();
    memory.set("timeline.v1", legacy);

    assert_eq!(store.load(), vec![]);
}

#[test]
fn query_binding_round_trips_through_persistence() {
    let (_, store) = store();
    let query = test_data::query();

    store.append(vec![event_for(1, 100, &query)]);
    let loaded = store.load();

    assert_eq!(
        loaded.first().and_then(|event| event.query_id),
        Some(query.id)
    );
}

#[test]
fn append_prepends_and_persists_across_instances() {
    let (memory, store) = store();
    let first = store.append(vec![event(1, 100)]);
    let second = store.append(vec![event(2, 200), event(3, 300)]);

    assert_eq!(numbers(&first), vec![Some(1)]);
    assert_eq!(
        numbers(&second),
        vec![Some(2), Some(3), Some(1)],
        "新しいtickのイベントが先頭に来る"
    );
    assert_eq!(
        numbers(&TimelineStore::new(memory).load()),
        vec![Some(2), Some(3), Some(1)]
    );
}

#[test]
fn append_trims_oldest_beyond_max_events() {
    let (memory, store) = store();
    let max = TimelineStore::MAX_EVENTS as i64;
    store.append((0..max).map(|number| event(number, number)).collect());

    let result = store.append(vec![event(999, 999)]);

    assert_eq!(result.len(), TimelineStore::MAX_EVENTS);
    assert_eq!(result.first().and_then(|event| event.number), Some(999));
    assert_eq!(
        result.last().and_then(|event| event.number),
        Some(max - 2),
        "末尾(最古)の1件が捨てられる"
    );
    assert!(!result.iter().any(|event| event.number == Some(max - 1)));
    assert_eq!(
        TimelineStore::new(memory).load().len(),
        TimelineStore::MAX_EVENTS
    );
}

#[test]
fn archive_marks_only_matching_ids_and_persists_without_deleting() {
    let (memory, store) = store();
    let events = vec![event(3, 300), event(2, 200), event(1, 100)];
    store.append(events.clone());
    let archived_at = at(400);

    let result = store.archive(&HashSet::from([events[0].id, events[2].id]), archived_at);

    assert_eq!(
        numbers(&result),
        vec![Some(3), Some(2), Some(1)],
        "アーカイブしても履歴は削除しない"
    );
    let archived_times = |events: &[TimelineEvent]| -> Vec<Option<DateTime<Utc>>> {
        events.iter().map(|event| event.archived_at).collect()
    };
    assert_eq!(
        archived_times(&result),
        vec![Some(archived_at), None, Some(archived_at)]
    );
    assert_eq!(
        archived_times(&TimelineStore::new(memory).load()),
        vec![Some(archived_at), None, Some(archived_at)],
        "アーカイブ状態を起動間で保持する"
    );
}

#[test]
fn archiving_again_keeps_the_first_archive_time() {
    let (_, store) = store();
    let events = vec![event(1, 100)];
    store.append(events.clone());
    let ids = HashSet::from([events[0].id]);

    store.archive(&ids, at(400));
    let again = store.archive(&ids, at(500));

    assert_eq!(
        again[0].archived_at,
        Some(at(400)),
        "アーカイブ済みは再アーカイブしない"
    );
}

fn sequential_events(
    count: i64,
    start: i64,
    generator: &mut SequentialIdGenerator,
) -> Vec<TimelineEvent> {
    (start..start + count)
        .map(|number| TimelineEvent {
            id: TimelineEventId::new(generator.new_uuid()),
            ..event(number, number)
        })
        .collect()
}

proptest! {
    /// However much is added, the newest-first order holds and the limit is not exceeded
    #[test]
    fn timeline_stays_newest_first_and_within_the_cap(batch_sizes in proptest::collection::vec(0_i64..120, 1..8)) {
        let (_, store) = store();
        let mut generator = SequentialIdGenerator::new();
        let mut appended: Vec<Vec<TimelineEvent>> = Vec::new();
        let mut next_number = 0;
        for size in batch_sizes {
            let batch = sequential_events(size, next_number, &mut generator);
            next_number += size;
            appended.push(batch.clone());
            let returned = store.append(batch);
            prop_assert!(returned.len() <= TimelineStore::MAX_EVENTS);
        }

        // A later batch comes first (the order within a batch is kept). The older side is cut at the limit
        let expected: Vec<TimelineEvent> = appended
            .into_iter()
            .rev()
            .flatten()
            .take(TimelineStore::MAX_EVENTS)
            .collect();
        prop_assert_eq!(store.load(), expected);
    }

    /// Archiving does not change the count or order, and stamps a time only on the targeted unread events
    #[test]
    fn archive_keeps_order_and_only_marks_selected_unread_events(
        count in 1_i64..30,
        selected in proptest::collection::vec(any::<bool>(), 30),
    ) {
        let (_, store) = store();
        let mut generator = SequentialIdGenerator::new();
        let events = sequential_events(count, 0, &mut generator);
        store.append(events.clone());
        let ids: HashSet<TimelineEventId> = events
            .iter()
            .zip(&selected)
            .filter(|(_, selected)| **selected)
            .map(|(event, _)| event.id)
            .collect();

        let result = store.archive(&ids, at(1_000));

        prop_assert_eq!(result.len(), events.len());
        for (before, after) in events.iter().zip(&result) {
            prop_assert_eq!(before.id, after.id);
            prop_assert_eq!(after.is_archived(), ids.contains(&before.id));
        }
    }
}
