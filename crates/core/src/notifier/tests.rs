use proptest::prelude::*;

use super::*;
use crate::ids::QueryId;
use crate::models::{Issue, LatestComment};
use crate::test_data;
use crate::test_support as td;

fn channel() -> ChannelConfig {
    ChannelConfig {
        name: "レビュー".to_owned(),
        ..test_data::channel()
    }
}

fn sec() -> QueryConfig {
    QueryConfig {
        name: "レビュー待ち".to_owned(),
        channel_id: channel().id,
        ..test_data::query()
    }
}

fn pr_item(pr: PullRequest) -> WorkItem {
    WorkItem::PullRequest(Box::new(pr))
}

fn pr_for(id: &str, title: &str, repository: &str, number: i64) -> PullRequest {
    PullRequest {
        title: title.to_owned(),
        repository: repository.to_owned(),
        number,
        url: test_data::url(&format!("https://github.com/{repository}/pull/{number}")),
        ..td::pr(id)
    }
}

fn label(title: &NotificationTitle) -> String {
    match title {
        NotificationTitle::NewMatch { channel } => format!("{channel}に追加"),
        NotificationTitle::CiFailed => "チェック失敗".to_owned(),
        NotificationTitle::CiRecovered => "チェック回復".to_owned(),
        NotificationTitle::ReviewApproved => "承認".to_owned(),
        NotificationTitle::ChangesRequested => "修正リクエスト".to_owned(),
        NotificationTitle::NewComment => "新しいコメント".to_owned(),
    }
}

fn titles(contents: &[NotificationContent]) -> Vec<String> {
    contents
        .iter()
        .map(|content| label(&content.title))
        .collect()
}

fn ci_failed(query: &QueryConfig, pr: &PullRequest) -> Event {
    Event::CiFailed {
        query: query.clone(),
        pr: Box::new(pr.clone()),
    }
}

fn new_match(query: &QueryConfig, item: WorkItem) -> Event {
    Event::NewMatch {
        query: query.clone(),
        item,
    }
}

#[test]
fn every_event_kind_has_its_title_kind() {
    let pr = pr_for("A", "Fix bug", "o/r", 12);
    let all_on = ChannelConfig {
        notify_on_new_match: true,
        notify_on_ci_change: true,
        notify_on_review_decision: true,
        notify_on_new_comment: true,
        ..channel()
    };
    let pr_event =
        |make: fn(QueryConfig, Box<PullRequest>) -> Event| make(sec(), Box::new(pr.clone()));
    let events = vec![
        new_match(&sec(), pr_item(pr.clone())),
        pr_event(|query, pr| Event::CiFailed { query, pr }),
        pr_event(|query, pr| Event::CiRecovered { query, pr }),
        pr_event(|query, pr| Event::ReviewApproved { query, pr }),
        pr_event(|query, pr| Event::ChangesRequested { query, pr }),
        Event::NewComment {
            query: sec(),
            item: pr_item(pr.clone()),
            comment: td::comment("C1"),
        },
    ];

    let result = contents(&events, std::slice::from_ref(&all_on));

    let kinds: Vec<NotificationTitle> =
        result.iter().map(|content| content.title.clone()).collect();
    assert_eq!(
        kinds,
        [
            NotificationTitle::NewMatch {
                channel: all_on.name
            },
            NotificationTitle::CiFailed,
            NotificationTitle::CiRecovered,
            NotificationTitle::ReviewApproved,
            NotificationTitle::ChangesRequested,
            NotificationTitle::NewComment,
        ]
    );
    assert_eq!(result[0].body, "o/r#12 Fix bug");
}

#[test]
fn maps_events_to_notification_contents() {
    let pr = pr_for("A", "Fix bug", "o/r", 12);
    let issue = Issue {
        title: "Broken".to_owned(),
        repository: "o/r".to_owned(),
        number: 34,
        url: test_data::url("https://github.com/o/r/issues/34"),
        ..td::issue("B")
    };
    let events = vec![
        new_match(&sec(), pr_item(pr.clone())),
        new_match(&sec(), WorkItem::Issue(Box::new(issue.clone()))),
        ci_failed(&sec(), &pr),
    ];

    let result = contents(&events, &[channel()]);

    assert_eq!(result.len(), 3);
    assert_eq!(
        label(&result[0].title),
        "レビューに追加",
        "newMatchのタイトルはチャンネル名"
    );
    assert_eq!(result[0].body, "o/r#12 Fix bug");
    assert_eq!(result[0].url.as_ref(), Some(&pr.url));
    assert_eq!(result[1].body, "o/r#34 Broken");
    assert_eq!(result[1].url.as_ref(), Some(&issue.url));
    assert_eq!(label(&result[2].title), "チェック失敗");
    assert_eq!(result[2].body, "o/r#12 Fix bug");
    assert_eq!(result[2].url.as_ref(), Some(&pr.url));
}

#[test]
fn new_comment_routed_by_channel_toggle() {
    let comment_channel = ChannelConfig {
        name: "コメント".to_owned(),
        notify_on_new_comment: true,
        ..td::channel(3, "コメント")
    };
    let comment_sec = td::query_with(2, "自分のPR", comment_channel.id);
    let pr = pr_for("A", "Fix", "o/r", 12);
    let comment = LatestComment {
        author: "alice".to_owned(),
        excerpt: "nice work".to_owned(),
        ..td::comment("C1")
    };
    let comment_event = |query: &QueryConfig| Event::NewComment {
        query: query.clone(),
        item: pr_item(pr.clone()),
        comment: comment.clone(),
    };
    let events = vec![
        // A channel with its toggle off (the default) is dropped
        comment_event(&sec()),
        // A channel with its toggle on produces a notification
        comment_event(&comment_sec),
        // The second event for the same channel and item is thinned out
        comment_event(&comment_sec),
    ];

    let result = contents(&events, &[channel(), comment_channel]);

    assert_eq!(result.len(), 1);
    assert_eq!(label(&result[0].title), "新しいコメント");
    assert_eq!(result[0].body, "o/r#12 alice: nice work");
    assert_eq!(result[0].url, comment.url, "開き先はコメント位置");
}

#[test]
fn new_comment_without_a_comment_url_opens_the_item() {
    let comment_channel = ChannelConfig {
        notify_on_new_comment: true,
        ..channel()
    };
    let issue = td::issue("B");
    let events = vec![Event::NewComment {
        query: sec(),
        item: WorkItem::Issue(Box::new(issue.clone())),
        comment: LatestComment {
            url: None,
            ..td::comment("C1")
        },
    }];

    let result = contents(&events, &[comment_channel]);

    assert_eq!(result[0].url.as_ref(), Some(&issue.url));
    assert_eq!(result[0].body, "octocat/hello#34 alice: nice work");
}

#[test]
fn maps_remaining_event_kinds() {
    let pr = Box::new(td::pr("A"));
    let events = vec![
        Event::CiRecovered {
            query: sec(),
            pr: pr.clone(),
        },
        Event::ReviewApproved {
            query: sec(),
            pr: pr.clone(),
        },
        Event::ChangesRequested {
            query: sec(),
            pr: pr.clone(),
        },
    ];

    let result = contents(&events, &[channel()]);

    assert_eq!(
        titles(&result),
        vec!["チェック回復", "承認", "修正リクエスト"]
    );
    assert!(result
        .iter()
        .all(|content| content.url.as_ref() == Some(&pr.url)));
    assert!(result
        .iter()
        .all(|content| content.body == "octocat/hello#12 Fix the bug"));
}

#[test]
fn channel_toggles_filter_each_event_kind() {
    let pr = td::pr("A");
    let muted_channel = ChannelConfig {
        name: "ミュート".to_owned(),
        notify_on_new_match: false,
        notify_on_ci_change: false,
        notify_on_review_decision: false,
        ..td::channel(2, "ミュート")
    };
    let muted_sec = QueryConfig {
        channel_id: muted_channel.id,
        ..test_data::query()
    };
    let boxed = Box::new(pr.clone());
    let events = vec![
        new_match(&muted_sec, pr_item(pr.clone())),
        ci_failed(&muted_sec, &pr),
        Event::CiRecovered {
            query: muted_sec.clone(),
            pr: boxed.clone(),
        },
        Event::ReviewApproved {
            query: muted_sec.clone(),
            pr: boxed.clone(),
        },
        Event::ChangesRequested {
            query: muted_sec,
            pr: boxed,
        },
        new_match(&sec(), pr_item(pr)),
    ];

    let result = contents(&events, &[channel(), muted_channel]);

    assert_eq!(
        titles(&result),
        vec!["レビューに追加"],
        "全トグルOFFのチャンネルのイベントは全て落ちる"
    );
}

#[test]
fn each_toggle_controls_only_its_own_kinds() {
    let pr = td::pr("A");
    let only = |configure: fn(&mut ChannelConfig)| {
        let mut channel = ChannelConfig {
            notify_on_new_match: false,
            notify_on_ci_change: false,
            notify_on_review_decision: false,
            notify_on_new_comment: false,
            ..channel()
        };
        configure(&mut channel);
        channel
    };
    let events = vec![
        new_match(&sec(), pr_item(pr.clone())),
        ci_failed(&sec(), &pr),
        Event::CiRecovered {
            query: sec(),
            pr: Box::new(pr.clone()),
        },
        Event::ReviewApproved {
            query: sec(),
            pr: Box::new(pr.clone()),
        },
        Event::ChangesRequested {
            query: sec(),
            pr: Box::new(pr.clone()),
        },
        Event::NewComment {
            query: sec(),
            item: pr_item(pr),
            comment: td::comment("C"),
        },
    ];

    let new_match_only = contents(&events, &[only(|c| c.notify_on_new_match = true)]);
    let ci_only = contents(&events, &[only(|c| c.notify_on_ci_change = true)]);
    let review_only = contents(&events, &[only(|c| c.notify_on_review_decision = true)]);
    let comment_only = contents(&events, &[only(|c| c.notify_on_new_comment = true)]);

    assert_eq!(titles(&new_match_only), vec!["レビューに追加"]);
    assert_eq!(titles(&ci_only), vec!["チェック失敗", "チェック回復"]);
    assert_eq!(titles(&review_only), vec!["承認", "修正リクエスト"]);
    assert_eq!(titles(&comment_only), vec!["新しいコメント"]);
}

#[test]
fn unknown_channel_events_are_dropped() {
    let pr = td::pr("A");
    let dangling = QueryConfig {
        name: "宙ぶらりん".to_owned(),
        channel_id: td::channel(99, "存在しない").id,
        ..test_data::query()
    };
    let events = vec![
        new_match(&dangling, pr_item(pr.clone())),
        ci_failed(&dangling, &pr),
    ];

    let result = contents(&events, &[channel()]);

    assert!(
        result.is_empty(),
        "チャンネル一覧に無いID(削除済み参照)のイベントは通知しない"
    );
}

#[test]
fn dedupes_same_item_same_kind_within_channel() {
    let pr = td::pr("A");
    let sec_a = td::query_with(2, "レビュー依頼", channel().id);
    let sec_b = td::query_with(3, "メンション", channel().id);
    let events = vec![
        new_match(&sec_a, pr_item(pr.clone())),
        new_match(&sec_b, pr_item(pr)),
    ];

    let result = contents(&events, &[channel()]);

    assert_eq!(
        result.len(),
        1,
        "同一チャンネル内の同一アイテム同種イベントは1件にまとめる"
    );
}

#[test]
fn does_not_dedupe_across_channels_or_kinds() {
    let pr = td::pr("A");
    let other = ChannelConfig {
        name: "別枠".to_owned(),
        ..td::channel(3, "別枠")
    };
    let sec_b = td::query_with(3, "メンション", other.id);
    let events = vec![
        new_match(&sec(), pr_item(pr.clone())),
        new_match(&sec_b, pr_item(pr.clone())),
        ci_failed(&sec(), &pr),
    ];

    let result = contents(&events, &[channel(), other]);

    assert_eq!(
        titles(&result),
        vec!["レビューに追加", "別枠に追加", "チェック失敗"],
        "チャンネルやイベント種別が違えば間引かない"
    );
}

#[test]
fn a_disabled_event_does_not_consume_the_dedupe_slot() {
    // An event dropped by a toggle that is off leaves no deduplication record (a later event for another channel is not affected)
    let pr = td::pr("A");
    let off = ChannelConfig {
        notify_on_new_match: false,
        ..td::channel(2, "OFF")
    };
    let off_sec = td::query_with(2, "off", off.id);
    let events = vec![
        new_match(&off_sec, pr_item(pr.clone())),
        new_match(&sec(), pr_item(pr)),
    ];

    let result = contents(&events, &[off, channel()]);

    assert_eq!(titles(&result), vec!["レビューに追加"]);
}

#[test]
fn duplicate_channel_ids_use_the_first_definition() {
    let first = ChannelConfig {
        name: "先".to_owned(),
        ..channel()
    };
    let second = ChannelConfig {
        name: "後".to_owned(),
        ..channel()
    };

    let result = contents(&[new_match(&sec(), td::pr_item("A"))], &[first, second]);

    assert_eq!(titles(&result), vec!["先に追加"]);
}

proptest! {
    /// The number of notifications never exceeds the number of events and does not grow when the same events are passed twice (deduplication)
    #[test]
    fn repeating_the_same_events_adds_no_notifications(
        ids in proptest::collection::vec("[A-C]", 0..8),
        kinds in proptest::collection::vec(0_u8..6, 0..8),
    ) {
        let channels = [ChannelConfig { notify_on_new_comment: true, ..channel() }];
        let events: Vec<Event> = ids
            .iter()
            .zip(&kinds)
            .map(|(id, kind)| {
                let pr = td::pr(id);
                let query = QueryConfig { id: QueryId::from_u128(1), ..sec() };
                match kind {
                    0 => new_match(&query, pr_item(pr)),
                    1 => ci_failed(&query, &pr),
                    2 => Event::CiRecovered { query, pr: Box::new(pr) },
                    3 => Event::ReviewApproved { query, pr: Box::new(pr) },
                    4 => Event::ChangesRequested { query, pr: Box::new(pr) },
                    _ => Event::NewComment { query, item: pr_item(pr), comment: td::comment("C") },
                }
            })
            .collect();
        let once = contents(&events, &channels);
        let doubled: Vec<Event> = events.iter().chain(&events).cloned().collect();

        prop_assert!(once.len() <= events.len());
        prop_assert_eq!(contents(&doubled, &channels), once);
    }
}
