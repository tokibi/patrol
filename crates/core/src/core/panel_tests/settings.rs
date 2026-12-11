use super::*;
use crate::action::FileFailure;
use crate::settings_file::{SettingsFileError, SettingsFileErrorKind};
use crate::shell_settings::Shortcut;
use crate::shortcut_keys::ModifierKeys;
use crate::test_data;
use crate::view_state::NoticeView;
use crate::view_state::{AddHostView, DialogView};

fn ghes() -> GitHubHost {
    test_data::ghes()
}

fn settings_fixture() -> Fixture {
    let mut fixture = two_channel_fixture();
    act(&mut fixture, Action::OpenSettings);
    fixture
}

fn host_names(fixture: &Fixture) -> Vec<String> {
    settings(fixture)
        .hosts
        .into_iter()
        .map(|host| host.hostname)
        .collect()
}

fn type_hostname(fixture: &mut Fixture, text: &str) {
    act(fixture, Action::StartAddingHost);
    act(
        fixture,
        Action::EditNewHostname {
            text: text.to_owned(),
        },
    );
}

// MARK: - Screen

#[test]
fn settings_open_close_and_toggle() {
    let mut fixture = two_channel_fixture();

    act(&mut fixture, Action::ToggleSettings);
    assert!(matches!(
        fixture.core.view().screen,
        ScreenView::Settings { .. }
    ));
    act(&mut fixture, Action::ToggleSettings);
    assert!(matches!(
        fixture.core.view().screen,
        ScreenView::Main { .. }
    ));
    act(&mut fixture, Action::OpenSettings);
    act(&mut fixture, Action::CloseSettings);
    assert!(matches!(
        fixture.core.view().screen,
        ScreenView::Main { .. }
    ));
}

#[test]
fn leaving_settings_drops_a_half_typed_hostname() {
    let mut fixture = settings_fixture();
    type_hostname(&mut fixture, "ghes");

    act(&mut fixture, Action::CloseSettings);
    act(&mut fixture, Action::OpenSettings);

    assert_eq!(settings(&fixture).add_host, AddHostView::Closed);
}

// MARK: - Hosts

#[test]
fn the_host_list_marks_github_com_as_the_default() {
    let fixture = settings_fixture();

    let view = settings(&fixture);

    assert_eq!(view.hosts.len(), 1);
    assert_eq!(view.hosts[0].hostname, "github.com");
    assert!(view.hosts[0].is_default);
    assert_eq!(view.hosts[0].poll_interval, 60.0);
    assert_eq!(view.poll_interval_choices, [30.0, 60.0, 300.0]);
}

#[test]
fn the_add_host_input_opens_and_closes_without_losing_the_text_between_edits() {
    let mut fixture = settings_fixture();
    assert_eq!(settings(&fixture).add_host, AddHostView::Closed);

    act(&mut fixture, Action::StartAddingHost);
    assert_eq!(
        settings(&fixture).add_host,
        AddHostView::Open {
            text: String::new(),
            hostname: None
        }
    );
    act(
        &mut fixture,
        Action::EditNewHostname {
            text: "GHES.example.com".to_owned(),
        },
    );
    // The reopen operation does not clear the text being entered
    act(&mut fixture, Action::StartAddingHost);
    assert_eq!(
        settings(&fixture).add_host,
        AddHostView::Open {
            text: "GHES.example.com".to_owned(),
            hostname: Some("ghes.example.com".to_owned())
        }
    );

    act(&mut fixture, Action::CancelAddingHost);
    assert_eq!(settings(&fixture).add_host, AddHostView::Closed);
}

#[test]
fn typing_is_ignored_while_the_input_is_closed_or_on_the_main_screen() {
    let mut fixture = settings_fixture();
    act(
        &mut fixture,
        Action::EditNewHostname {
            text: "x".to_owned(),
        },
    );
    assert_eq!(settings(&fixture).add_host, AddHostView::Closed);

    act(&mut fixture, Action::CloseSettings);
    act(&mut fixture, Action::StartAddingHost);
    act(
        &mut fixture,
        Action::EditNewHostname {
            text: "x".to_owned(),
        },
    );
    act(&mut fixture, Action::CancelAddingHost);
    assert!(act(&mut fixture, Action::AddHost).is_empty());
    assert_eq!(fixture.core.state.hosts.len(), 1);
}

#[test]
fn the_normalized_hostname_drops_the_scheme_the_path_and_the_case() {
    let hosts = [GitHubHost::dot_com()];
    let normalize = |text: &str| crate::view_state::normalized_hostname(text, &hosts);

    assert_eq!(
        normalize("  GHES.Example.com  ").as_deref(),
        Some("ghes.example.com")
    );
    assert_eq!(
        normalize("https://ghes.example.com/org/repo").as_deref(),
        Some("ghes.example.com")
    );
    assert_eq!(
        normalize("ghes.example.com:8443/api").as_deref(),
        Some("ghes.example.com:8443")
    );
    assert_eq!(
        normalize("http://ghes.example.com").as_deref(),
        Some("ghes.example.com")
    );
    assert_eq!(
        normalize("/ghes.example.com").as_deref(),
        Some("ghes.example.com")
    );
    assert_eq!(normalize(""), None);
    assert_eq!(normalize("not a host"), None);
    assert_eq!(normalize("github.com"), None, "登録済みのホストは重複");
    assert_eq!(normalize("https://GitHub.com/x"), None);
    assert_eq!(normalize("a_b.example.com"), None);
    assert_eq!(normalize("https:///"), None);
}

#[test]
fn adding_a_host_saves_it_with_a_generated_id_and_refreshes() {
    let mut fixture = settings_fixture();
    type_hostname(&mut fixture, "https://ghes.example.com/");

    let effects = act(&mut fixture, Action::AddHost);

    assert_eq!(effects, [Effect::RefreshNow]);
    assert_eq!(host_names(&fixture), ["github.com", "ghes.example.com"]);
    let stored = HostStore::new(fixture.store.clone()).load();
    assert_eq!(stored[1].hostname, "ghes.example.com");
    assert_eq!(stored[1].poll_interval, 60.0);
    assert_eq!(
        stored[1].id.as_uuid().as_u128() >> 64,
        0x1D1D_1D1D_0000_4000,
        "idは生成器から"
    );
    assert_eq!(fixture.core.state.hosts, stored);
    assert_eq!(settings(&fixture).add_host, AddHostView::Closed);
}

#[test]
fn an_invalid_or_duplicate_hostname_adds_nothing() {
    let mut fixture = settings_fixture();
    for text in ["", "bad host", "github.com"] {
        type_hostname(&mut fixture, text);

        assert!(act(&mut fixture, Action::AddHost).is_empty(), "{text:?}");

        assert_eq!(host_names(&fixture), ["github.com"]);
        // The input field stays open
        assert!(matches!(
            settings(&fixture).add_host,
            AddHostView::Open { .. }
        ));
    }
    act(
        &mut fixture,
        Action::EditNewHostname {
            text: "bad host".to_owned(),
        },
    );
    assert_eq!(
        settings(&fixture).add_host,
        AddHostView::Open {
            text: "bad host".to_owned(),
            hostname: None
        }
    );
}

#[test]
fn removing_a_host_saves_and_refreshes_but_never_removes_github_com() {
    let mut fixture = settings_fixture();
    HostStore::new(fixture.store.clone()).save(&[GitHubHost::dot_com(), ghes()]);
    fixture.core.begin_tick();
    assert_eq!(host_names(&fixture), ["github.com", "ghes.example.com"]);

    assert!(act(
        &mut fixture,
        Action::RemoveHost {
            host_id: GitHubHost::DOT_COM_ID
        }
    )
    .is_empty());
    assert!(act(
        &mut fixture,
        Action::RemoveHost {
            host_id: HostId::from_u128(0xBAD)
        }
    )
    .is_empty());
    assert_eq!(host_names(&fixture), ["github.com", "ghes.example.com"]);

    let effects = act(&mut fixture, Action::RemoveHost { host_id: ghes().id });

    assert_eq!(effects, [Effect::RefreshNow]);
    assert_eq!(host_names(&fixture), ["github.com"]);
    assert_eq!(
        HostStore::new(fixture.store.clone()).load(),
        [GitHubHost::dot_com()]
    );
}

#[test]
fn the_poll_interval_changes_only_to_a_choice_and_only_when_it_differs() {
    let mut fixture = settings_fixture();
    let set = |fixture: &mut Fixture, seconds| {
        act(
            fixture,
            Action::SetHostPollInterval {
                host_id: GitHubHost::DOT_COM_ID,
                seconds,
            },
        )
    };

    assert!(
        set(&mut fixture, 60.0).is_empty(),
        "同じ値は保存も取得のやり直しもしない"
    );
    assert!(
        set(&mut fixture, 45.0).is_empty(),
        "選択肢にない値は受け付けない"
    );
    assert_eq!(settings(&fixture).hosts[0].poll_interval, 60.0);

    assert_eq!(set(&mut fixture, 300.0), [Effect::RefreshNow]);
    assert_eq!(settings(&fixture).hosts[0].poll_interval, 300.0);
    assert_eq!(
        HostStore::new(fixture.store.clone()).load()[0].poll_interval,
        300.0
    );
    assert_eq!(set(&mut fixture, 30.0), [Effect::RefreshNow]);
    assert!(act(
        &mut fixture,
        Action::SetHostPollInterval {
            host_id: HostId::from_u128(0xBAD),
            seconds: 30.0
        }
    )
    .is_empty());
}

#[test]
fn a_poll_interval_outside_the_choices_is_shown_as_it_is() {
    let mut fixture = settings_fixture();
    HostStore::new(fixture.store.clone()).save(&[GitHubHost {
        poll_interval: 120.0,
        ..GitHubHost::dot_com()
    }]);
    fixture.core.begin_tick();

    assert_eq!(settings(&fixture).hosts[0].poll_interval, 120.0);
}

// MARK: - Settings the shell applies

fn shortcut() -> Shortcut {
    Shortcut {
        carbon_key_code: 117,
        carbon_modifiers: 4096,
    }
}

#[test]
fn launch_at_login_is_saved_shown_and_handed_to_the_shell_only_on_change() {
    let mut fixture = settings_fixture();
    assert!(!settings(&fixture).launch_at_login);

    assert!(act(&mut fixture, Action::SetLaunchAtLogin { enabled: false }).is_empty());
    let effects = act(&mut fixture, Action::SetLaunchAtLogin { enabled: true });

    assert_eq!(effects, [Effect::SetLaunchAtLogin(true)]);
    assert!(settings(&fixture).launch_at_login);
    assert_eq!(fixture.store.get("launchAtLogin").as_deref(), Some("true"));
    assert!(act(&mut fixture, Action::SetLaunchAtLogin { enabled: true }).is_empty());
}

#[test]
fn the_shell_can_correct_the_launch_at_login_state_without_an_effect() {
    let mut fixture = settings_fixture();
    act(&mut fixture, Action::SetLaunchAtLogin { enabled: true });

    let effects = act(&mut fixture, Action::SyncLaunchAtLogin { enabled: false });

    assert!(effects.is_empty());
    assert!(!settings(&fixture).launch_at_login);
}

#[test]
fn the_shortcut_is_saved_shown_and_registered_by_the_shell() {
    let mut fixture = settings_fixture();
    assert_eq!(settings(&fixture).shortcut, None);

    let effects = act(
        &mut fixture,
        Action::SetShortcut {
            shortcut: Some(shortcut()),
        },
    );

    assert_eq!(effects, [Effect::RegisterShortcut(Some(shortcut()))]);
    assert_eq!(
        settings(&fixture).shortcut.map(|shortcut| shortcut.keys),
        Some(vec!["⌃".to_owned(), "⌦".to_owned()])
    );
    assert!(act(
        &mut fixture,
        Action::SetShortcut {
            shortcut: Some(shortcut())
        }
    )
    .is_empty());
    assert_eq!(
        act(&mut fixture, Action::SetShortcut { shortcut: None }),
        [Effect::RegisterShortcut(None)]
    );
    assert_eq!(settings(&fixture).shortcut, None);
}

fn key(code: &str, modifiers: ModifierKeys) -> Action {
    Action::RecordShortcutKey {
        code: code.to_owned(),
        modifiers,
    }
}

const OPTION_COMMAND: ModifierKeys = ModifierKeys {
    meta: true,
    shift: false,
    alt: true,
    ctrl: false,
};
const NO_MODIFIERS: ModifierKeys = ModifierKeys {
    meta: false,
    shift: false,
    alt: false,
    ctrl: false,
};

/// The text made by joining the key tops shown on screen
fn shown(fixture: &Fixture) -> Option<String> {
    settings(fixture)
        .shortcut
        .map(|shortcut| shortcut.keys.concat())
}

#[test]
fn recording_pauses_the_registered_shortcut_and_a_recorded_key_replaces_it() {
    let mut fixture = settings_fixture();
    act(
        &mut fixture,
        Action::SetShortcut {
            shortcut: Some(shortcut()),
        },
    );

    let started = act(&mut fixture, Action::StartRecordingShortcut);

    assert_eq!(started, [Effect::RegisterShortcut(None)]);
    assert!(settings(&fixture).recording_shortcut);

    let recorded = act(&mut fixture, key("KeyP", OPTION_COMMAND));

    // Restores, with the new value, the registration that was removed so that keys pressed while recording would not toggle the panel
    let expected = Shortcut {
        carbon_key_code: 35,
        carbon_modifiers: 2304,
    };
    assert_eq!(recorded, [Effect::RegisterShortcut(Some(expected))]);
    assert!(!settings(&fixture).recording_shortcut);
    assert_eq!(shown(&fixture), Some("⌥⌘P".to_owned()));
    // It is also saved (the same after a restart)
    assert_eq!(
        new_core(&fixture.store).core.startup_effects(),
        [Effect::RegisterShortcut(Some(expected))]
    );
}

#[test]
fn escape_cancels_the_recording_and_keeps_the_saved_shortcut() {
    let mut fixture = settings_fixture();
    act(
        &mut fixture,
        Action::SetShortcut {
            shortcut: Some(shortcut()),
        },
    );
    act(&mut fixture, Action::StartRecordingShortcut);

    let effects = act(&mut fixture, key("Escape", NO_MODIFIERS));

    assert_eq!(effects, [Effect::RegisterShortcut(Some(shortcut()))]);
    assert!(!settings(&fixture).recording_shortcut);
    assert_eq!(shown(&fixture), Some("⌃⌦".to_owned()));
}

#[test]
fn delete_clears_the_shortcut_and_recording_goes_on() {
    let mut fixture = settings_fixture();
    act(
        &mut fixture,
        Action::SetShortcut {
            shortcut: Some(shortcut()),
        },
    );
    act(&mut fixture, Action::StartRecordingShortcut);

    // The registration was removed during recording and recording continues after the value is cleared, so no registration instruction is issued
    assert!(act(&mut fixture, key("Backspace", NO_MODIFIERS)).is_empty());

    assert_eq!(shown(&fixture), None);
    assert!(settings(&fixture).recording_shortcut);

    // A key pressed next becomes the new value
    let recorded = act(&mut fixture, key("KeyP", OPTION_COMMAND));

    assert_eq!(
        recorded,
        [Effect::RegisterShortcut(Some(Shortcut {
            carbon_key_code: 35,
            carbon_modifiers: 2304,
        }))]
    );
    assert!(!settings(&fixture).recording_shortcut);
}

#[test]
fn delete_while_recording_stays_cleared_after_the_recording_stops() {
    let mut fixture = settings_fixture();
    act(
        &mut fixture,
        Action::SetShortcut {
            shortcut: Some(shortcut()),
        },
    );
    act(&mut fixture, Action::StartRecordingShortcut);
    act(&mut fixture, key("Delete", NO_MODIFIERS));

    let effects = act(&mut fixture, Action::StopRecordingShortcut);

    assert_eq!(effects, [Effect::RegisterShortcut(None)]);
    assert_eq!(shown(&fixture), None);
}

#[test]
fn a_key_that_cannot_be_a_shortcut_is_ignored_and_recording_goes_on() {
    let mut fixture = settings_fixture();
    act(&mut fixture, Action::StartRecordingShortcut);

    // A key with no modifier, and a key not in the table
    assert!(act(&mut fixture, key("KeyP", NO_MODIFIERS)).is_empty());
    assert!(act(&mut fixture, key("IntlBackslash", OPTION_COMMAND)).is_empty());

    assert!(settings(&fixture).recording_shortcut);
    assert_eq!(shown(&fixture), None);
}

#[test]
fn a_key_outside_a_recording_is_ignored() {
    let mut fixture = settings_fixture();

    assert!(act(&mut fixture, key("KeyP", OPTION_COMMAND)).is_empty());

    assert_eq!(shown(&fixture), None);
}

#[test]
fn stopping_a_recording_by_blur_restores_the_shortcut_without_changing_it() {
    let mut fixture = settings_fixture();
    act(&mut fixture, Action::StartRecordingShortcut);

    let effects = act(&mut fixture, Action::StopRecordingShortcut);

    assert_eq!(effects, [Effect::RegisterShortcut(None)]);
    assert!(act(&mut fixture, Action::StopRecordingShortcut).is_empty());
}

#[test]
fn leaving_the_settings_screen_ends_the_recording_and_registers_the_shortcut_again() {
    let mut fixture = settings_fixture();
    act(
        &mut fixture,
        Action::SetShortcut {
            shortcut: Some(shortcut()),
        },
    );
    act(&mut fixture, Action::StartRecordingShortcut);

    let effects = act(&mut fixture, Action::CloseSettings);

    assert_eq!(effects, [Effect::RegisterShortcut(Some(shortcut()))]);
    act(&mut fixture, Action::OpenSettings);
    assert!(!settings(&fixture).recording_shortcut);
}

#[test]
fn startup_registers_the_saved_shortcut() {
    let mut fixture = settings_fixture();
    assert!(fixture.core.startup_effects().is_empty());
    act(
        &mut fixture,
        Action::SetShortcut {
            shortcut: Some(shortcut()),
        },
    );

    let restarted = new_core(&fixture.store);

    assert_eq!(
        restarted.core.startup_effects(),
        [Effect::RegisterShortcut(Some(shortcut()))]
    );
}

// MARK: - Settings file

#[test]
fn export_hands_the_yaml_text_to_the_shell() {
    let mut fixture = settings_fixture();

    let effects = act(&mut fixture, Action::ExportSettings);

    let [Effect::ExportSettings { text }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    assert_eq!(*text, fixture.core.export_settings_file().unwrap());
    assert!(text.contains("仕事"));
    assert_eq!(fixture.core.view().dialog, None);
}

#[test]
fn a_failed_export_opens_a_notice() {
    let mut fixture = settings_fixture();
    let unknown_host = QueryConfig {
        host_id: Some(HostId::from_u128(0xBAD)),
        ..work_query()
    };
    QueryConfigStore::new(fixture.store.clone()).save(&[unknown_host]);

    let effects = act(&mut fixture, Action::ExportSettings);

    assert!(effects.is_empty());
    let Some(DialogView::Notice { notice }) = fixture.core.view().dialog else {
        panic!("通知が出ていない");
    };
    assert_eq!(
        notice,
        NoticeView::ExportFailed {
            error: fixture.core.export_settings_file().unwrap_err()
        }
    );
    let NoticeView::ExportFailed { error } = notice else {
        unreachable!()
    };
    assert_eq!(
        error,
        SettingsFileError::new(
            None,
            SettingsFileErrorKind::QueryHostMissing {
                query: work_query().name
            }
        )
    );
}

#[test]
fn import_asks_the_shell_for_a_file() {
    let mut fixture = settings_fixture();

    assert_eq!(
        act(&mut fixture, Action::ImportSettings),
        [Effect::ImportSettingsRequested]
    );
}

#[test]
fn a_valid_file_opens_the_confirmation_and_saves_nothing_yet() {
    let mut fixture = settings_fixture();

    act(
        &mut fixture,
        Action::SettingsFileRead {
            text: IMPORT_TEXT.to_owned(),
        },
    );

    let Some(DialogView::ImportConfirm(confirm)) = fixture.core.view().dialog else {
        panic!("確認が出ていない");
    };
    assert_eq!((confirm.channel_count, confirm.query_count), (1, 2));
    assert_eq!(confirm.added_hostnames, ["ghes.example.com"]);
    assert_eq!(
        ChannelConfigStore::new(fixture.store.clone()).load(&crate::test_support::ja_names()),
        [work(), quiet()]
    );
    assert_eq!(
        HostStore::new(fixture.store.clone()).load(),
        [GitHubHost::dot_com()]
    );
}

#[test]
fn an_invalid_file_opens_a_notice_with_the_line_of_the_error() {
    let mut fixture = settings_fixture();

    act(
        &mut fixture,
        Action::SettingsFileRead {
            text: "version: 2\nchannels: []\n".to_owned(),
        },
    );

    let Some(DialogView::Notice { notice }) = fixture.core.view().dialog else {
        panic!("通知が出ていない");
    };
    assert_eq!(
        notice,
        NoticeView::ImportInvalid {
            error: SettingsFileError::new(
                Some(1),
                SettingsFileErrorKind::UnsupportedVersion {
                    version: 2,
                    supported: 1
                }
            )
        }
    );
}

#[test]
fn file_failures_reported_by_the_shell_open_a_notice() {
    let mut fixture = settings_fixture();

    act(
        &mut fixture,
        Action::SettingsFileFailed {
            failure: FileFailure::Write,
            message: "権限がありません".to_owned(),
        },
    );
    let Some(DialogView::Notice { notice }) = fixture.core.view().dialog else {
        panic!()
    };
    assert_eq!(
        notice,
        NoticeView::FileWriteFailed {
            message: "権限がありません".to_owned()
        }
    );

    act(
        &mut fixture,
        Action::SettingsFileFailed {
            failure: FileFailure::Read,
            message: "x".to_owned(),
        },
    );
    let Some(DialogView::Notice { notice }) = fixture.core.view().dialog else {
        panic!()
    };
    assert_eq!(
        notice,
        NoticeView::FileReadFailed {
            message: "x".to_owned()
        }
    );
}

#[test]
fn a_notice_dialog_keeps_its_own_type_apart_from_the_notice_type() {
    let mut fixture = settings_fixture();

    act(
        &mut fixture,
        Action::SettingsFileFailed {
            failure: FileFailure::Read,
            message: "x".to_owned(),
        },
    );

    let json = serde_json::to_string(&fixture.core.view().dialog).unwrap();
    assert_eq!(
        json,
        r#"{"type":"notice","notice":{"type":"fileReadFailed","message":"x"}}"#
    );
}

#[test]
fn confirming_replaces_the_settings_closes_the_dialog_and_refreshes() {
    let mut fixture = settings_fixture();
    act(
        &mut fixture,
        Action::SettingsFileRead {
            text: IMPORT_TEXT.to_owned(),
        },
    );

    let effects = act(&mut fixture, Action::ConfirmImport);

    assert_eq!(effects, [Effect::RefreshNow]);
    assert_eq!(fixture.core.view().dialog, None);
    let names: Vec<_> = sidebar(&fixture)
        .groups
        .iter()
        .map(|g| g.channel.clone().unwrap().name)
        .collect();
    assert_eq!(names, ["取り込み"]);
    assert_eq!(host_names(&fixture), ["github.com", "ghes.example.com"]);
}

#[test]
fn closing_the_confirmation_discards_the_file() {
    let mut fixture = settings_fixture();
    act(
        &mut fixture,
        Action::SettingsFileRead {
            text: IMPORT_TEXT.to_owned(),
        },
    );

    assert!(act(&mut fixture, Action::CloseDialog).is_empty());

    assert_eq!(fixture.core.view().dialog, None);
    assert!(act(&mut fixture, Action::ConfirmImport).is_empty());
    assert_eq!(
        ChannelConfigStore::new(fixture.store.clone()).load(&crate::test_support::ja_names()),
        [work(), quiet()]
    );
}

#[test]
fn confirming_without_a_pending_file_does_nothing() {
    let mut fixture = settings_fixture();

    assert!(act(&mut fixture, Action::ConfirmImport).is_empty());
}
