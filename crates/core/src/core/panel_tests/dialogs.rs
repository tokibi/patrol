use super::*;
use crate::action::ChannelEdit;
use crate::channels::ChannelConfig;
use crate::dialog::{EditorMode, QueryEdit, SYMBOL_PALETTE};
use crate::ids::{ChannelId, QueryId};
use crate::query_form::{Involvement, Kind};
use crate::test_data;
use crate::view_state::{
    ChannelDeleteView, ChannelEditorView, ConditionView, DialogView, QueryEditorView,
};

fn query_editor(fixture: &Fixture) -> QueryEditorView {
    match fixture.core.view().dialog {
        Some(DialogView::QueryEditor(view)) => view,
        other => panic!("クエリエディタではない: {other:?}"),
    }
}

fn channel_editor(fixture: &Fixture) -> ChannelEditorView {
    match fixture.core.view().dialog {
        Some(DialogView::ChannelEditor(view)) => view,
        other => panic!("チャンネルエディタではない: {other:?}"),
    }
}

fn stored_query(fixture: &Fixture, id: QueryId) -> QueryConfig {
    QueryConfigStore::new(fixture.store.clone())
        .load(&crate::test_support::ja_names())
        .into_iter()
        .find(|query| query.id == id)
        .unwrap()
}

fn stored_channel(fixture: &Fixture, id: ChannelId) -> ChannelConfig {
    ChannelConfigStore::new(fixture.store.clone())
        .load(&crate::test_support::ja_names())
        .into_iter()
        .find(|channel| channel.id == id)
        .unwrap()
}

fn open_query(fixture: &mut Fixture, query: &QueryConfig) {
    act(fixture, Action::OpenQueryEditor { query_id: query.id });
}

// MARK: - Query editor

#[test]
fn opening_the_query_editor_shows_the_form_of_the_query() {
    let mut fixture = two_channel_fixture();

    open_query(&mut fixture, &work_query());

    let view = query_editor(&fixture);
    assert_eq!(view.query_id, work_query().id);
    assert_eq!(view.name, "仕事のクエリ");
    assert_eq!(
        view.hosts, None,
        "ホストがgithub.comだけなら選択肢を出さない"
    );
    assert_eq!(view.host_id, None);
    assert_eq!(view.channel_id, work().id);
    let names: Vec<_> = view.channels.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["仕事", "静か"]);
    let ConditionView::Form {
        kind,
        involvement,
        search_query,
        ..
    } = view.condition
    else {
        panic!("フォームではない");
    };
    assert_eq!(kind, Kind::PullRequest);
    assert_eq!(involvement, Some(Involvement::ReviewRequested));
    assert_eq!(search_query, work_query().search_query);
}

#[test]
fn opening_an_unknown_query_shows_no_dialog() {
    let mut fixture = two_channel_fixture();

    act(
        &mut fixture,
        Action::OpenQueryEditor {
            query_id: QueryId::from_u128(0xBAD),
        },
    );

    assert_eq!(fixture.core.view().dialog, None);
}

#[test]
fn the_host_choices_appear_with_two_or_more_hosts_and_github_com_is_null() {
    let mut fixture = two_channel_fixture();
    HostStore::new(fixture.store.clone()).save(&[GitHubHost::dot_com(), test_data::ghes()]);
    fixture.core.begin_tick();

    open_query(&mut fixture, &work_query());

    let hosts = query_editor(&fixture).hosts.unwrap();
    assert_eq!(hosts.len(), 2);
    assert_eq!(
        (hosts[0].value, hosts[0].hostname.as_str()),
        (None, "github.com")
    );
    assert_eq!(hosts[1].value, Some(test_data::ghes().id));
}

#[test]
fn a_non_canonical_query_is_rewritten_when_opened_and_saved() {
    let mut fixture = two_channel_fixture();
    let odd = QueryConfig {
        search_query: "is:issue is:open author:@me".to_owned(),
        ..work_query()
    };
    QueryConfigStore::new(fixture.store.clone()).save(&[odd.clone(), quiet_query()]);
    fixture.core.begin_tick();

    open_query(&mut fixture, &odd);

    let ConditionView::Form { search_query, .. } = query_editor(&fixture).condition else {
        panic!("フォームではない");
    };
    assert_ne!(search_query, odd.search_query, "正規形に書き換わる");
    assert_eq!(stored_query(&fixture, odd.id).search_query, search_query);
}

#[test]
fn query_edits_are_saved_immediately_and_shown() {
    let mut fixture = two_channel_fixture();
    open_query(&mut fixture, &work_query());

    act(
        &mut fixture,
        Action::EditQuery {
            edit: QueryEdit::Name {
                name: "改名".to_owned(),
            },
        },
    );
    act(
        &mut fixture,
        Action::EditQuery {
            edit: QueryEdit::Channel {
                channel_id: quiet().id,
            },
        },
    );
    act(
        &mut fixture,
        Action::EditQuery {
            edit: QueryEdit::Kind { kind: Kind::Issue },
        },
    );
    act(
        &mut fixture,
        Action::EditQuery {
            edit: QueryEdit::IncludeLabels {
                text: "bug, urgent".to_owned(),
            },
        },
    );
    act(
        &mut fixture,
        Action::EditQuery {
            edit: QueryEdit::Repo {
                repo: "o/r".to_owned(),
            },
        },
    );

    let stored = stored_query(&fixture, work_query().id);
    assert_eq!(
        (stored.name.as_str(), stored.channel_id),
        ("改名", quiet().id)
    );
    assert!(
        stored.search_query.contains("is:issue"),
        "{}",
        stored.search_query
    );
    assert!(stored.search_query.contains("repo:o/r"));
    assert!(stored.search_query.contains("label:bug"));
    let view = query_editor(&fixture);
    assert_eq!((view.name.as_str(), view.channel_id), ("改名", quiet().id));
    let ConditionView::Form {
        include_labels_text,
        search_query,
        ..
    } = view.condition
    else {
        panic!()
    };
    assert_eq!(include_labels_text, "bug, urgent");
    assert_eq!(search_query, stored.search_query);
    assert_eq!(
        fixture
            .core
            .state
            .configs
            .iter()
            .find(|q| q.id == stored.id),
        Some(&stored)
    );
}

#[test]
fn an_edit_that_changes_nothing_saves_nothing() {
    let mut fixture = two_channel_fixture();
    open_query(&mut fixture, &work_query());
    let before = fixture.store.get("sections.v1");

    act(
        &mut fixture,
        Action::EditQuery {
            edit: QueryEdit::Name {
                name: "仕事のクエリ".to_owned(),
            },
        },
    );

    assert_eq!(fixture.store.get("sections.v1"), before);
}

#[test]
fn the_condition_switches_to_raw_and_a_typed_query_is_saved() {
    let mut fixture = two_channel_fixture();
    open_query(&mut fixture, &work_query());

    act(
        &mut fixture,
        Action::EditQuery {
            edit: QueryEdit::Mode {
                mode: EditorMode::Raw,
            },
        },
    );
    act(
        &mut fixture,
        Action::EditQuery {
            edit: QueryEdit::SearchQuery {
                text: "is:open author:@me".to_owned(),
            },
        },
    );

    assert_eq!(
        query_editor(&fixture).condition,
        ConditionView::Raw {
            search_query: "is:open author:@me".to_owned(),
            form_unavailable_hint: false
        }
    );
    assert_eq!(
        stored_query(&fixture, work_query().id).search_query,
        "is:open author:@me"
    );
}

#[test]
fn newlines_in_a_raw_query_become_spaces_so_the_form_can_still_read_it() {
    let mut fixture = two_channel_fixture();
    open_query(&mut fixture, &work_query());
    for edit in [
        QueryEdit::Mode {
            mode: EditorMode::Raw,
        },
        QueryEdit::SearchQuery {
            text: "is:open is:pr\nauthor:@me".to_owned(),
        },
    ] {
        act(&mut fixture, Action::EditQuery { edit });
    }

    assert_eq!(
        stored_query(&fixture, work_query().id).search_query,
        "is:open is:pr author:@me"
    );

    act(
        &mut fixture,
        Action::EditQuery {
            edit: QueryEdit::Mode {
                mode: EditorMode::Form,
            },
        },
    );

    assert!(matches!(
        query_editor(&fixture).condition,
        ConditionView::Form { .. }
    ));
}

#[test]
fn carriage_returns_in_a_pasted_query_become_spaces_too() {
    let mut fixture = two_channel_fixture();
    open_query(&mut fixture, &work_query());
    for edit in [
        QueryEdit::Mode {
            mode: EditorMode::Raw,
        },
        QueryEdit::SearchQuery {
            text: "is:open\r\nis:issue\r".to_owned(),
        },
    ] {
        act(&mut fixture, Action::EditQuery { edit });
    }

    assert_eq!(
        stored_query(&fixture, work_query().id).search_query,
        "is:open  is:issue "
    );
}

#[test]
fn switching_back_to_the_form_with_an_unparsable_query_stays_raw_with_a_hint() {
    let mut fixture = two_channel_fixture();
    open_query(&mut fixture, &work_query());
    act(
        &mut fixture,
        Action::EditQuery {
            edit: QueryEdit::Mode {
                mode: EditorMode::Raw,
            },
        },
    );
    act(
        &mut fixture,
        Action::EditQuery {
            edit: QueryEdit::SearchQuery {
                text: "is:open (a OR b)".to_owned(),
            },
        },
    );

    act(
        &mut fixture,
        Action::EditQuery {
            edit: QueryEdit::Mode {
                mode: EditorMode::Form,
            },
        },
    );

    assert_eq!(
        query_editor(&fixture).condition,
        ConditionView::Raw {
            search_query: "is:open (a OR b)".to_owned(),
            form_unavailable_hint: true
        }
    );
}

#[test]
fn query_edits_without_a_query_editor_are_ignored() {
    let mut fixture = two_channel_fixture();
    let before = fixture.store.get("sections.v1");

    act(
        &mut fixture,
        Action::EditQuery {
            edit: QueryEdit::Name {
                name: "x".to_owned(),
            },
        },
    );
    assert!(act(&mut fixture, Action::DeleteQuery).is_empty());

    assert_eq!(fixture.store.get("sections.v1"), before);
}

#[test]
fn closing_the_query_editor_refreshes_and_deleting_the_query_removes_it() {
    let mut fixture = two_channel_fixture();
    open_query(&mut fixture, &work_query());
    assert_eq!(act(&mut fixture, Action::CloseDialog), [Effect::RefreshNow]);
    assert_eq!(fixture.core.view().dialog, None);
    assert!(
        act(&mut fixture, Action::CloseDialog).is_empty(),
        "開いていなければ何もしない"
    );

    open_query(&mut fixture, &work_query());
    let effects = act(&mut fixture, Action::DeleteQuery);

    assert_eq!(effects, [Effect::RefreshNow]);
    assert_eq!(fixture.core.view().dialog, None);
    assert_eq!(stored_query_names(&fixture), ["静かなクエリ"]);
    assert_eq!(
        fixture.core.state.configs.len(),
        1,
        "次のtickを待たずに画面へ反映する"
    );
}

// MARK: - Channel editor

#[test]
fn opening_the_channel_editor_shows_its_settings() {
    let mut fixture = two_channel_fixture();

    act(
        &mut fixture,
        Action::OpenChannelEditor {
            channel_id: work().id,
        },
    );

    let view = channel_editor(&fixture);
    assert_eq!(
        (view.name.as_str(), view.symbol.as_str()),
        ("仕事", "briefcase")
    );
    assert_eq!(view.symbol_palette.len(), SYMBOL_PALETTE.len());
    assert_eq!(view.symbol_palette[0], SYMBOL_PALETTE[0]);
    assert!(view.shows_in_menu_bar);
    assert!(view.notify_on_new_match && view.notify_on_ci_change);
    assert!(view.notify_on_review_decision && view.notify_on_new_comment);
    assert_eq!(view.member_count, 1);
    assert_eq!(
        view.delete,
        ChannelDeleteView::NeedsDestination { can_begin: true }
    );
}

#[test]
fn opening_an_unknown_channel_shows_no_dialog() {
    let mut fixture = two_channel_fixture();

    act(
        &mut fixture,
        Action::OpenChannelEditor {
            channel_id: ChannelId::from_u128(0xBAD),
        },
    );

    assert_eq!(fixture.core.view().dialog, None);
}

#[test]
fn each_channel_edit_is_saved_and_shown() {
    let mut fixture = two_channel_fixture();
    act(
        &mut fixture,
        Action::OpenChannelEditor {
            channel_id: quiet().id,
        },
    );
    let edit = |fixture: &mut Fixture, edit| act(fixture, Action::EditChannel { edit });

    edit(
        &mut fixture,
        ChannelEdit::Name {
            name: "改名".to_owned(),
        },
    );
    edit(
        &mut fixture,
        ChannelEdit::Symbol {
            symbol: SYMBOL_PALETTE[3].to_owned(),
        },
    );
    edit(&mut fixture, ChannelEdit::ShowsInMenuBar { enabled: true });
    edit(
        &mut fixture,
        ChannelEdit::NotifyOnNewMatch { enabled: true },
    );
    edit(
        &mut fixture,
        ChannelEdit::NotifyOnCiChange { enabled: true },
    );
    edit(
        &mut fixture,
        ChannelEdit::NotifyOnReviewDecision { enabled: true },
    );
    edit(
        &mut fixture,
        ChannelEdit::NotifyOnNewComment { enabled: true },
    );

    let stored = stored_channel(&fixture, quiet().id);
    assert_eq!(
        (stored.name.as_str(), stored.symbol_name.as_str()),
        ("改名", SYMBOL_PALETTE[3])
    );
    assert!(stored.shows_in_menu_bar);
    assert!(stored.notify_on_new_match && stored.notify_on_ci_change);
    assert!(stored.notify_on_review_decision && stored.notify_on_new_comment);
    let view = channel_editor(&fixture);
    assert_eq!(view.name, "改名");
    assert_eq!(view.symbol, SYMBOL_PALETTE[3]);
    assert!(view.notify_on_new_comment);
    assert_eq!(
        sidebar(&fixture).groups[1].channel.as_ref().unwrap().name,
        "改名"
    );
}

#[test]
fn each_toggle_turns_only_its_own_flag() {
    let mut fixture = two_channel_fixture();
    act(
        &mut fixture,
        Action::OpenChannelEditor {
            channel_id: work().id,
        },
    );

    act(
        &mut fixture,
        Action::EditChannel {
            edit: ChannelEdit::NotifyOnCiChange { enabled: false },
        },
    );
    let stored = stored_channel(&fixture, work().id);
    assert!(!stored.notify_on_ci_change);
    assert!(
        stored.notify_on_new_match
            && stored.notify_on_review_decision
            && stored.notify_on_new_comment
    );
    assert!(stored.shows_in_menu_bar);

    act(
        &mut fixture,
        Action::EditChannel {
            edit: ChannelEdit::ShowsInMenuBar { enabled: false },
        },
    );
    assert!(!stored_channel(&fixture, work().id).shows_in_menu_bar);
    act(
        &mut fixture,
        Action::EditChannel {
            edit: ChannelEdit::NotifyOnNewMatch { enabled: false },
        },
    );
    act(
        &mut fixture,
        Action::EditChannel {
            edit: ChannelEdit::NotifyOnReviewDecision { enabled: false },
        },
    );
    act(
        &mut fixture,
        Action::EditChannel {
            edit: ChannelEdit::NotifyOnNewComment { enabled: false },
        },
    );
    let stored = stored_channel(&fixture, work().id);
    assert!(
        !stored.notify_on_new_match
            && !stored.notify_on_review_decision
            && !stored.notify_on_new_comment
    );
}

#[test]
fn a_symbol_outside_the_palette_is_ignored() {
    let mut fixture = two_channel_fixture();
    act(
        &mut fixture,
        Action::OpenChannelEditor {
            channel_id: work().id,
        },
    );
    let before = fixture.store.get("channels.v1");

    act(
        &mut fixture,
        Action::EditChannel {
            edit: ChannelEdit::Symbol {
                symbol: "not.a.symbol".to_owned(),
            },
        },
    );

    assert_eq!(fixture.store.get("channels.v1"), before);
}

#[test]
fn channel_edits_without_a_channel_editor_are_ignored() {
    let mut fixture = two_channel_fixture();
    let before = fixture.store.get("channels.v1");

    act(
        &mut fixture,
        Action::EditChannel {
            edit: ChannelEdit::Name {
                name: "x".to_owned(),
            },
        },
    );
    act(&mut fixture, Action::BeginChannelDelete);
    act(
        &mut fixture,
        Action::ChooseDeleteDestination {
            channel_id: Some(quiet().id),
        },
    );
    act(&mut fixture, Action::CancelChannelDelete);
    act(&mut fixture, Action::DeleteChannel);

    assert_eq!(fixture.store.get("channels.v1"), before);
    assert_eq!(
        ChannelConfigStore::new(fixture.store.clone())
            .load(&crate::test_support::ja_names())
            .len(),
        2
    );
}

#[test]
fn an_empty_channel_has_no_destination_stage() {
    let mut fixture = two_channel_fixture();
    act(
        &mut fixture,
        Action::AddChannel {
            name: "新しいチャンネル".to_owned(),
        },
    );

    act(&mut fixture, Action::BeginChannelDelete);

    assert_eq!(channel_editor(&fixture).delete, ChannelDeleteView::Direct);
}

#[test]
fn an_empty_channel_is_deleted_directly() {
    let mut fixture = two_channel_fixture();
    act(
        &mut fixture,
        Action::AddChannel {
            name: "新しいチャンネル".to_owned(),
        },
    );
    assert_eq!(channel_editor(&fixture).delete, ChannelDeleteView::Direct);

    act(&mut fixture, Action::DeleteChannel);

    assert_eq!(fixture.core.view().dialog, None);
    assert_eq!(sidebar(&fixture).groups.len(), 2);
}

#[test]
fn a_channel_with_queries_needs_a_destination_before_it_can_be_deleted() {
    let mut fixture = two_channel_fixture();
    act(
        &mut fixture,
        Action::OpenChannelEditor {
            channel_id: work().id,
        },
    );

    // Cannot delete before a destination is chosen
    act(&mut fixture, Action::DeleteChannel);
    assert_eq!(
        ChannelConfigStore::new(fixture.store.clone())
            .load(&crate::test_support::ja_names())
            .len(),
        2
    );
    // A destination is not accepted unless in the second step
    act(
        &mut fixture,
        Action::ChooseDeleteDestination {
            channel_id: Some(quiet().id),
        },
    );
    assert_eq!(
        channel_editor(&fixture).delete,
        ChannelDeleteView::NeedsDestination { can_begin: true }
    );

    act(&mut fixture, Action::BeginChannelDelete);
    assert_eq!(
        channel_editor(&fixture).delete,
        ChannelDeleteView::ChoosingDestination {
            destinations: vec![crate::view_state::ChannelOption {
                id: quiet().id,
                name: "静か".to_owned()
            }],
            selected: None,
            can_confirm: false,
        }
    );
    act(&mut fixture, Action::DeleteChannel);
    assert_eq!(
        ChannelConfigStore::new(fixture.store.clone())
            .load(&crate::test_support::ja_names())
            .len(),
        2,
        "移動先未選択では消えない"
    );

    act(
        &mut fixture,
        Action::ChooseDeleteDestination {
            channel_id: Some(quiet().id),
        },
    );
    let ChannelDeleteView::ChoosingDestination {
        selected,
        can_confirm,
        ..
    } = channel_editor(&fixture).delete
    else {
        panic!();
    };
    assert_eq!((selected, can_confirm), (Some(quiet().id), true));

    act(&mut fixture, Action::DeleteChannel);

    assert_eq!(fixture.core.view().dialog, None);
    let channels =
        ChannelConfigStore::new(fixture.store.clone()).load(&crate::test_support::ja_names());
    assert_eq!(channels, [quiet()]);
    let queries =
        QueryConfigStore::new(fixture.store.clone()).load(&crate::test_support::ja_names());
    assert!(
        queries.iter().all(|q| q.channel_id == quiet().id),
        "所属クエリは移動先へ付け替わる"
    );
    assert_eq!(queries.len(), 2);
    assert_eq!(fixture.core.state.configs, queries);
    assert_eq!(group(&fixture, 0).queries.len(), 2);
}

#[test]
fn the_destination_cannot_be_the_channel_itself_or_an_unknown_one_and_can_be_cleared() {
    let mut fixture = two_channel_fixture();
    act(
        &mut fixture,
        Action::OpenChannelEditor {
            channel_id: work().id,
        },
    );
    act(&mut fixture, Action::BeginChannelDelete);
    act(
        &mut fixture,
        Action::ChooseDeleteDestination {
            channel_id: Some(quiet().id),
        },
    );

    act(
        &mut fixture,
        Action::ChooseDeleteDestination {
            channel_id: Some(work().id),
        },
    );
    act(
        &mut fixture,
        Action::ChooseDeleteDestination {
            channel_id: Some(ChannelId::from_u128(0xBAD)),
        },
    );
    let ChannelDeleteView::ChoosingDestination { selected, .. } = channel_editor(&fixture).delete
    else {
        panic!()
    };
    assert_eq!(selected, Some(quiet().id), "不正な移動先は選択を変えない");

    act(
        &mut fixture,
        Action::ChooseDeleteDestination { channel_id: None },
    );
    let ChannelDeleteView::ChoosingDestination {
        selected,
        can_confirm,
        ..
    } = channel_editor(&fixture).delete
    else {
        panic!()
    };
    assert_eq!((selected, can_confirm), (None, false));
}

#[test]
fn cancelling_returns_to_the_first_stage() {
    let mut fixture = two_channel_fixture();
    act(
        &mut fixture,
        Action::OpenChannelEditor {
            channel_id: work().id,
        },
    );
    act(&mut fixture, Action::BeginChannelDelete);

    act(&mut fixture, Action::CancelChannelDelete);

    assert_eq!(
        channel_editor(&fixture).delete,
        ChannelDeleteView::NeedsDestination { can_begin: true }
    );
}

#[test]
fn the_only_channel_with_queries_cannot_be_deleted() {
    let store = Arc::new(MemoryStore::new());
    seed(&store, &[work()], &[work_query()], &[GitHubHost::dot_com()]);
    let mut fixture = new_core(&store);
    act(
        &mut fixture,
        Action::OpenChannelEditor {
            channel_id: work().id,
        },
    );
    assert_eq!(
        channel_editor(&fixture).delete,
        ChannelDeleteView::NeedsDestination { can_begin: false }
    );

    act(&mut fixture, Action::BeginChannelDelete);

    assert_eq!(
        channel_editor(&fixture).delete,
        ChannelDeleteView::NeedsDestination { can_begin: false }
    );
    act(&mut fixture, Action::DeleteChannel);
    assert_eq!(
        ChannelConfigStore::new(fixture.store.clone())
            .load(&crate::test_support::ja_names())
            .len(),
        1
    );
}

#[test]
fn closing_the_channel_editor_refreshes_nothing() {
    let mut fixture = two_channel_fixture();
    act(
        &mut fixture,
        Action::OpenChannelEditor {
            channel_id: work().id,
        },
    );

    assert!(act(&mut fixture, Action::CloseDialog).is_empty());
    assert_eq!(fixture.core.view().dialog, None);
}

#[test]
fn a_dialog_whose_channel_vanished_is_not_shown() {
    let mut fixture = two_channel_fixture();
    act(
        &mut fixture,
        Action::OpenChannelEditor {
            channel_id: quiet().id,
        },
    );
    ChannelConfigStore::new(fixture.store.clone()).save(&[work()]);
    fixture.core.reload_channels();

    assert_eq!(fixture.core.view().dialog, None);
}
