use super::*;
use crate::test_support as td;

fn session(search_query: &str) -> QueryEditorSession {
    let mut query = td::query_with(1, "q", ChannelId::from_u128(7));
    query.search_query = search_query.to_owned();
    QueryEditorSession::open(query)
}

fn edit(session: &mut QueryEditorSession, edit: QueryEdit) {
    session.apply(edit);
}

#[test]
fn opens_in_form_mode_when_the_search_query_fits_the_form() {
    let session = session("is:open is:issue assignee:@me label:bug -label:wip repo:o/n");

    assert_eq!(session.mode, EditorMode::Form);
    assert_eq!(session.form.kind, Kind::Issue);
    assert_eq!(session.form.involvement, Some(Involvement::Assigned));
    assert_eq!(session.include_labels_text, "bug");
    assert_eq!(session.exclude_labels_text, "wip");
    assert_eq!(session.form.repo, "o/n");
    assert!(!session.shows_form_unavailable_hint);
}

#[test]
fn opens_in_raw_mode_without_a_hint_when_the_search_query_cannot_be_a_form() {
    let session = session("is:open is:pr \"quoted\"");

    assert_eq!(session.mode, EditorMode::Raw);
    assert!(!session.shows_form_unavailable_hint);
    assert_eq!(session.query.search_query, "is:open is:pr \"quoted\"");
}

#[test]
fn opening_rewrites_a_search_query_that_differs_from_the_default_form_into_canonical_form() {
    // If the parsed form differs from the default form, a rebuild runs (`onChange(of: form)` in the Swift version)
    let session = session("is:open  is:issue   assignee:@me");

    assert_eq!(session.query.search_query, "is:open is:issue assignee:@me");
}

#[test]
fn opening_keeps_a_non_canonical_search_query_that_parses_to_the_default_form() {
    // If the parse result equals the default form, `onChange` does not fire, and the search expression stays as it is
    let session = session("is:open  is:pr review-requested:@me");

    assert_eq!(
        session.query.search_query,
        "is:open  is:pr review-requested:@me"
    );
}

#[test]
fn opening_expands_a_comma_exclude_label_into_separate_labels() {
    let session = session("is:open is:pr review-requested:@me -label:a,b");

    assert_eq!(session.exclude_labels_text, "a,b");
    assert_eq!(session.form.exclude_labels, ["a", "b"]);
    assert_eq!(
        session.query.search_query,
        "is:open is:pr review-requested:@me -label:a -label:b"
    );
}

#[test]
fn opening_expands_a_comma_label_into_separate_labels() {
    // What is held is text, so `a,b` splits into 2 labels on reload (OR becomes AND)
    let session = session("is:open is:pr review-requested:@me label:a,b");

    assert_eq!(session.include_labels_text, "a,b");
    assert_eq!(session.form.include_labels, ["a", "b"]);
    assert_eq!(
        session.query.search_query,
        "is:open is:pr review-requested:@me label:a label:b"
    );
}

#[test]
fn form_edits_rebuild_the_search_query() {
    let mut session = session("is:open is:pr review-requested:@me");

    edit(&mut session, QueryEdit::Kind { kind: Kind::Issue });
    assert_eq!(
        session.query.search_query,
        "is:open is:issue review-requested:@me"
    );
    edit(&mut session, QueryEdit::Involvement { involvement: None });
    assert_eq!(session.query.search_query, "is:open is:issue");
    edit(
        &mut session,
        QueryEdit::Repo {
            repo: "org:acme".to_owned(),
        },
    );
    assert_eq!(session.query.search_query, "is:open is:issue org:acme");
    edit(
        &mut session,
        QueryEdit::IncludeLabels {
            text: "bug, need_review ,".to_owned(),
        },
    );
    assert_eq!(session.include_labels_text, "bug, need_review ,");
    assert_eq!(
        session.query.search_query,
        "is:open is:issue label:bug label:need_review org:acme"
    );
    edit(
        &mut session,
        QueryEdit::ExcludeLabels {
            text: "wip".to_owned(),
        },
    );
    assert_eq!(
        session.query.search_query,
        "is:open is:issue label:bug label:need_review -label:wip org:acme"
    );
}

#[test]
fn a_label_text_edit_that_does_not_change_the_labels_keeps_the_text_and_the_query() {
    let mut session = session("is:open is:pr review-requested:@me label:bug");

    edit(
        &mut session,
        QueryEdit::IncludeLabels {
            text: "bug,".to_owned(),
        },
    );

    assert_eq!(session.include_labels_text, "bug,");
    assert_eq!(
        session.query.search_query,
        "is:open is:pr review-requested:@me label:bug"
    );
}

#[test]
fn attribute_edits_change_only_the_query_fields() {
    let mut session = session("is:open is:pr review-requested:@me");
    let host = HostId::from_u128(5);
    let channel = ChannelId::from_u128(8);

    edit(
        &mut session,
        QueryEdit::Name {
            name: "新しい名前".to_owned(),
        },
    );
    edit(
        &mut session,
        QueryEdit::Host {
            host_id: Some(host),
        },
    );
    edit(
        &mut session,
        QueryEdit::Channel {
            channel_id: channel,
        },
    );

    assert_eq!(session.query.name, "新しい名前");
    assert_eq!(session.query.host_id, Some(host));
    assert_eq!(session.query.channel_id, channel);
    assert_eq!(
        session.query.search_query,
        "is:open is:pr review-requested:@me"
    );
    edit(&mut session, QueryEdit::Host { host_id: None });
    assert_eq!(session.query.host_id, None);
}

#[test]
fn raw_mode_edits_the_search_query_directly() {
    let mut session = session("is:open is:pr review-requested:@me");
    edit(
        &mut session,
        QueryEdit::Mode {
            mode: EditorMode::Raw,
        },
    );

    edit(
        &mut session,
        QueryEdit::SearchQuery {
            text: "is:open author:@me sort:updated".to_owned(),
        },
    );

    assert_eq!(session.mode, EditorMode::Raw);
    assert_eq!(
        session.query.search_query,
        "is:open author:@me sort:updated"
    );
}

#[test]
fn search_query_and_form_edits_are_ignored_outside_their_mode() {
    let mut form_mode = session("is:open is:pr review-requested:@me");
    edit(
        &mut form_mode,
        QueryEdit::SearchQuery {
            text: "x".to_owned(),
        },
    );
    assert_eq!(
        form_mode.query.search_query,
        "is:open is:pr review-requested:@me"
    );

    let mut raw = session("is:open is:pr review-requested:@me");
    edit(
        &mut raw,
        QueryEdit::Mode {
            mode: EditorMode::Raw,
        },
    );
    edit(&mut raw, QueryEdit::Kind { kind: Kind::Issue });
    edit(&mut raw, QueryEdit::Involvement { involvement: None });
    edit(
        &mut raw,
        QueryEdit::Repo {
            repo: "o/n".to_owned(),
        },
    );
    edit(
        &mut raw,
        QueryEdit::IncludeLabels {
            text: "a".to_owned(),
        },
    );
    edit(
        &mut raw,
        QueryEdit::ExcludeLabels {
            text: "b".to_owned(),
        },
    );
    assert_eq!(raw.query.search_query, "is:open is:pr review-requested:@me");
    assert_eq!(raw.include_labels_text, "");
}

#[test]
fn switching_to_form_with_a_parsable_query_loads_the_form_and_canonicalizes_a_changed_one() {
    let mut session = session("is:open is:pr review-requested:@me");
    edit(
        &mut session,
        QueryEdit::Mode {
            mode: EditorMode::Raw,
        },
    );
    edit(
        &mut session,
        QueryEdit::SearchQuery {
            text: "is:open  is:issue assignee:@me".to_owned(),
        },
    );

    edit(
        &mut session,
        QueryEdit::Mode {
            mode: EditorMode::Form,
        },
    );

    assert_eq!(session.mode, EditorMode::Form);
    assert_eq!(session.form.kind, Kind::Issue);
    assert_eq!(session.query.search_query, "is:open is:issue assignee:@me");
    assert!(!session.shows_form_unavailable_hint);
}

#[test]
fn switching_back_to_form_with_an_unchanged_form_keeps_the_typed_search_query() {
    // If it parses to the same content as the previous form, `onChange` does not fire, so a search expression with different whitespace stays
    let mut session = session("is:open is:pr review-requested:@me");
    edit(
        &mut session,
        QueryEdit::Mode {
            mode: EditorMode::Raw,
        },
    );
    edit(
        &mut session,
        QueryEdit::SearchQuery {
            text: "is:open  is:pr  review-requested:@me".to_owned(),
        },
    );

    edit(
        &mut session,
        QueryEdit::Mode {
            mode: EditorMode::Form,
        },
    );

    assert_eq!(session.mode, EditorMode::Form);
    assert_eq!(
        session.query.search_query,
        "is:open  is:pr  review-requested:@me"
    );
}

#[test]
fn switching_to_form_with_an_unparsable_query_stays_raw_and_shows_the_hint() {
    let mut session = session("is:open is:pr review-requested:@me");
    edit(
        &mut session,
        QueryEdit::Mode {
            mode: EditorMode::Raw,
        },
    );
    edit(
        &mut session,
        QueryEdit::SearchQuery {
            text: "is:open is:pr sort:updated".to_owned(),
        },
    );

    edit(
        &mut session,
        QueryEdit::Mode {
            mode: EditorMode::Form,
        },
    );

    assert_eq!(session.mode, EditorMode::Raw);
    assert!(session.shows_form_unavailable_hint);
    assert_eq!(session.query.search_query, "is:open is:pr sort:updated");
}

#[test]
fn editing_the_raw_search_query_clears_the_hint() {
    let mut session = session("is:open is:pr \"x\"");
    edit(
        &mut session,
        QueryEdit::Mode {
            mode: EditorMode::Form,
        },
    );
    assert!(session.shows_form_unavailable_hint);

    // The search expression does not change for the same string, so the hint does not disappear
    edit(
        &mut session,
        QueryEdit::SearchQuery {
            text: "is:open is:pr \"x\"".to_owned(),
        },
    );
    assert!(session.shows_form_unavailable_hint);

    edit(
        &mut session,
        QueryEdit::SearchQuery {
            text: "is:open is:pr".to_owned(),
        },
    );
    assert!(!session.shows_form_unavailable_hint);
}

#[test]
fn switching_to_the_current_mode_changes_nothing() {
    let mut form = session("is:open is:pr review-requested:@me");
    let before = form.clone();
    edit(
        &mut form,
        QueryEdit::Mode {
            mode: EditorMode::Form,
        },
    );
    assert_eq!(form, before);

    let mut raw = session("is:open is:pr \"x\"");
    let before = raw.clone();
    edit(
        &mut raw,
        QueryEdit::Mode {
            mode: EditorMode::Raw,
        },
    );
    assert_eq!(raw, before);
}

#[test]
fn form_to_raw_keeps_the_search_query_and_the_form() {
    let mut session = session("is:open is:pr review-requested:@me label:bug");

    edit(
        &mut session,
        QueryEdit::Mode {
            mode: EditorMode::Raw,
        },
    );

    assert_eq!(
        session.query.search_query,
        "is:open is:pr review-requested:@me label:bug"
    );
    assert_eq!(session.include_labels_text, "bug");
}

#[test]
fn parse_labels_splits_on_commas_trims_blanks_and_drops_empty_items() {
    assert_eq!(
        parse_labels("bug, need_review ,,  "),
        ["bug", "need_review"]
    );
    assert_eq!(parse_labels(""), Vec::<String>::new());
    assert_eq!(parse_labels(" a b , c"), ["a b", "c"]);
    // Drops full-width spaces and tabs. Line breaks are not treated as whitespace
    assert_eq!(parse_labels("\u{3000}a\t, b\n"), ["a", "b\n"]);
    assert_eq!(parse_labels("\u{00A0}x\u{2003}"), ["x"]);
}
