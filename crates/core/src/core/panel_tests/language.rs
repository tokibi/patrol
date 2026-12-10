use super::*;
use crate::channels::ChannelConfig;
use crate::locale::Language;

fn en_fixture() -> Fixture {
    new_core_with_locale(&Arc::new(MemoryStore::new()), Locale::En)
}

fn channel_names(fixture: &Fixture) -> Vec<String> {
    sidebar(fixture)
        .groups
        .iter()
        .filter_map(|group| group.channel.as_ref().map(|channel| channel.name.clone()))
        .collect()
}

fn query_names(fixture: &Fixture) -> Vec<String> {
    sidebar(fixture)
        .groups
        .iter()
        .flat_map(|group| group.queries.iter().map(|query| query.name.clone()))
        .collect()
}

#[test]
fn the_view_carries_the_resolved_locale_and_the_chosen_language() {
    let mut fixture = en_fixture();
    assert_eq!(fixture.core.view().locale, Locale::En);

    act(&mut fixture, Action::OpenSettings);
    assert_eq!(settings(&fixture).language, Language::System);

    act(
        &mut fixture,
        Action::SetLanguage {
            language: Language::Ja,
        },
    );
    assert_eq!(fixture.core.view().locale, Locale::Ja);
    assert_eq!(settings(&fixture).language, Language::Ja);

    act(
        &mut fixture,
        Action::SetLanguage {
            language: Language::System,
        },
    );
    assert_eq!(
        fixture.core.view().locale,
        Locale::En,
        "Systemはメモリ上のOSの言語に戻る"
    );
    assert_eq!(settings(&fixture).language, Language::System);
}

#[test]
fn set_language_asks_the_shell_to_apply_the_resolved_locale() {
    let mut fixture = en_fixture();

    let effects = act(
        &mut fixture,
        Action::SetLanguage {
            language: Language::Ja,
        },
    );
    assert_eq!(effects, [Effect::ApplyLocale(Locale::Ja)]);

    let effects = act(
        &mut fixture,
        Action::SetLanguage {
            language: Language::System,
        },
    );
    assert_eq!(effects, [Effect::ApplyLocale(Locale::En)]);
}

#[test]
fn the_language_is_persisted_and_a_new_core_reads_it() {
    let store = Arc::new(MemoryStore::new());
    let mut fixture = new_core_with_locale(&store, Locale::En);
    act(
        &mut fixture,
        Action::SetLanguage {
            language: Language::Ja,
        },
    );
    assert_eq!(store.get("language").as_deref(), Some("\"ja\""));

    let restarted = new_core_with_locale(&store, Locale::En);

    assert_eq!(restarted.core.locale(), Locale::Ja);
    assert_eq!(restarted.core.view().locale, Locale::Ja);
}

#[test]
fn an_empty_store_is_seeded_in_the_locale_of_the_system() {
    let english = en_fixture();
    assert_eq!(channel_names(&english), ["Default", "Muted"]);
    assert_eq!(
        query_names(&english),
        ["Review requests", "My pull requests", "Assigned issues"]
    );

    let japanese = new_core(&Arc::new(MemoryStore::new()));
    assert_eq!(channel_names(&japanese), ["デフォルト", "通知なし"]);
    assert_eq!(
        query_names(&japanese),
        ["レビュー依頼", "自分のPR", "アサインissue"]
    );
}

#[test]
fn seeded_channels_and_presets_keep_the_language_of_the_first_launch() {
    let mut fixture = en_fixture();

    act(
        &mut fixture,
        Action::SetLanguage {
            language: Language::Ja,
        },
    );
    fixture.core.begin_tick();

    assert_eq!(channel_names(&fixture), ["Default", "Muted"]);
    assert_eq!(
        query_names(&fixture),
        ["Review requests", "My pull requests", "Assigned issues"]
    );
}

#[test]
fn new_channels_and_queries_use_the_name_the_ui_sends() {
    let mut fixture = en_fixture();

    act(
        &mut fixture,
        Action::AddChannel {
            name: "Sent by the UI".to_owned(),
        },
    );
    act(&mut fixture, Action::CloseDialog);
    assert_eq!(channel_names(&fixture).last().unwrap(), "Sent by the UI");
    act(
        &mut fixture,
        Action::AddQuery {
            channel_id: ChannelConfig::DEFAULT_CHANNEL_ID,
            name: "Query from the UI".to_owned(),
        },
    );
    assert!(query_names(&fixture).contains(&"Query from the UI".to_owned()));
}

#[test]
fn the_exported_file_header_is_the_same_in_every_language() {
    let mut fixture = en_fixture();
    let english = fixture.core.export_settings_file().unwrap();
    assert!(english.starts_with("# Patrol channels and queries\nversion: 1\n"));

    act(
        &mut fixture,
        Action::SetLanguage {
            language: Language::Ja,
        },
    );
    let japanese = fixture.core.export_settings_file().unwrap();
    assert!(japanese.starts_with("# Patrol channels and queries\nversion: 1\n"));
}
