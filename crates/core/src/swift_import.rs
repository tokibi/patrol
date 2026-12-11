//! Imports the Swift app's UserDefaults values into the Tauri app's `KeyValueStore` on the first launch.
//!
//! This pure module decides which keys to import (an allow list) and converts plist values
//! into the JSON strings the core's store reads. The shell implements reading UserDefaults (CFPreferences) as `PreferencesSource`
//! and passes the values it read as `PlistValue`. This module is read-only and writes nothing to the Swift app's domain.
//!
//! The conversion mapping (the type of each key matches the type the Swift app writes)
//!
//! | Kind | plist type | Value written |
//! | --- | --- | --- |
//! | `JsonData` | `Data` (output of JSONEncoder) | A UTF-8 JSON string. Only when it is valid JSON |
//! | `JsonText` | `String` (JSON that KeyboardShortcuts stores) | The JSON string as it is. Only when it is valid JSON |
//! | `Text` | `String` | A JSON string |
//! | `TextArray` | An `Array` of only `String` | A JSON array of strings (as with `stringArray(forKey:)`, an array with any non-string is not imported) |
//! | `Number` | An integer or a real number | A JSON number (the width `double(forKey:)` reads) |
//! | `Flag` | `Bool` | `true` / `false` |

use std::collections::BTreeMap;
use std::fmt;

use serde::de::IgnoredAny;

use crate::kv_store::KeyValueStore;

/// The key that shows the import progress. The value is `MARKER_IMPORTING` (in progress) or `MARKER_DONE` (finished)
pub const MARKER_KEY: &str = "importedFromSwift.v1";
/// Written before the first key. If this value remains, the import crashed midway, so the next launch starts over from the beginning
pub const MARKER_IMPORTING: &str = r#""importing""#;
/// Written after the last key. While this value exists, no launch imports again
pub const MARKER_DONE: &str = "true";

/// A plist value. It covers the types UserDefaults can hold (only some of them are converted)
#[derive(Debug, Clone, PartialEq)]
pub enum PlistValue {
    Data(Vec<u8>),
    String(String),
    Number(PlistNumber),
    Bool(bool),
    Array(Vec<PlistValue>),
    Dict(BTreeMap<String, PlistValue>),
    /// Seconds since 2001-01-01 (CFAbsoluteTime)
    Date(f64),
}

/// A plist number. Tells integers and real numbers apart (`defaults.set(200.0)` is a real number, `set(200)` is an integer)
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlistNumber {
    Int(i64),
    Real(f64),
}

/// For each key, the plist type and how to convert it to JSON
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    JsonData,
    JsonText,
    Text,
    TextArray,
    Number,
    Flag,
}

/// The keys to import: the core's store keys, the UI settings, the old keys that the Swift app's first-run migration reads, and the shortcut.
/// Excluded are old keys the Swift app only deletes (such as `pollInterval`), unused old keys, and OS or library keys
const IMPORT_KEYS: &[(&str, Kind)] = &[
    // The core's store
    ("channels.v1", Kind::JsonData),
    ("channels.v1.mutedSeeded", Kind::Flag),
    ("sections.v1", Kind::JsonData),
    ("hosts.v1", Kind::JsonData),
    ("timeline.v1", Kind::JsonData),
    ("snapshot.v1", Kind::JsonData),
    ("selectedChannelID", Kind::Text),
    ("collapsedSections", Kind::TextArray),
    // The panel's UI settings (`AppController.DefaultsKey`)
    ("sidebarWidth", Kind::Number),
    ("workColumnWidth", Kind::Number),
    ("rightPaneWidth", Kind::Number),
    ("rightPaneVisible", Kind::Flag),
    ("collapsedSidebarChannels", Kind::TextArray),
    // Old keys the Swift app reads only on the first run (the source to carry over from when no value is stored)
    ("popoverWidth", Kind::Number),
    ("notificationColumnWidth", Kind::Number),
    ("notificationsPaneVisible", Kind::Flag),
    ("timelinePaneVisible", Kind::Flag),
    // The shortcut that KeyboardShortcuts stores under `KeyboardShortcuts_<name>` (a JSON string). The shell does the parsing
    ("KeyboardShortcuts_togglePopover", Kind::JsonText),
];

/// The keys to import (the allow list)
pub fn import_keys() -> impl Iterator<Item = &'static str> {
    IMPORT_KEYS.iter().map(|(key, _)| *key)
}

/// Converts the plist value of `key` into the JSON string the core's store reads.
/// Gives `None` for a key not in the allow list and for a value whose type or content does not match (broken JSON, an array that mixes in non-strings, a non-finite real number)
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

/// Reads the Swift app's UserDefaults domain. Read-only, with no means of writing
pub trait PreferencesSource {
    /// The list of keys in the domain
    fn keys(&self) -> Vec<String>;
    /// The value of `key`. `None` if it is not in the domain
    fn value(&self, key: &str) -> Option<PlistValue>;
}

/// The breakdown of the import. It holds only counts, with no values
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ImportReport {
    /// Keys written to the store
    pub imported: usize,
    /// Keys in the allow list that were not in the Swift app's domain
    pub absent: usize,
    /// Keys that were in the domain but not imported because the type or content did not match
    pub invalid: usize,
    /// Keys not looked at because they are not in the allow list (OS or library keys, unused old keys)
    pub ignored: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportOutcome {
    /// Already imported (the marker is `MARKER_DONE`). Does nothing
    AlreadyImported,
    /// The Tauri app's data already exists. Imports nothing, so it is not overwritten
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

/// Imports the Swift app's values into `store`, only on the first launch. Call it before `Core::new`.
///
/// Sets the marker to `MARKER_IMPORTING` before the first key and to `MARKER_DONE` after the last key.
/// The marker decides whether to run.
///
/// - `MARKER_DONE`: already imported. Does nothing.
/// - `MARKER_IMPORTING`: the previous run crashed midway. Writes again from the start (it overwrites with the same values, so any number of runs gives the same result).
///   The import runs before `Core::new`, so the Tauri app's data cannot have come from the middle state.
/// - No marker, and a key to import is in the store: this is the Tauri app's data, so it does nothing, to avoid overwriting.
/// - Neither: imports.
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
