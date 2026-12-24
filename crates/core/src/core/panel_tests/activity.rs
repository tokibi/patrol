use super::*;
use crate::panel_state::ActivityTab;
use crate::test_data::at;
use crate::test_support as td;
use crate::timeline::TimelineStore;
use crate::timeline::{TimelineEvent, TimelineEventKind};
use crate::view_state::{ActivityDayGroup, ActivityDetail, ActivityKind, DayBucket, Weekday};
use chrono::{FixedOffset, Offset, Utc};

fn jst() -> FixedOffset {
    FixedOffset::east_opt(9 * 3600).unwrap()
}

fn with_offset(fixture: Fixture, offset: FixedOffset) -> Fixture {
    Fixture {
        core: fixture.core.with_local_offset(Box::new(move |_| offset)),
        store: fixture.store,
        now: fixture.now,
    }
}

fn event(
    id: u128,
    query: &QueryConfig,
    occurred_at: i64,
    kind: TimelineEventKind,
) -> TimelineEvent {
    TimelineEvent {
        occurred_at: at(occurred_at),
        kind,
        ..timeline_event(id, query, None)
    }
}

fn set_events(fixture: &mut Fixture, events: Vec<TimelineEvent>) {
    fixture.core.state.timeline_events = events;
}

fn rows(fixture: &Fixture) -> Vec<ActivityDayGroup> {
    activity(fixture).unwrap().groups
}

fn ids(groups: &[ActivityDayGroup]) -> Vec<Vec<u128>> {
    groups
        .iter()
        .map(|group| {
            group
                .entries
                .iter()
                .map(|entry| entry.id.as_uuid().as_u128() & 0xFFFF)
                .collect()
        })
        .collect()
}

#[test]
fn the_header_counts_the_unread_rows_while_the_activity_is_hidden() {
    let mut fixture = two_channel_fixture();
    let archived = TimelineEvent {
        archived_at: Some(at(START)),
        ..event(2, &work_query(), START - 20, TimelineEventKind::CiFailed)
    };
    set_events(
        &mut fixture,
        vec![
            event(1, &work_query(), START - 10, TimelineEventKind::NewMatch),
            event(4, &work_query(), START - 15, TimelineEventKind::NewComment),
            // Events from the retired notifications do not appear in the unread tab either
            event(
                5,
                &work_query(),
                START - 16,
                TimelineEventKind::Notification,
            ),
            archived,
            event(3, &quiet_query(), START - 30, TimelineEventKind::NewMatch),
        ],
    );
    let shown = activity(&fixture).unwrap().unread_count;
    assert_eq!(shown, 2);
    assert_eq!(feed(&fixture).header.unread_activity_count, shown);

    act(&mut fixture, Action::ToggleActivity);

    assert_eq!(activity(&fixture), None);
    assert_eq!(feed(&fixture).header.unread_activity_count, shown);
}

const DAY: i64 = 86_400;
// START is 2027-01-15T08:00:00Z. In Japan time it is 17:00 on the same day

#[test]
fn entries_are_scoped_to_the_displayed_channel_and_split_into_unread_and_archived() {
    let mut fixture = two_channel_fixture();
    let archived = TimelineEvent {
        archived_at: Some(at(START)),
        ..event(2, &work_query(), START - 20, TimelineEventKind::CiFailed)
    };
    set_events(
        &mut fixture,
        vec![
            event(1, &work_query(), START - 10, TimelineEventKind::NewMatch),
            archived,
            event(3, &quiet_query(), START - 30, TimelineEventKind::NewMatch),
        ],
    );

    let view = activity(&fixture).unwrap();

    assert_eq!((view.unread_count, view.archived_count), (1, 1));
    assert_eq!(view.tab, ActivityTab::Unread);
    assert!(view.can_archive);
    assert_eq!(ids(&view.groups), [[1]]);

    act(
        &mut fixture,
        Action::SetActivityTab {
            tab: ActivityTab::Archived,
        },
    );
    let view = activity(&fixture).unwrap();
    assert_eq!(view.tab, ActivityTab::Archived);
    assert!(!view.can_archive);
    assert_eq!(ids(&view.groups), [[2]]);
    assert_eq!((view.unread_count, view.archived_count), (1, 1));

    act(
        &mut fixture,
        Action::SelectChannel {
            channel_id: quiet().id,
        },
    );
    act(
        &mut fixture,
        Action::SetActivityTab {
            tab: ActivityTab::Unread,
        },
    );
    assert_eq!(ids(&rows(&fixture)), [[3]]);
}

#[test]
fn the_archive_button_is_off_without_unread_entries() {
    let fixture = two_channel_fixture();

    let view = activity(&fixture).unwrap();

    assert!(!view.can_archive);
    assert!(view.groups.is_empty());
}

#[test]
fn archiving_moves_the_unread_entries_of_the_channel_to_the_archive_tab() {
    let mut fixture = two_channel_fixture();
    // Archiving rewrites the events in the store, so they are saved and then loaded
    TimelineStore::new(fixture.store.clone()).append(vec![
        event(1, &work_query(), START - 10, TimelineEventKind::NewMatch),
        event(3, &quiet_query(), START - 30, TimelineEventKind::NewMatch),
    ]);
    fixture.core.state.timeline_events = TimelineStore::new(fixture.store.clone()).load();

    act(&mut fixture, Action::ArchiveTimeline);

    let view = activity(&fixture).unwrap();
    assert_eq!((view.unread_count, view.archived_count), (0, 1));
    act(
        &mut fixture,
        Action::SelectChannel {
            channel_id: quiet().id,
        },
    );
    assert_eq!(
        activity(&fixture).unwrap().unread_count,
        1,
        "他チャンネルは残る"
    );
}

#[test]
fn archiving_a_row_also_archives_the_detections_folded_into_it() {
    let store = Arc::new(MemoryStore::new());
    let second = td::query_with(0x13, "別のクエリ", work().id);
    seed(
        &store,
        &[work()],
        &[work_query(), second.clone()],
        &[GitHubHost::dot_com()],
    );
    let mut fixture = new_core(&store);
    let a = event(1, &work_query(), START - 10, TimelineEventKind::NewMatch);
    let folded = TimelineEvent {
        id: timeline_event(2, &second, None).id,
        query_id: Some(second.id),
        ..a.clone()
    };
    let other = event(4, &work_query(), START - 20, TimelineEventKind::NewMatch);
    // Archiving rewrites the events in the store, so they are saved and then loaded
    TimelineStore::new(store.clone()).append(vec![a.clone(), folded.clone(), other.clone()]);
    fixture.core.state.timeline_events = TimelineStore::new(store.clone()).load();

    act(&mut fixture, Action::ArchiveTimelineEntry { id: a.id });

    let view = activity(&fixture).unwrap();
    assert_eq!((view.unread_count, view.archived_count), (1, 1));
    assert_eq!(ids(&view.groups), [[4]]);
    let archived: Vec<_> = fixture
        .core
        .state
        .timeline_events
        .iter()
        .filter(|event| event.is_archived())
        .map(|event| event.id)
        .collect();
    assert_eq!(archived.len(), 2);
    assert!(archived.contains(&a.id) && archived.contains(&folded.id));

    act(&mut fixture, Action::ArchiveTimelineEntry { id: other.id });
    assert_eq!(
        activity(&fixture).unwrap().unread_count,
        0,
        "指した行を探す"
    );
}

#[test]
fn the_activity_covers_every_displayed_channel_and_folds_detections_across_them() {
    let mut fixture = two_channel_fixture();
    let a = event(1, &work_query(), START - 10, TimelineEventKind::NewMatch);
    let same_in_quiet = TimelineEvent {
        id: timeline_event(2, &quiet_query(), None).id,
        query_id: Some(quiet_query().id),
        ..a.clone()
    };
    let other = event(3, &quiet_query(), START - 30, TimelineEventKind::NewMatch);
    set_events(&mut fixture, vec![a, same_in_quiet, other]);

    act(
        &mut fixture,
        Action::ToggleChannel {
            channel_id: quiet().id,
        },
    );

    assert_eq!(ids(&rows(&fixture)), [[1, 3]]);
    assert_eq!(feed(&fixture).header.unread_activity_count, 2);
}

#[test]
fn archiving_a_row_leaves_the_detections_of_channels_that_are_not_displayed() {
    let mut fixture = two_channel_fixture();
    let a = event(1, &work_query(), START - 10, TimelineEventKind::NewMatch);
    let same_in_quiet = TimelineEvent {
        id: timeline_event(2, &quiet_query(), None).id,
        query_id: Some(quiet_query().id),
        ..a.clone()
    };
    TimelineStore::new(fixture.store.clone()).append(vec![a.clone(), same_in_quiet.clone()]);
    fixture.core.state.timeline_events = TimelineStore::new(fixture.store.clone()).load();

    act(&mut fixture, Action::ArchiveTimelineEntry { id: a.id });

    let archived: Vec<_> = fixture
        .core
        .state
        .timeline_events
        .iter()
        .filter(|event| event.is_archived())
        .map(|event| event.id)
        .collect();
    assert_eq!(archived, [a.id]);

    // With both channels displayed, the row covers the detections of both
    act(
        &mut fixture,
        Action::ToggleChannel {
            channel_id: quiet().id,
        },
    );
    act(
        &mut fixture,
        Action::ArchiveTimelineEntry {
            id: same_in_quiet.id,
        },
    );
    assert_eq!(activity(&fixture).unwrap().unread_count, 0);
}

#[test]
fn simultaneous_detections_by_several_queries_fold_into_one_row() {
    let store = Arc::new(MemoryStore::new());
    let second = td::query_with(0x13, "別のクエリ", work().id);
    seed(
        &store,
        &[work()],
        &[work_query(), second.clone()],
        &[GitHubHost::dot_com()],
    );
    let mut fixture = new_core(&store);
    let a = event(1, &work_query(), START - 10, TimelineEventKind::NewMatch);
    let b = TimelineEvent {
        id: timeline_event(2, &second, None).id,
        query_id: Some(second.id),
        ..a.clone()
    };
    set_events(&mut fixture, vec![a, b]);

    let view = activity(&fixture).unwrap();

    assert_eq!(view.unread_count, 1);
    assert_eq!(ids(&view.groups), [[1]]);
}

#[test]
fn the_retired_notification_kind_is_not_shown() {
    let mut fixture = two_channel_fixture();
    set_events(
        &mut fixture,
        vec![
            event(
                1,
                &work_query(),
                START - 10,
                TimelineEventKind::Notification,
            ),
            event(2, &work_query(), START - 20, TimelineEventKind::NewMatch),
        ],
    );

    let view = activity(&fixture).unwrap();

    assert_eq!(view.unread_count, 1);
    assert_eq!(ids(&view.groups), [[2]]);
}

#[test]
fn rows_carry_the_kind_and_the_detail_that_belongs_to_it() {
    let mut fixture = two_channel_fixture();
    let base = |id: u128, kind| event(id, &work_query(), START - id as i64, kind);
    set_events(
        &mut fixture,
        vec![
            TimelineEvent {
                approved_by: Some("alice".to_owned()),
                ..base(1, TimelineEventKind::ReviewApproved)
            },
            TimelineEvent {
                approved_by: Some("bob".to_owned()),
                ..base(2, TimelineEventKind::ChangesRequested)
            },
            TimelineEvent {
                failed_check_count: Some(3),
                ..base(3, TimelineEventKind::CiFailed)
            },
            TimelineEvent {
                comment_author: Some("carol".to_owned()),
                comment_excerpt: Some("LGTM".to_owned()),
                ..base(4, TimelineEventKind::NewComment)
            },
            // A value unrelated to the kind does not become a supplement
            TimelineEvent {
                approved_by: Some("x".to_owned()),
                failed_check_count: Some(1),
                ..base(5, TimelineEventKind::NewMatch)
            },
            TimelineEvent {
                comment_author: Some("x".to_owned()),
                ..base(6, TimelineEventKind::CiRecovered)
            },
            TimelineEvent {
                failed_check_count: Some(2),
                ..base(7, TimelineEventKind::NewComment)
            },
            // With no value there is no supplement
            base(8, TimelineEventKind::CiFailed),
            TimelineEvent {
                comment_excerpt: Some(String::new()),
                ..base(9, TimelineEventKind::NewComment)
            },
        ],
    );

    let entries: Vec<_> = rows(&fixture).into_iter().flat_map(|g| g.entries).collect();

    let detail = |index: usize| (entries[index].kind, entries[index].detail.clone());
    let user = |login: &str| {
        Some(ActivityDetail::User {
            login: login.to_owned(),
        })
    };
    assert_eq!(detail(0), (ActivityKind::ReviewApproved, user("alice")));
    assert_eq!(detail(1), (ActivityKind::ChangesRequested, user("bob")));
    assert_eq!(
        detail(2),
        (
            ActivityKind::CiFailed,
            Some(ActivityDetail::FailedChecks { count: 3 })
        )
    );
    assert_eq!(detail(3), (ActivityKind::NewComment, user("carol")));
    assert_eq!(detail(4), (ActivityKind::NewMatch, None));
    assert_eq!(detail(5), (ActivityKind::CiRecovered, None));
    assert_eq!(detail(6), (ActivityKind::NewComment, None));
    assert_eq!(detail(7), (ActivityKind::CiFailed, None));
    assert_eq!(entries[3].comment_excerpt.as_deref(), Some("LGTM"));
    assert_eq!(entries[3].comment_author.as_deref(), Some("carol"));
    assert_eq!(entries[8].comment_excerpt, None, "空の抜粋は出さない");
}

#[test]
fn a_row_carries_its_link_and_time() {
    let mut fixture = two_channel_fixture();
    set_events(
        &mut fixture,
        vec![event(
            1,
            &work_query(),
            START - 10,
            TimelineEventKind::NewMatch,
        )],
    );

    let entry = rows(&fixture).remove(0).entries.remove(0);

    assert_eq!(entry.title, "t");
    assert_eq!(entry.url, "https://github.com/o/r/pull/1");
    assert_eq!((entry.repository.as_str(), entry.number), ("o/r", Some(1)));
    assert_eq!(entry.occurred_at, at(START - 10));
}

#[test]
fn entries_are_grouped_by_calendar_day_in_the_local_time_zone() {
    // Japan time: now is 1/15 17:00. 1/15 00:00 is START - 17h
    let mut fixture = with_offset(two_channel_fixture(), jst());
    let midnight = START - 17 * 3600;
    set_events(
        &mut fixture,
        vec![
            event(1, &work_query(), START - 10, TimelineEventKind::NewMatch),
            event(2, &work_query(), midnight + 60, TimelineEventKind::NewMatch),
            // The same day in UTC is the previous day in Japan time
            event(3, &work_query(), midnight - 60, TimelineEventKind::NewMatch),
            event(
                4,
                &work_query(),
                midnight - DAY - 60,
                TimelineEventKind::NewMatch,
            ),
        ],
    );

    let groups = rows(&fixture);

    assert_eq!(ids(&groups), [vec![1, 2], vec![3], vec![4]]);
    assert_eq!(groups[0].day, DayBucket::Today);
    assert_eq!(groups[1].day, DayBucket::Yesterday);
    assert_eq!(
        groups[2].day,
        DayBucket::Weekday {
            weekday: Weekday::Wednesday
        }
    );
    assert_eq!(groups[0].key, "today");
    assert_eq!(groups[1].key, "yesterday");
    assert_eq!(groups[2].key, "weekday-wednesday");
}

#[test]
fn the_default_time_zone_is_utc() {
    let mut fixture = two_channel_fixture();
    let midnight_utc = START - 8 * 3600;
    set_events(
        &mut fixture,
        vec![
            event(
                1,
                &work_query(),
                midnight_utc + 1,
                TimelineEventKind::NewMatch,
            ),
            event(
                2,
                &work_query(),
                midnight_utc - 1,
                TimelineEventKind::NewMatch,
            ),
        ],
    );

    let days: Vec<_> = rows(&fixture).iter().map(|g| g.day).collect();

    assert_eq!(days, [DayBucket::Today, DayBucket::Yesterday]);
}

fn bucket(days_before_now: i64, extra_seconds: i64) -> DayBucket {
    // now is 2027-01-15T08:00:00Z (Friday)
    DayBucket::of(
        at(START - days_before_now * DAY + extra_seconds),
        at(START),
        Utc.fix(),
    )
}

#[test]
fn day_buckets_are_today_yesterday_weekday_then_date() {
    assert_eq!(bucket(0, 0), DayBucket::Today);
    assert_eq!(bucket(0, -8 * 3600), DayBucket::Today, "当日の0時ちょうど");
    assert_eq!(bucket(1, 0), DayBucket::Yesterday);
    assert_eq!(
        bucket(2, 0),
        DayBucket::Weekday {
            weekday: Weekday::Wednesday
        }
    );
    assert_eq!(
        bucket(3, 0),
        DayBucket::Weekday {
            weekday: Weekday::Tuesday
        }
    );
    assert_eq!(
        bucket(4, 0),
        DayBucket::Weekday {
            weekday: Weekday::Monday
        }
    );
    assert_eq!(
        bucket(5, 0),
        DayBucket::Weekday {
            weekday: Weekday::Sunday
        }
    );
    assert_eq!(
        bucket(6, 0),
        DayBucket::Weekday {
            weekday: Weekday::Saturday
        }
    );
    assert_eq!(
        bucket(7, 0),
        DayBucket::Date {
            year: 2027,
            month: 1,
            day: 8,
            shows_year: false
        }
    );
}

#[test]
fn a_date_in_another_year_shows_the_year() {
    assert_eq!(
        bucket(20, 0),
        DayBucket::Date {
            year: 2026,
            month: 12,
            day: 26,
            shows_year: true
        }
    );
}

#[test]
fn a_future_date_falls_into_the_weekday_bucket() {
    // Tomorrow and later is neither today nor yesterday, and is under 7 days, so it becomes a weekday
    assert_eq!(
        bucket(-1, 0),
        DayBucket::Weekday {
            weekday: Weekday::Saturday
        }
    );
}

#[test]
fn all_weekdays_map_to_their_names() {
    for (offset, expected) in [
        (2, Weekday::Wednesday),
        (3, Weekday::Tuesday),
        (4, Weekday::Monday),
        (5, Weekday::Sunday),
        (6, Weekday::Saturday),
    ] {
        assert_eq!(bucket(offset, 0), DayBucket::Weekday { weekday: expected });
    }
    assert_eq!(Weekday::from(chrono::Weekday::Thu), Weekday::Thursday);
    assert_eq!(Weekday::from(chrono::Weekday::Fri), Weekday::Friday);
}

#[test]
fn date_groups_have_distinct_keys() {
    let mut fixture = two_channel_fixture();
    set_events(
        &mut fixture,
        vec![
            event(
                1,
                &work_query(),
                START - 10 * DAY,
                TimelineEventKind::NewMatch,
            ),
            event(
                2,
                &work_query(),
                START - 11 * DAY,
                TimelineEventKind::NewMatch,
            ),
        ],
    );

    let keys: Vec<_> = rows(&fixture).into_iter().map(|g| g.key).collect();

    assert_eq!(keys, ["date-2027-01-05", "date-2027-01-04"]);
}

#[test]
fn rows_out_of_date_order_still_fold_into_one_group_per_day() {
    // Even for a history where the append order and the occurrence-date order differ (for example, the clock went back), the same day forms one group and keys are not duplicated
    let mut fixture = two_channel_fixture();
    set_events(
        &mut fixture,
        vec![
            event(1, &work_query(), START - 10, TimelineEventKind::NewMatch),
            event(2, &work_query(), START - DAY, TimelineEventKind::NewMatch),
            event(3, &work_query(), START - 20, TimelineEventKind::NewMatch),
            event(
                4,
                &work_query(),
                START - DAY - 20,
                TimelineEventKind::NewMatch,
            ),
        ],
    );

    let groups = rows(&fixture);

    assert_eq!(ids(&groups), [vec![1, 3], vec![2, 4]]);
    assert_eq!(groups[0].key, "today");
    assert_eq!(groups[1].key, "yesterday");
}

#[test]
fn the_activity_follows_the_clock() {
    let mut fixture = two_channel_fixture();
    set_events(
        &mut fixture,
        vec![event(
            1,
            &work_query(),
            START - 10,
            TimelineEventKind::NewMatch,
        )],
    );
    assert_eq!(rows(&fixture)[0].day, DayBucket::Today);

    fixture.set_time(START + 2 * DAY);

    assert_eq!(
        rows(&fixture)[0].day,
        DayBucket::Weekday {
            weekday: Weekday::Friday
        }
    );
}

#[test]
fn toggling_the_activity_resets_the_tab_to_unread() {
    let mut fixture = two_channel_fixture();
    act(
        &mut fixture,
        Action::SetActivityTab {
            tab: ActivityTab::Archived,
        },
    );

    act(&mut fixture, Action::ToggleActivity);
    act(&mut fixture, Action::ToggleActivity);

    assert_eq!(activity(&fixture).unwrap().tab, ActivityTab::Unread);
}

#[test]
fn opening_settings_resets_the_tab_to_unread() {
    let mut fixture = two_channel_fixture();
    act(
        &mut fixture,
        Action::SetActivityTab {
            tab: ActivityTab::Archived,
        },
    );

    act(&mut fixture, Action::OpenSettings);
    act(&mut fixture, Action::CloseSettings);

    assert_eq!(activity(&fixture).unwrap().tab, ActivityTab::Unread);
}

mod properties {
    use proptest::prelude::*;

    use super::*;

    /// (offset of the occurrence seconds, number of times the same detection is repeated)
    fn spec() -> impl Strategy<Value = Vec<(i64, usize)>> {
        proptest::collection::vec((0_i64..(30 * DAY), 1_usize..4), 0..12)
    }

    fn build(spec: &[(i64, usize)], duplicate: bool) -> Fixture {
        let mut fixture = with_offset(two_channel_fixture(), jst());
        let mut events = Vec::new();
        let mut next_id = 1;
        for (index, (ago, copies)) in spec.iter().enumerate() {
            let copies = if duplicate { *copies } else { 1 };
            for _ in 0..copies {
                // The same detection has the same occurrence time, title and number, and only the id differs
                events.push(TimelineEvent {
                    number: Some(index as i64),
                    ..event(
                        next_id,
                        &work_query(),
                        START - ago,
                        TimelineEventKind::NewMatch,
                    )
                });
                next_id += 1;
            }
        }
        // The events in the store are in newest-first order
        events.sort_by_key(|event| std::cmp::Reverse(event.occurred_at));
        set_events(&mut fixture, events);
        fixture
    }

    proptest! {
        /// Folding simultaneous detections is idempotent: however many times the same detection is repeated, the number of rows and the per-day breakdown do not change
        #[test]
        fn folding_ignores_how_many_times_a_detection_repeats(spec in spec()) {
            let once = build(&spec, false);
            let repeated = build(&spec, true);

            let shape = |fixture: &Fixture| -> Vec<(String, usize)> {
                rows(fixture).iter().map(|g| (g.key.clone(), g.entries.len())).collect()
            };
            prop_assert_eq!(shape(&once), shape(&repeated));
            prop_assert_eq!(
                activity(&once).unwrap().unread_count,
                activity(&repeated).unwrap().unread_count
            );
        }

        /// The per-day groups are newest first, every event is in exactly one group, and keys are not duplicated
        #[test]
        fn day_groups_partition_the_entries_newest_first(spec in spec()) {
            let fixture = build(&spec, false);

            let view = activity(&fixture).unwrap();

            let total: usize = view.groups.iter().map(|g| g.entries.len()).sum();
            prop_assert_eq!(total, view.unread_count);
            prop_assert_eq!(total, spec.len());
            let mut keys: Vec<_> = view.groups.iter().map(|g| g.key.clone()).collect();
            keys.sort();
            keys.dedup();
            prop_assert_eq!(keys.len(), view.groups.len());
            let times: Vec<_> = view.groups.iter().flat_map(|g| g.entries.iter().map(|e| e.occurred_at)).collect();
            prop_assert!(times.windows(2).all(|pair| pair[0] >= pair[1]));
        }
    }
}
