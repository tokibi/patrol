//! Swift版のUserDefaultsの値を、Tauri版の `KeyValueStore` へ初回起動時に取り込む。
//!
//! どのキーを取り込むか(許可リスト)と、plistの値からコアのストアが読むJSON文字列への変換は、
//! この純粋なモジュールが担う。UserDefaults(CFPreferences)の読み取りはシェルが `PreferencesSource` として実装し、
//! 読み取った値を `PlistValue` に直して渡す。このモジュールは読み取り専用で、Swift版のドメインへは何も書かない。
//!
//! 変換の対応(キーごとの型はSwift版が書き込む型に合わせてある)
//!
//! | 種類 | plistの型 | 書き込む値 |
//! | --- | --- | --- |
//! | `JsonData` | `Data`(JSONEncoderの出力) | UTF-8のJSON文字列。JSONとして正しいときだけ |
//! | `JsonText` | `String`(KeyboardShortcutsが保存するJSON) | そのままのJSON文字列。JSONとして正しいときだけ |
//! | `Text` | `String` | JSONの文字列 |
//! | `TextArray` | `String` だけの `Array` | JSONの文字列配列(`stringArray(forKey:)` と同じく、文字列以外が混じれば取り込まない) |
//! | `Number` | 整数または実数 | JSONの数値(`double(forKey:)` が読む幅) |
//! | `Flag` | `Bool` | `true` / `false` |

use std::collections::BTreeMap;
use std::fmt;

use serde::de::IgnoredAny;

use crate::kv_store::KeyValueStore;

/// 取り込みの進み具合を示すキー。値は `MARKER_IMPORTING`(書き込み中)か `MARKER_DONE`(済み)
pub const MARKER_KEY: &str = "importedFromSwift.v1";
/// 最初のキーより前に書く。この値のまま残っていれば、書き込みの途中で落ちたので次回に最初からやり直す
pub const MARKER_IMPORTING: &str = r#""importing""#;
/// 最後のキーのあとに書く。この値があれば何度起動しても取り込まない
pub const MARKER_DONE: &str = "true";

/// plistの値。UserDefaultsが保持できる型を一通り持つ(変換の対象になるのは一部)
#[derive(Debug, Clone, PartialEq)]
pub enum PlistValue {
    Data(Vec<u8>),
    String(String),
    Number(PlistNumber),
    Bool(bool),
    Array(Vec<PlistValue>),
    Dict(BTreeMap<String, PlistValue>),
    /// 2001-01-01からの秒数(CFAbsoluteTime)
    Date(f64),
}

/// plistの数値。整数と実数を区別する(`defaults.set(200.0)` は実数、`set(200)` は整数)
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlistNumber {
    Int(i64),
    Real(f64),
}

/// キーごとの、plistの型とJSONへの変換方法
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    JsonData,
    JsonText,
    Text,
    TextArray,
    Number,
    Flag,
}

/// 取り込むキー。コアが読むストアのキー、UIの設定、Swift版の初回移行が読む旧キー、ショートカット。
/// Swift版が削除するだけの旧キー(`pollInterval` など)と、使われない旧キー、OSやライブラリのキーは含めない
const IMPORT_KEYS: &[(&str, Kind)] = &[
    // コアのストア
    ("channels.v1", Kind::JsonData),
    ("channels.v1.mutedSeeded", Kind::Flag),
    ("sections.v1", Kind::JsonData),
    ("hosts.v1", Kind::JsonData),
    ("timeline.v1", Kind::JsonData),
    ("snapshot.v1", Kind::JsonData),
    ("selectedChannelID", Kind::Text),
    ("collapsedSections", Kind::TextArray),
    // パネルのUI設定(`AppController.DefaultsKey`)
    ("sidebarWidth", Kind::Number),
    ("workColumnWidth", Kind::Number),
    ("rightPaneWidth", Kind::Number),
    ("rightPaneVisible", Kind::Flag),
    ("collapsedSidebarChannels", Kind::TextArray),
    // Swift版が初回だけ読む旧キー(値が未保存のときの引き継ぎ元)
    ("popoverWidth", Kind::Number),
    ("notificationColumnWidth", Kind::Number),
    ("notificationsPaneVisible", Kind::Flag),
    ("timelinePaneVisible", Kind::Flag),
    // KeyboardShortcutsが `KeyboardShortcuts_<name>` に保存するショートカット(JSON文字列)。解釈はシェルが行う
    ("KeyboardShortcuts_togglePopover", Kind::JsonText),
];

/// 取り込み対象のキー(許可リスト)
pub fn import_keys() -> impl Iterator<Item = &'static str> {
    IMPORT_KEYS.iter().map(|(key, _)| *key)
}

/// `key` のplistの値を、コアのストアが読むJSON文字列に直す。
/// 許可リストにないキーと、型や中身が合わない値(壊れたJSON、文字列以外が混じる配列、有限でない実数)は `None`
pub fn convert(key: &str, value: &PlistValue) -> Option<String> {
    let (_, kind) = IMPORT_KEYS.iter().find(|(name, _)| *name == key)?;
    match (kind, value) {
        (Kind::JsonData, PlistValue::Data(bytes)) => {
            valid_json(std::str::from_utf8(bytes).ok()?).map(str::to_owned)
        }
        (Kind::JsonText, PlistValue::String(text)) => valid_json(text).map(str::to_owned),
        (Kind::Text, PlistValue::String(text)) => serde_json::to_string(text).ok(),
        (Kind::TextArray, PlistValue::Array(items)) => {
            let texts: Option<Vec<&str>> = items
                .iter()
                .map(|item| match item {
                    PlistValue::String(text) => Some(text.as_str()),
                    _ => None,
                })
                .collect();
            serde_json::to_string(&texts?).ok()
        }
        (Kind::Number, PlistValue::Number(PlistNumber::Int(number))) => Some(number.to_string()),
        (Kind::Number, PlistValue::Number(PlistNumber::Real(number))) => {
            serde_json::Number::from_f64(*number).map(|number| number.to_string())
        }
        (Kind::Flag, PlistValue::Bool(flag)) => Some(flag.to_string()),
        _ => None,
    }
}

fn valid_json(text: &str) -> Option<&str> {
    serde_json::from_str::<IgnoredAny>(text).ok().map(|_| text)
}

/// Swift版のUserDefaultsドメインを読む。読み取り専用で、書き込みの手段は持たない
pub trait PreferencesSource {
    /// ドメインにあるキーの一覧
    fn keys(&self) -> Vec<String>;
    /// `key` の値。ドメインになければ `None`
    fn value(&self, key: &str) -> Option<PlistValue>;
}

/// 取り込みの内訳。値は含めず、件数だけを持つ
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ImportReport {
    /// ストアへ書き込んだキー
    pub imported: usize,
    /// 許可リストにあるが、Swift版のドメインになかったキー
    pub absent: usize,
    /// ドメインにあったが、型や中身が合わず取り込まなかったキー
    pub invalid: usize,
    /// 許可リストにないため見なかったキー(OSやライブラリのキー、使われない旧キー)
    pub ignored: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportOutcome {
    /// 取り込み済み(マーカーが `MARKER_DONE`)。何もしない
    AlreadyImported,
    /// Tauri版のデータがすでにある。上書きしないよう、何も取り込まない
    ExistingData,
    Imported(ImportReport),
}

impl fmt::Display for ImportOutcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyImported => write!(f, "Swift版からの取り込みは済んでいる"),
            Self::ExistingData => write!(f, "Tauri版のデータがあるため、Swift版から取り込まない"),
            Self::Imported(report) => write!(
                f,
                "Swift版から取り込んだ: imported={} absent={} invalid={} ignored={}",
                report.imported, report.absent, report.invalid, report.ignored
            ),
        }
    }
}

/// 初回起動のときだけ、Swift版の値を `store` へ取り込む。`Core::new` より前に呼ぶ。
///
/// 最初のキーより前にマーカーを `MARKER_IMPORTING` にし、最後のキーのあとで `MARKER_DONE` にする。
/// 実行するかどうかはマーカーで決まる。
///
/// - `MARKER_DONE` のとき: 取り込み済み。何もしない。
/// - `MARKER_IMPORTING` のとき: 前回は途中で落ちた。最初から書き直す(同じ値で上書きするので何度やっても同じ結果になる)。
///   取り込みは `Core::new` より前に走るため、途中の状態からTauri版のデータはできていない。
/// - マーカーがなく、取り込み対象のキーがストアにある: Tauri版のデータなので、上書きしないよう何もしない。
/// - どちらもない: 取り込む。
pub fn import_on_first_launch(
    source: &dyn PreferencesSource,
    store: &dyn KeyValueStore,
) -> ImportOutcome {
    match store.get(MARKER_KEY).as_deref() {
        Some(MARKER_IMPORTING) => {}
        Some(_) => return ImportOutcome::AlreadyImported,
        None => {
            if import_keys().any(|key| store.get(key).is_some()) {
                return ImportOutcome::ExistingData;
            }
        }
    }
    store.set(MARKER_KEY, MARKER_IMPORTING);
    let source_keys = source.keys();
    let mut report = ImportReport::default();
    for key in import_keys() {
        if !source_keys.iter().any(|name| name == key) {
            report.absent += 1;
            continue;
        }
        match source.value(key).and_then(|value| convert(key, &value)) {
            Some(json) => {
                store.set(key, &json);
                report.imported += 1;
            }
            None => report.invalid += 1,
        }
    }
    report.ignored = source_keys
        .iter()
        .filter(|name| !import_keys().any(|key| key == name.as_str()))
        .count();
    store.set(MARKER_KEY, MARKER_DONE);
    ImportOutcome::Imported(report)
}

#[cfg(test)]
mod tests;
