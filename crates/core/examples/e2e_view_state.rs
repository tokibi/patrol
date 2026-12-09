//! UIのe2eテスト用。フィクスチャをメモリ上のストアへ読み込み、操作を順に適用して、`ViewState` をJSONで標準出力へ出す。
//! UIのテストは、画面の状態をここで作る(UI側に状態の作り方を持たない)。
//!
//! 使い方: `cargo run -p patrol-core --example e2e_view_state -- <fixture.json> [<actions.json>]`
//!
//! フィクスチャは、最上位のキーをストアのキーとして、値のJSONをそのまま入れる(`sections.v1` など)。
//! 特別なキーは次の3つ。
//! - `defaults`: ペイン幅や選択中チャンネルなど、キーと値の組をストアへ入れる
//! - `demoNow`: 現在時刻。Swiftの参照日(2001-01-01)からの秒数
//! - `_note`: 無視する
//!
//! 操作の `actions.json` は、`Action` のJSONの配列。省略すると、何も適用しない。
use std::sync::Arc;

use chrono::DateTime;
use patrol_core::ids::SequentialIdGenerator;
use patrol_core::kv_store::{KeyValueStore, MemoryStore};
use patrol_core::{Action, Core};
use serde_json::Value;

/// Swiftの参照日(2001-01-01T00:00:00Z)のUNIX時刻
const SWIFT_REFERENCE_UNIX: i64 = 978_307_200;

fn main() {
    let mut args = std::env::args().skip(1);
    let fixture_path = args
        .next()
        .expect("使い方: e2e_view_state <fixture.json> [<actions.json>]");
    let actions_path = args.next();

    let fixture: Value = read_json(&fixture_path);
    let store = Arc::new(MemoryStore::new());
    let mut now = SWIFT_REFERENCE_UNIX;
    for (key, value) in fixture
        .as_object()
        .expect("フィクスチャは最上位がオブジェクト")
    {
        match key.as_str() {
            "_note" => {}
            "demoNow" => now += value.as_i64().expect("demoNowは整数"),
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
    );
    if let Some(path) = actions_path {
        let actions: Vec<Action> =
            serde_json::from_value(read_json(&path)).expect("操作のJSONを読める");
        for action in actions {
            core.dispatch(action);
        }
    }
    println!(
        "{}",
        serde_json::to_string(&core.view()).expect("ViewStateをJSONにできる")
    );
}

fn read_json(path: &str) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path} を読めない: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path} がJSONではない: {e}"))
}
