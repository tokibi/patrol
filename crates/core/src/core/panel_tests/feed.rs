use super::*;
use crate::ids::QueryId;
use crate::models::{
    Check, CheckState, HostErrorKind, HostIssue, LabelTag, PullRequest, QueryError, Reviewer,
    ReviewerState,
};
use crate::test_data;
use crate::test_support as td;
use crate::view_state::{ChannelSection, FeedBody, FeedScope};
use crate::view_state::{ChecksView, CiGlyph, FeedEmpty, ItemView, PullRequestRow, QueryGroupView};

fn groups(fixture: &Fixture) -> Vec<QueryGroupView> {
    match feed(fixture).body {
        FeedBody::Groups { groups } => groups,
        FeedBody::Empty { .. } => panic!("空のフィード"),
        FeedBody::Channels { .. } => panic!("複数チャンネルのフィード"),
    }
}

fn tick(fixture: &mut Fixture, queries: Vec<crate::models::QuerySnapshot>) {
    fixture
        .core
        .finish_tick(TickOutcome::Updated(td::snapshot(queries), Vec::new()));
}

fn pr_row(item: &ItemView) -> &PullRequestRow {
    match item {
        ItemView::PullRequest(row) => row,
        ItemView::Issue(_) => panic!("issue行"),
    }
}

fn pr_with_checks(id: &str, states: &[CheckState], total: i64) -> PullRequest {
    PullRequest {
        id: id.to_owned(),
        checks: states
            .iter()
            .enumerate()
            .map(|(index, state)| Check {
                name: format!("check{index}"),
                state: *state,
                url: (index == 0).then(|| test_data::url("https://ci.example.com/1")),
            })
            .collect(),
        checks_total_count: total,
        ..test_data::pr()
    }
}

fn pr_item_of(pr: PullRequest) -> WorkItem {
    WorkItem::PullRequest(Box::new(pr))
}

fn one_query_fixture() -> Fixture {
    let store = Arc::new(MemoryStore::new());
    seed(
        &store,
        &[work(), quiet()],
        &[
            work_query(),
            td::query_with(0x13, "2つ目", work().id),
            quiet_query(),
        ],
        &[GitHubHost::dot_com()],
    );
    new_core(&store)
}

#[test]
fn the_header_names_the_displayed_channel() {
    let fixture = one_query_fixture();

    let FeedScope::Channel { channel } = feed(&fixture).header.scope else {
        panic!("not a single channel");
    };

    assert_eq!(
        (channel.name.as_str(), channel.symbol.as_str()),
        ("仕事", "briefcase")
    );
}

#[test]
fn groups_follow_the_configured_order_of_the_displayed_channel_only() {
    let fixture = one_query_fixture();

    let names: Vec<_> = groups(&fixture)
        .iter()
        .map(|group| group.name.clone())
        .collect();

    assert_eq!(names, ["仕事のクエリ", "2つ目"]);
}

#[test]
fn an_empty_feed_says_why() {
    let store = Arc::new(MemoryStore::new());
    seed(&store, &[work()], &[], &[GitHubHost::dot_com()]);
    let fixture = new_core(&store);
    assert_eq!(
        feed(&fixture).body,
        FeedBody::Empty {
            reason: FeedEmpty::NoQueries
        }
    );

    let store = Arc::new(MemoryStore::new());
    seed(&store, &[], &[], &[GitHubHost::dot_com()]);
    let fixture = new_core(&store);
    assert_eq!(
        feed(&fixture).body,
        FeedBody::Empty {
            reason: FeedEmpty::NoChannels
        }
    );
    assert_eq!(feed(&fixture).header.scope, FeedScope::None);
}

fn sections(fixture: &Fixture) -> Vec<ChannelSection> {
    match feed(fixture).body {
        FeedBody::Channels { sections } => sections,
        body => panic!("not sections: {body:?}"),
    }
}

fn section_names(sections: &[ChannelSection]) -> Vec<(&str, Vec<&str>)> {
    sections
        .iter()
        .map(|section| {
            (
                section.channel.name.as_str(),
                section
                    .groups
                    .iter()
                    .map(|group| group.name.as_str())
                    .collect(),
            )
        })
        .collect()
}

#[test]
fn several_displayed_channels_are_counted_in_the_header_and_split_into_sections() {
    let mut fixture = one_query_fixture();

    act(
        &mut fixture,
        Action::ToggleChannel {
            channel_id: quiet().id,
        },
    );

    assert_eq!(
        feed(&fixture).header.scope,
        FeedScope::Channels { count: 2 }
    );
    let sections = sections(&fixture);
    assert_eq!(
        section_names(&sections),
        [
            ("仕事", vec!["仕事のクエリ", "2つ目"]),
            ("静か", vec!["静かなクエリ"]),
        ]
    );
    assert_eq!(sections[1].channel.symbol, "moon");
}

#[test]
fn a_displayed_channel_without_queries_keeps_an_empty_section() {
    let store = Arc::new(MemoryStore::new());
    seed(&store, &[work(), quiet()], &[], &[GitHubHost::dot_com()]);
    let mut fixture = new_core(&store);

    act(
        &mut fixture,
        Action::ToggleChannel {
            channel_id: quiet().id,
        },
    );

    assert_eq!(
        section_names(&sections(&fixture)),
        [("仕事", Vec::new()), ("静か", Vec::new())]
    );
}

#[test]
fn a_group_counts_its_items() {
    let mut fixture = one_query_fixture();
    tick(
        &mut fixture,
        vec![td::query_snapshot(
            work_query().id,
            vec![
                td::pr_item("PR_1"),
                pr_item_of(td::pr_with("PR_2", CiState::Failure, ReviewDecision::None)),
                pr_item_of(td::pr_with("PR_3", CiState::Error, ReviewDecision::None)),
                td::issue_item("I_1"),
            ],
        )],
    );

    let group = &groups(&fixture)[0];

    assert_eq!(group.item_count, 4);
    assert_eq!(group.items.len(), 4);
    assert!(!group.collapsed);
}

#[test]
fn collapsing_a_group_hides_its_items_but_keeps_the_count_and_is_persisted() {
    let mut fixture = one_query_fixture();
    tick(
        &mut fixture,
        vec![td::query_snapshot(
            work_query().id,
            vec![pr_item_of(td::pr_with(
                "PR_2",
                CiState::Failure,
                ReviewDecision::None,
            ))],
        )],
    );

    act(
        &mut fixture,
        Action::ToggleQueryCollapsed {
            query_id: work_query().id,
        },
    );

    let group = &groups(&fixture)[0];
    assert!(group.collapsed);
    assert!(group.items.is_empty());
    assert_eq!(group.item_count, 1);
    assert!(new_core(&fixture.store)
        .core
        .state
        .is_query_collapsed(work_query().id));
    act(
        &mut fixture,
        Action::ToggleQueryCollapsed {
            query_id: work_query().id,
        },
    );
    assert_eq!(groups(&fixture)[0].items.len(), 1);
}

#[test]
fn a_query_error_is_carried_as_data_for_the_ui() {
    let mut fixture = one_query_fixture();
    let failed = crate::models::QuerySnapshot {
        error: Some(QueryError::Search {
            message: "invalid query".to_owned(),
        }),
        ..td::query_snapshot(work_query().id, Vec::new())
    };
    tick(&mut fixture, vec![failed.clone()]);

    assert_eq!(
        groups(&fixture)[0].error,
        Some(QueryError::Search {
            message: "invalid query".to_owned()
        })
    );
    assert_eq!(groups(&fixture)[1].error, None);

    let host_failed = crate::models::QuerySnapshot {
        error: Some(QueryError::Host {
            kind: HostErrorKind::Network,
            hostname: "github.com".to_owned(),
        }),
        ..failed
    };
    let mut snapshot = td::snapshot(vec![host_failed]);
    snapshot.host_issues = vec![HostIssue {
        host_id: GitHubHost::DOT_COM_ID,
        hostname: "github.com".to_owned(),
        kind: HostErrorKind::Network,
    }];
    fixture
        .core
        .finish_tick(TickOutcome::Updated(snapshot, Vec::new()));
    assert_eq!(
        groups(&fixture)[0].error,
        Some(QueryError::Host {
            kind: HostErrorKind::Network,
            hostname: "github.com".to_owned()
        })
    );
}

#[test]
fn the_ci_glyph_follows_the_rollup_state() {
    let cases = [
        (CiState::Failure, CiGlyph::Failure),
        (CiState::Error, CiGlyph::Failure),
        (CiState::Success, CiGlyph::Success),
        (CiState::Pending, CiGlyph::Pending),
        (CiState::Expected, CiGlyph::Pending),
        (CiState::None, CiGlyph::NotRun),
    ];
    for (ci_state, expected) in cases {
        let mut fixture = one_query_fixture();
        tick(
            &mut fixture,
            vec![td::query_snapshot(
                work_query().id,
                vec![pr_item_of(td::pr_with(
                    "PR_1",
                    ci_state,
                    ReviewDecision::None,
                ))],
            )],
        );

        assert_eq!(
            pr_row(&groups(&fixture)[0].items[0]).ci_glyph,
            expected,
            "{ci_state:?}"
        );
    }
}

#[test]
fn a_pull_request_row_carries_its_display_fields() {
    let mut fixture = one_query_fixture();
    let pr = PullRequest {
        is_draft: true,
        ..td::pr("PR_1")
    };
    tick(
        &mut fixture,
        vec![td::query_snapshot(work_query().id, vec![pr_item_of(pr)])],
    );

    let row = pr_row(&groups(&fixture)[0].items[0]).clone();

    assert_eq!(row.id, "PR_1");
    assert_eq!(row.title, "Fix the bug");
    assert_eq!(row.url, "https://github.com/octocat/hello/pull/12");
    assert_eq!((row.repository.as_str(), row.number), ("octocat/hello", 12));
    assert!(row.is_draft);
}

#[test]
fn labels_are_capped_at_four_with_the_overflow_counted() {
    let mut fixture = one_query_fixture();
    let label = |n: usize| LabelTag {
        name: format!("l{n}"),
        color_hex: "d73a4a".to_owned(),
    };
    let pr = |n: usize| PullRequest {
        labels: (0..n).map(label).collect(),
        ..td::pr("PR_1")
    };
    for (count, visible, overflow) in [(0, 0, 0), (4, 4, 0), (5, 4, 1), (9, 4, 5)] {
        tick(
            &mut fixture,
            vec![td::query_snapshot(
                work_query().id,
                vec![pr_item_of(pr(count))],
            )],
        );

        let labels = pr_row(&groups(&fixture)[0].items[0]).labels.clone();

        assert_eq!(
            (labels.visible.len(), labels.overflow),
            (visible, overflow),
            "{count}"
        );
    }
    tick(
        &mut fixture,
        vec![td::query_snapshot(work_query().id, vec![pr_item_of(pr(2))])],
    );
    let labels = pr_row(&groups(&fixture)[0].items[0]).labels.clone();
    assert_eq!(labels.visible[1].name, "l1");
    assert_eq!(labels.visible[1].color_hex, "d73a4a");
}

#[test]
fn reviewers_are_capped_at_four_with_the_overflow_counted() {
    let mut fixture = one_query_fixture();
    let reviewer = |n: usize| Reviewer {
        login: format!("user{n}"),
        avatar_url: (n == 0).then(|| test_data::url("https://avatars.example.com/u0")),
        state: if n == 1 {
            ReviewerState::Approved
        } else {
            ReviewerState::Requested
        },
    };
    let pr = |n: usize| PullRequest {
        reviewers: (0..n).map(reviewer).collect(),
        ..td::pr("PR_1")
    };
    for (count, visible, overflow) in [(0, 0, 0), (4, 4, 0), (5, 4, 1), (7, 4, 3)] {
        tick(
            &mut fixture,
            vec![td::query_snapshot(
                work_query().id,
                vec![pr_item_of(pr(count))],
            )],
        );

        let reviewers = pr_row(&groups(&fixture)[0].items[0]).reviewers.clone();

        assert_eq!(
            (reviewers.visible.len(), reviewers.overflow),
            (visible, overflow),
            "{count}"
        );
    }
    tick(
        &mut fixture,
        vec![td::query_snapshot(work_query().id, vec![pr_item_of(pr(3))])],
    );
    let reviewers = pr_row(&groups(&fixture)[0].items[0]).reviewers.clone();
    assert_eq!(
        reviewers.visible[0].avatar_url.as_deref(),
        Some("https://avatars.example.com/u0")
    );
    assert_eq!(reviewers.visible[1].state, ReviewerState::Approved);
    assert_eq!(reviewers.visible[2].avatar_url, None);
}

#[test]
fn the_check_summary_counts_states_in_triage_order_and_skips_empty_ones() {
    let mut fixture = one_query_fixture();
    let pr = pr_with_checks(
        "PR_1",
        &[
            CheckState::Skipped,
            CheckState::Success,
            CheckState::Failure,
            CheckState::Success,
            CheckState::Cancelled,
            CheckState::Failure,
            CheckState::Success,
        ],
        7,
    );
    tick(
        &mut fixture,
        vec![td::query_snapshot(work_query().id, vec![pr_item_of(pr)])],
    );

    let summary: Vec<_> = pr_row(&groups(&fixture)[0].items[0])
        .check_summary
        .iter()
        .map(|segment| (segment.state, segment.count))
        .collect();

    assert_eq!(
        summary,
        [
            (CheckState::Failure, 2),
            (CheckState::Cancelled, 1),
            (CheckState::Success, 3),
            (CheckState::Skipped, 1),
        ]
    );
}

#[test]
fn checks_are_none_collapsed_or_expanded_by_the_row_click() {
    let mut fixture = one_query_fixture();
    tick(
        &mut fixture,
        vec![td::query_snapshot(
            work_query().id,
            vec![
                td::pr_item("PR_PLAIN"),
                pr_item_of(pr_with_checks(
                    "PR_1",
                    &[
                        CheckState::Failure,
                        CheckState::Failure,
                        CheckState::Success,
                    ],
                    3,
                )),
            ],
        )],
    );
    let items = |fixture: &Fixture| groups(fixture)[0].items.clone();
    assert_eq!(pr_row(&items(&fixture)[0]).checks, ChecksView::None);
    assert_eq!(pr_row(&items(&fixture)[1]).checks, ChecksView::Collapsed);

    act(
        &mut fixture,
        Action::ToggleChecks {
            pr_id: "PR_1".to_owned(),
        },
    );
    // Opening a PR with no checks does nothing
    act(
        &mut fixture,
        Action::ToggleChecks {
            pr_id: "PR_PLAIN".to_owned(),
        },
    );

    assert_eq!(pr_row(&items(&fixture)[0]).checks, ChecksView::None);
    let ChecksView::Expanded {
        groups: check_groups,
        more,
    } = pr_row(&items(&fixture)[1]).checks.clone()
    else {
        panic!("展開されていない");
    };
    assert_eq!(more, None);
    assert_eq!(check_groups.len(), 2, "連続する同状態が1つの塊");
    assert_eq!(check_groups[0].state, CheckState::Failure);
    let names: Vec<_> = check_groups[0]
        .checks
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(names, ["check0", "check1"]);
    assert_eq!(
        check_groups[0].checks[0].url.as_deref(),
        Some("https://ci.example.com/1")
    );
    assert_eq!(check_groups[0].checks[1].url, None);
    assert_eq!(check_groups[1].state, CheckState::Success);

    act(
        &mut fixture,
        Action::ToggleChecks {
            pr_id: "PR_1".to_owned(),
        },
    );
    assert_eq!(pr_row(&items(&fixture)[1]).checks, ChecksView::Collapsed);
}

#[test]
fn separate_runs_of_the_same_state_form_separate_check_groups() {
    let mut fixture = one_query_fixture();
    tick(
        &mut fixture,
        vec![td::query_snapshot(
            work_query().id,
            vec![pr_item_of(pr_with_checks(
                "PR_1",
                &[
                    CheckState::Success,
                    CheckState::Failure,
                    CheckState::Success,
                ],
                3,
            ))],
        )],
    );
    act(
        &mut fixture,
        Action::ToggleChecks {
            pr_id: "PR_1".to_owned(),
        },
    );

    let ChecksView::Expanded {
        groups: check_groups,
        ..
    } = pr_row(&groups(&fixture)[0].items[0]).checks.clone()
    else {
        panic!("展開されていない");
    };

    assert_eq!(check_groups.len(), 3);
}

#[test]
fn an_expanded_list_links_to_the_checks_tab_when_the_fetch_was_capped() {
    let mut fixture = one_query_fixture();
    tick(
        &mut fixture,
        vec![td::query_snapshot(
            work_query().id,
            vec![pr_item_of(pr_with_checks(
                "PR_1",
                &[CheckState::Success, CheckState::Success],
                5,
            ))],
        )],
    );
    act(
        &mut fixture,
        Action::ToggleChecks {
            pr_id: "PR_1".to_owned(),
        },
    );

    let ChecksView::Expanded { more, .. } = pr_row(&groups(&fixture)[0].items[0]).checks.clone()
    else {
        panic!("展開されていない");
    };

    let more = more.unwrap();
    assert_eq!(more.count, 3);
    assert_eq!(more.url, "https://github.com/octocat/hello/pull/12/checks");
}

#[test]
fn a_total_below_the_fetched_count_shows_no_more_row() {
    let mut fixture = one_query_fixture();
    tick(
        &mut fixture,
        vec![td::query_snapshot(
            work_query().id,
            vec![pr_item_of(pr_with_checks(
                "PR_1",
                &[CheckState::Success, CheckState::Success],
                -1,
            ))],
        )],
    );
    act(
        &mut fixture,
        Action::ToggleChecks {
            pr_id: "PR_1".to_owned(),
        },
    );

    let ChecksView::Expanded { more, .. } = pr_row(&groups(&fixture)[0].items[0]).checks.clone()
    else {
        panic!("展開されていない");
    };

    assert_eq!(more, None);
}

#[test]
fn the_expanded_state_is_shared_by_every_group_showing_the_same_pull_request() {
    let mut fixture = one_query_fixture();
    let shared = || pr_item_of(pr_with_checks("PR_1", &[CheckState::Failure], 1));
    tick(
        &mut fixture,
        vec![
            td::query_snapshot(work_query().id, vec![shared()]),
            td::query_snapshot(QueryId::from_u128(0x13), vec![shared()]),
        ],
    );

    act(
        &mut fixture,
        Action::ToggleChecks {
            pr_id: "PR_1".to_owned(),
        },
    );

    for group in groups(&fixture) {
        assert!(matches!(
            pr_row(&group.items[0]).checks,
            ChecksView::Expanded { .. }
        ));
    }
}

#[test]
fn an_issue_row_carries_its_display_fields() {
    let mut fixture = one_query_fixture();
    let issue = crate::models::Issue {
        labels: vec![LabelTag {
            name: "bug".to_owned(),
            color_hex: "ff0000".to_owned(),
        }],
        ..td::issue("I_9")
    };
    tick(
        &mut fixture,
        vec![td::query_snapshot(
            work_query().id,
            vec![WorkItem::Issue(Box::new(issue))],
        )],
    );

    let ItemView::Issue(row) = groups(&fixture)[0].items[0].clone() else {
        panic!("issue行ではない");
    };

    assert_eq!(row.id, "I_9");
    assert_eq!(row.url, "https://github.com/octocat/hello/issues/34");
    assert_eq!((row.repository.as_str(), row.number), ("octocat/hello", 34));
    assert_eq!(row.labels.visible[0].name, "bug");
}

#[test]
fn opening_settings_forgets_the_expanded_checks() {
    let mut fixture = one_query_fixture();
    tick(
        &mut fixture,
        vec![td::query_snapshot(
            work_query().id,
            vec![pr_item_of(pr_with_checks(
                "PR_1",
                &[CheckState::Failure],
                1,
            ))],
        )],
    );
    act(
        &mut fixture,
        Action::ToggleChecks {
            pr_id: "PR_1".to_owned(),
        },
    );

    act(&mut fixture, Action::OpenSettings);
    act(&mut fixture, Action::CloseSettings);

    assert_eq!(
        pr_row(&groups(&fixture)[0].items[0]).checks,
        ChecksView::Collapsed
    );
}

#[test]
fn host_label_is_the_hostname_only_for_a_query_on_another_host() {
    let store = Arc::new(MemoryStore::new());
    let on_ghes = QueryConfig {
        host_id: Some(test_data::ghes().id),
        ..td::query_with(0x13, "GHES", work().id)
    };
    let on_dot_com = QueryConfig {
        host_id: Some(GitHubHost::DOT_COM_ID),
        ..td::query_with(0x14, "明示のgithub.com", work().id)
    };
    seed(
        &store,
        &[work()],
        &[work_query(), on_ghes, on_dot_com],
        &[GitHubHost::dot_com(), test_data::ghes()],
    );
    let fixture = new_core(&store);

    let labels: Vec<_> = groups(&fixture)
        .iter()
        .map(|group| group.host_label.clone())
        .collect();

    assert_eq!(labels, [None, Some("ghes.example.com".to_owned()), None]);
}

#[test]
fn a_group_links_to_its_search_on_the_dashboard_of_its_host() {
    let ghes = Some(test_data::ghes().id);
    let cases = [
        (
            "is:open is:pr review-requested:@me",
            None,
            "https://github.com/pulls?q=is%3Aopen+is%3Apr+review-requested%3A%40me",
        ),
        (
            "type:PR label:\"help wanted\" a&b",
            None,
            "https://github.com/pulls?q=type%3APR+label%3A%22help+wanted%22+a%26b",
        ),
        (
            "is:open is:issue assignee:@me",
            None,
            "https://github.com/issues?q=is%3Aopen+is%3Aissue+assignee%3A%40me",
        ),
        // A search for both kinds, and one that excludes pull requests
        (
            "involves:@me",
            None,
            "https://github.com/issues?q=involves%3A%40me",
        ),
        (
            "-is:pr author:@me",
            None,
            "https://github.com/issues?q=-is%3Apr+author%3A%40me",
        ),
        (
            "is:pr author:@me",
            ghes,
            "https://ghes.example.com/pulls?q=is%3Apr+author%3A%40me",
        ),
    ];
    for (search_query, host_id, expected) in cases {
        let store = Arc::new(MemoryStore::new());
        let query = QueryConfig {
            search_query: search_query.to_owned(),
            host_id,
            ..work_query()
        };
        seed(
            &store,
            &[work()],
            &[query],
            &[GitHubHost::dot_com(), test_data::ghes()],
        );

        assert_eq!(
            groups(&new_core(&store))[0].url.as_deref(),
            Some(expected),
            "{search_query}"
        );
    }
}

#[test]
fn a_group_whose_host_was_removed_has_no_link() {
    let store = Arc::new(MemoryStore::new());
    let query = QueryConfig {
        host_id: Some(test_data::ghes().id),
        ..work_query()
    };
    seed(&store, &[work()], &[query], &[GitHubHost::dot_com()]);

    assert_eq!(groups(&new_core(&store))[0].url, None);
}

#[test]
fn a_group_carries_the_search_query_of_its_config() {
    let fixture = one_query_fixture();

    let queries: Vec<_> = groups(&fixture)
        .iter()
        .map(|group| group.search_query.clone())
        .collect();

    assert_eq!(
        queries,
        [
            work_query().search_query,
            td::query_with(0x13, "2つ目", work().id).search_query
        ]
    );
    assert!(!queries[0].is_empty());
}

#[test]
fn rows_carry_the_updated_at_of_their_item() {
    let mut fixture = one_query_fixture();
    let pr = PullRequest {
        updated_at: test_data::at(1_700_000_123),
        ..td::pr("PR_1")
    };
    let issue = crate::models::Issue {
        updated_at: test_data::at(1_700_000_456),
        ..td::issue("ISSUE_1")
    };
    tick(
        &mut fixture,
        vec![td::query_snapshot(
            work_query().id,
            vec![pr_item_of(pr), WorkItem::Issue(Box::new(issue))],
        )],
    );

    let items = groups(&fixture).remove(0).items;

    let ItemView::PullRequest(pr_row) = &items[0] else {
        panic!("PR行ではない");
    };
    let ItemView::Issue(issue_row) = &items[1] else {
        panic!("issue行ではない");
    };
    assert_eq!(pr_row.updated_at, test_data::at(1_700_000_123));
    assert_eq!(issue_row.updated_at, test_data::at(1_700_000_456));
}
