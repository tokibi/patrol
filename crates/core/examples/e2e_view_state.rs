//! For UI e2e tests. Loads a fixture into an in-memory store, applies actions in order, and prints the resulting `ViewState` as JSON to stdout.
//! UI tests build screen state here (the UI side has no way to build state itself).
//!
//! Usage: `cargo run -p patrol-core --example e2e_view_state -- [--menu-bar] <fixture.json> [<actions.json>]`
//!
//! With `--menu-bar`, prints the segments the shell draws in the menu bar (`Core::menu_bar`) instead of `ViewState`.
//! The README screenshots use this to draw the menu bar
//!
//! Each top-level key of the fixture is a store key, and its JSON value is stored as is (for example `sections.v1`).
//! These keys are special.
//! - `defaults`: puts key and value pairs, such as pane widths and the selected channel, into the store
//! - `demoNow`: the current time, in seconds since the Swift reference date (2001-01-01)
//! - `tickFailure`: puts the app in a failed-fetch state (shows the status card). `{"type": "network" | "auth" | "rateLimited", "until": <UNIX seconds>}`; `until` is optional
//! - `systemLocale`: the value passed to `Core::new` as the OS language. `"en"` or `"ja"`. Defaults to `"ja"`
//! - `_note`: ignored
//!
//! `actions.json` is a JSON array of `Action`. If omitted, no action is applied.
use std::sync::Arc;

use chrono::DateTime;
use patrol_core::ids::SequentialIdGenerator;
use patrol_core::kv_store::{KeyValueStore, MemoryStore};
use patrol_core::locale::{InitialNames, Locale};
use patrol_core::polling::{TickError, TickOutcome};
use patrol_core::{Action, Core};
use serde_json::{json, Value};

/// The UNIX time of the Swift reference date (2001-01-01T00:00:00Z)
const SWIFT_REFERENCE_UNIX: i64 = 978_307_200;

fn main() {
    let mut args = std::env::args().skip(1).peekable();
    let menu_bar = args.next_if(|arg| arg == "--menu-bar").is_some();
    let fixture_path = args
        .next()
        .expect("使い方: e2e_view_state [--menu-bar] <fixture.json> [<actions.json>]");
    let actions_path = args.next();

    let fixture: Value = read_json(&fixture_path);
    let store = Arc::new(MemoryStore::new());
    let mut now = SWIFT_REFERENCE_UNIX;
    let mut tick_failure = None;
    let mut system_locale = Locale::Ja;
    for (key, value) in fixture
        .as_object()
        .expect("フィクスチャは最上位がオブジェクト")
    {
        match key.as_str() {
            "_note" => {}
            "demoNow" => now += value.as_i64().expect("demoNowは整数"),
            "systemLocale" => {
                system_locale =
                    serde_json::from_value(value.clone()).expect("systemLocaleは \"en\" か \"ja\"");
            }
            "tickFailure" => tick_failure = Some(parse_tick_failure(value)),
            "defaults" => {
                for (name, default) in value.as_object().expect("defaultsはオブジェクト") {
                    store.set(name, &default.to_string());
                }
            }
            _ => store.set(key, &value.to_string()),
        }
    }

    let clock_time = DateTime::from_timestamp(now, 0).expect("demoNowが日時の範囲内");
    let mut core = Core::new(
        store,
        Box::new(move || clock_time),
        Box::new(SequentialIdGenerator::new()),
        system_locale,
        initial_names,
    );
    if let Some(error) = tick_failure {
        core.finish_tick(TickOutcome::Failed(error));
    }
    if let Some(path) = actions_path {
        let actions: Vec<Action> =
            serde_json::from_value(read_json(&path)).expect("操作のJSONを読める");
        for action in actions {
            core.dispatch(action);
        }
    }
    let output = if menu_bar {
        menu_bar_json(&core).to_string()
    } else {
        serde_json::to_string(&core.view()).expect("ViewStateをJSONにできる")
    };
    println!("{output}");
}

/// Represents the menu bar segments, in drawing order, as `{"segments": [{"symbol", "count"}]}`
fn menu_bar_json(core: &Core) -> Value {
    let segments: Vec<Value> = core
        .menu_bar()
        .segments
        .iter()
        .map(|segment| json!({ "symbol": segment.symbol, "count": segment.count }))
        .collect();
    json!({ "segments": segments })
}

/// Turns the value of `tickFailure` into a `TickError`
fn parse_tick_failure(value: &Value) -> TickError {
    match value["type"].as_str() {
        Some("network") => TickError::Network,
        Some("auth") => TickError::Auth,
        Some("rateLimited") => TickError::RateLimited {
            until: value["until"]
                .as_i64()
                .map(|seconds| DateTime::from_timestamp(seconds, 0).expect("untilが日時の範囲内")),
        },
        other => panic!("tickFailureのtypeが不正: {other:?}"),
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "The e2e state generator is an executable outside the core and reads the fixture JSON directly"
)]
fn read_json(path: &str) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path} を読めない: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path} がJSONではない: {e}"))
}

fn initial_names(locale: Locale) -> InitialNames {
    let names = match locale {
        Locale::Ja => [
            "デフォルト",
            "通知なし",
            "レビュー依頼",
            "自分のPR",
            "アサインissue",
        ],
        Locale::En => [
            "Default",
            "Muted",
            "Review requests",
            "My pull requests",
            "Assigned issues",
        ],
    };
    InitialNames {
        default_channel: names[0].to_owned(),
        muted_channel: names[1].to_owned(),
        review_requests: names[2].to_owned(),
        my_pull_requests: names[3].to_owned(),
        assigned_issues: names[4].to_owned(),
    }
}
