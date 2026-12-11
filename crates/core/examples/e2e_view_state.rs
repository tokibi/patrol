//! UIのe2eテスト用。フィクスチャをメモリ上のストアへ読み込み、操作を順に適用して、`ViewState` をJSONで標準出力へ出す。
//! UIのテストは、画面の状態をここで作る(UI側に状態の作り方を持たない)。
//!
//! 使い方: `cargo run -p patrol-core --example e2e_view_state -- [--menu-bar] <fixture.json> [<actions.json>]`
//!
//! `--menu-bar` を付けると、`ViewState` の代わりに、シェルがメニューバーに描くセグメント(`Core::menu_bar`)を出す。
//! READMEのスクリーンショットで、メニューバーを描くのに使う
//!
//! フィクスチャは、最上位のキーをストアのキーとして、値のJSONをそのまま入れる(`sections.v1` など)。
//! 特別なキーは次の5つ。
//! - `defaults`: ペイン幅や選択中チャンネルなど、キーと値の組をストアへ入れる
//! - `demoNow`: 現在時刻。Swiftの参照日(2001-01-01)からの秒数
//! - `tickFailure`: 取得が失敗した状態にする(状況カードの表示)。`{"type": "network" | "auth" | "rateLimited", "until": <UNIX秒>}` で、`until` は省略できる
//! - `systemLocale`: OSの言語として `Core::new` に渡す値。`"en"` か `"ja"`。省略すると `"ja"`
//! - `_note`: 無視する
//!
//! 操作の `actions.json` は、`Action` のJSONの配列。省略すると、何も適用しない。
use std::sync::Arc;

use chrono::DateTime;
use patrol_core::ids::SequentialIdGenerator;
use patrol_core::kv_store::{KeyValueStore, MemoryStore};
use patrol_core::locale::{InitialNames, Locale};
use patrol_core::polling::{TickError, TickOutcome};
use patrol_core::{Action, Core};
use serde_json::{json, Value};

/// Swiftの参照日(2001-01-01T00:00:00Z)のUNIX時刻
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

/// メニューバーのセグメントを、描く順に `{"segments": [{"symbol", "count"}]}` で表す
fn menu_bar_json(core: &Core) -> Value {
    let segments: Vec<Value> = core
        .menu_bar()
        .segments
        .iter()
        .map(|segment| json!({ "symbol": segment.symbol, "count": segment.count }))
        .collect();
    json!({ "segments": segments })
}

/// `tickFailure` の値を `TickError` にする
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
