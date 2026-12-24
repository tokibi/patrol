//! The JSON shape exchanged with the UI (must match the types in `src/ui/shared/core/generated/`)

use serde_json::json;

use super::*;
use crate::dialog::{EditorMode, QueryEdit};
use crate::layout::PaneHandle;
use crate::panel_state::ActivityTab;
use crate::shell_settings::{Shortcut, WindowStyle};
use crate::shortcut_keys::ModifierKeys;
use crate::sidebar_tree::{QueryDropTarget, SidebarGroup};

fn parse(value: serde_json::Value) -> Action {
    serde_json::from_value(value).unwrap()
}

#[test]
fn actions_deserialize_from_the_camel_case_tagged_json() {
    let id = work().id.to_string();
    assert_eq!(parse(json!({"type": "refreshNow"})), Action::RefreshNow);
    assert_eq!(parse(json!({"type": "quit"})), Action::Quit);
    assert_eq!(parse(json!({"type": "dismiss"})), Action::Dismiss);
    assert_eq!(
        parse(json!({"type": "selectChannel", "channelId": id})),
        Action::SelectChannel {
            channel_id: work().id
        }
    );
    assert_eq!(
        parse(json!({"type": "toggleChannel", "channelId": id})),
        Action::ToggleChannel {
            channel_id: work().id
        }
    );
    assert_eq!(
        parse(json!({"type": "archiveTimeline"})),
        Action::ArchiveTimeline
    );
    assert_eq!(
        parse(json!({"type": "dragPane", "handle": "sidebarFeed", "dx": -12.5})),
        Action::DragPane {
            handle: PaneHandle::SidebarFeed,
            dx: -12.5
        }
    );
    assert_eq!(
        parse(json!({"type": "setActivityTab", "tab": "archived"})),
        Action::SetActivityTab {
            tab: ActivityTab::Archived
        }
    );
    assert_eq!(
        parse(json!({"type": "toggleSidebarGroup", "group": {"type": "unaffiliated"}})),
        Action::ToggleSidebarGroup {
            group: SidebarGroup::Unaffiliated
        }
    );
    assert_eq!(
        parse(json!({
            "type": "moveQuery",
            "queryId": work_query().id.to_string(),
            "target": {"type": "query", "queryId": quiet_query().id.to_string(), "after": true},
        })),
        Action::MoveQuery {
            query_id: work_query().id,
            target: QueryDropTarget::Query {
                query_id: quiet_query().id,
                after: true
            },
        }
    );
    assert_eq!(
        parse(json!({"type": "editQuery", "edit": {"type": "mode", "mode": "raw"}})),
        Action::EditQuery {
            edit: QueryEdit::Mode {
                mode: EditorMode::Raw
            }
        }
    );
    assert_eq!(
        parse(json!({"type": "editQuery", "edit": {"type": "host", "hostId": null}})),
        Action::EditQuery {
            edit: QueryEdit::Host { host_id: None }
        }
    );
    assert_eq!(
        parse(json!({
            "type": "setShortcut",
            "shortcut": {"carbonKeyCode": 117, "carbonModifiers": 4096},
        })),
        Action::SetShortcut {
            shortcut: Some(Shortcut {
                carbon_key_code: 117,
                carbon_modifiers: 4096
            })
        }
    );
    assert_eq!(
        parse(json!({
            "type": "recordShortcutKey",
            "code": "KeyP",
            "modifiers": {"meta": true, "shift": false, "alt": true, "ctrl": false},
        })),
        Action::RecordShortcutKey {
            code: "KeyP".to_owned(),
            modifiers: ModifierKeys {
                meta: true,
                shift: false,
                alt: true,
                ctrl: false
            }
        }
    );
    assert_eq!(
        parse(json!({"type": "setShortcut", "shortcut": null})),
        Action::SetShortcut { shortcut: None }
    );
    assert_eq!(
        parse(json!({"type": "setWindowStyle", "style": "standard"})),
        Action::SetWindowStyle {
            style: WindowStyle::Standard
        }
    );
}

#[test]
fn an_unknown_action_is_rejected() {
    assert!(serde_json::from_value::<Action>(json!({"type": "nope"})).is_err());
}

#[test]
fn the_view_tree_serializes_the_discriminated_unions_with_a_type_tag() {
    let mut fixture = two_channel_fixture();
    let json = serde_json::to_value(fixture.core.view()).unwrap();
    assert_eq!(json["screen"]["type"], "main");
    assert_eq!(json["screen"]["feed"]["body"]["type"], "groups");
    assert_eq!(json["layout"]["frame"]["type"], "floating");
    assert_eq!(json["layout"]["frame"]["panelWidth"], 1037.0);
    assert!(json["dialog"].is_null());
    assert_eq!(
        json["sidebar"]["displayedChannelIds"],
        json!([work().id.to_string()])
    );
    assert_eq!(json["screen"]["feed"]["header"]["scope"]["type"], "channel");
    assert_eq!(
        json["screen"]["feed"]["header"]["scope"]["channel"]["name"],
        "仕事"
    );

    act(
        &mut fixture,
        Action::ToggleChannel {
            channel_id: quiet().id,
        },
    );
    let json = serde_json::to_value(fixture.core.view()).unwrap();
    let feed = &json["screen"]["feed"];
    assert_eq!(
        feed["header"]["scope"],
        json!({"type": "channels", "count": 2})
    );
    assert_eq!(feed["body"]["type"], "channels");
    assert_eq!(feed["body"]["sections"][1]["channel"]["name"], "静か");
    assert_eq!(
        feed["body"]["sections"][1]["groups"][0]["name"],
        "静かなクエリ"
    );

    act(
        &mut fixture,
        Action::SetWindowStyle {
            style: WindowStyle::Standard,
        },
    );
    let json = serde_json::to_value(fixture.core.view()).unwrap();
    assert_eq!(json["layout"]["frame"]["type"], "standard");
    assert_eq!(json["layout"]["frame"]["minWidth"], 947.0);

    act(&mut fixture, Action::OpenSettings);
    act(&mut fixture, Action::StartAddingHost);
    act(
        &mut fixture,
        Action::OpenChannelEditor {
            channel_id: work().id,
        },
    );
    let json = serde_json::to_value(fixture.core.view()).unwrap();
    assert_eq!(json["screen"]["type"], "settings");
    assert_eq!(json["screen"]["settings"]["addHost"]["type"], "open");
    assert_eq!(json["screen"]["settings"]["windowStyle"], "standard");
    assert_eq!(json["dialog"]["type"], "channelEditor");
    assert_eq!(json["dialog"]["delete"]["type"], "needsDestination");
}
