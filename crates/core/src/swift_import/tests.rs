use std::collections::HashMap;

use super::*;
use crate::kv_store::MemoryStore;

fn data(text: &str) -> PlistValue {
    PlistValue::Data(text.as_bytes().to_vec())
}

fn string(text: &str) -> PlistValue {
    PlistValue::String(text.to_owned())
}

fn real(number: f64) -> PlistValue {
    PlistValue::Number(PlistNumber::Real(number))
}

fn int(number: i64) -> PlistValue {
    PlistValue::Number(PlistNumber::Int(number))
}

fn strings(items: &[&str]) -> PlistValue {
    PlistValue::Array(items.iter().map(|item| string(item)).collect())
}

/// JSON stored as `Data` becomes the JSON string as it is
#[test]
fn data_keys_pass_the_json_through() {
    let json = r#"[{"id":"9DA9DE28-0000-4000-8000-000000000001","query":"is:open \/ is:pr"}]"#;
    for key in [
        "channels.v1",
        "sections.v1",
        "hosts.v1",
        "timeline.v1",
        "snapshot.v1",
    ] {
        assert_eq!(convert(key, &data(json)).as_deref(), Some(json), "{key}");
    }
}

#[test]
fn data_keys_reject_broken_or_mistyped_values() {
    assert_eq!(convert("channels.v1", &data("[{")), None);
    assert_eq!(convert("channels.v1", &data("")), None);
    assert_eq!(
        convert("channels.v1", &PlistValue::Data(vec![0xff, 0xfe])),
        None
    );
    // Even if a key written as Data holds a string, the Swift app's `data(forKey:)` cannot read it
    assert_eq!(convert("channels.v1", &string("[]")), None);
}

#[test]
fn the_shortcut_is_copied_as_its_json_text() {
    let json = r#"{"carbonKeyCode":35,"carbonModifiers":768}"#;
    assert_eq!(
        convert("KeyboardShortcuts_togglePopover", &string(json)).as_deref(),
        Some(json)
    );
    assert_eq!(
        convert("KeyboardShortcuts_togglePopover", &string("not json")),
        None
    );
    assert_eq!(
        convert("KeyboardShortcuts_togglePopover", &data(json)),
        None
    );
}

#[test]
fn the_selected_channel_becomes_a_json_string() {
    assert_eq!(
        convert(
            "selectedChannelID",
            &string("5C7A11E1-0000-4000-8000-000000000001")
        )
        .as_deref(),
        Some(r#""5C7A11E1-0000-4000-8000-000000000001""#)
    );
    // Quotes and the like are escaped correctly as JSON
    assert_eq!(
        convert("selectedChannelID", &string("a\"b")).as_deref(),
        Some(r#""a\"b""#)
    );
    assert_eq!(convert("selectedChannelID", &int(1)), None);
}

#[test]
fn string_arrays_become_json_arrays() {
    assert_eq!(
        convert("collapsedSections", &strings(&["a", "b"])).as_deref(),
        Some(r#"["a","b"]"#)
    );
    assert_eq!(
        convert("collapsedSidebarChannels", &strings(&[])).as_deref(),
        Some("[]")
    );
}

/// As with `stringArray(forKey:)`, an array that mixes in non-strings is not imported
#[test]
fn string_arrays_reject_other_element_types() {
    let mixed = PlistValue::Array(vec![string("a"), int(1)]);
    assert_eq!(convert("collapsedSections", &mixed), None);
    assert_eq!(convert("collapsedSections", &string("a")), None);
}

#[test]
fn numbers_become_json_numbers() {
    for key in [
        "sidebarWidth",
        "workColumnWidth",
        "rightPaneWidth",
        "popoverWidth",
        "notificationColumnWidth",
    ] {
        assert_eq!(
            convert(key, &real(200.0)).as_deref(),
            Some("200.0"),
            "{key}"
        );
        assert_eq!(
            convert(key, &real(390.5)).as_deref(),
            Some("390.5"),
            "{key}"
        );
        assert_eq!(convert(key, &int(390)).as_deref(), Some("390"), "{key}");
    }
    assert_eq!(convert("sidebarWidth", &int(-1)).as_deref(), Some("-1"));
}

#[test]
fn numbers_reject_non_finite_reals_and_other_types() {
    assert_eq!(convert("sidebarWidth", &real(f64::NAN)), None);
    assert_eq!(convert("sidebarWidth", &real(f64::INFINITY)), None);
    assert_eq!(convert("sidebarWidth", &PlistValue::Bool(true)), None);
    assert_eq!(convert("sidebarWidth", &string("200")), None);
}

#[test]
fn flags_become_json_booleans() {
    for key in [
        "channels.v1.mutedSeeded",
        "rightPaneVisible",
        "notificationsPaneVisible",
        "timelinePaneVisible",
    ] {
        assert_eq!(
            convert(key, &PlistValue::Bool(true)).as_deref(),
            Some("true"),
            "{key}"
        );
        assert_eq!(
            convert(key, &PlistValue::Bool(false)).as_deref(),
            Some("false"),
            "{key}"
        );
    }
    assert_eq!(convert("rightPaneVisible", &int(1)), None);
}

#[test]
fn dates_and_dictionaries_are_never_converted() {
    let dict = PlistValue::Dict(BTreeMap::from([("a".to_owned(), int(1))]));
    for key in import_keys() {
        assert_eq!(convert(key, &PlistValue::Date(1.0)), None, "{key}");
        assert_eq!(convert(key, &dict), None, "{key}");
    }
}

/// Old keys the Swift app only deletes, unused old keys and OS keys are not imported
#[test]
fn keys_outside_the_allowlist_are_not_converted() {
    for key in [
        "pollInterval",
        "graphQLURL",
        "restBaseURL",
        "notifyNewNotification",
        "collapsedNotificationHosts",
        "notificationGroupHeights",
        "timelineColumnWidth",
        "rightPaneTab",
        "AppleShowScrollBars",
        "importedFromSwift.v1",
        "",
    ] {
        assert_eq!(convert(key, &string("x")), None, "{key}");
        assert_eq!(convert(key, &real(1.0)), None, "{key}");
        assert_eq!(convert(key, &PlistValue::Bool(true)), None, "{key}");
        assert_eq!(convert(key, &strings(&["x"])), None, "{key}");
    }
}

#[test]
fn the_allowlist_has_no_duplicates() {
    let keys: Vec<&str> = import_keys().collect();
    let unique: std::collections::HashSet<&str> = keys.iter().copied().collect();
    assert_eq!(keys.len(), unique.len());
    assert_eq!(keys.len(), 18);
}

/// A read-only test double
#[derive(Default)]
struct FakeSource {
    values: HashMap<String, PlistValue>,
}

impl FakeSource {
    fn with(entries: &[(&str, PlistValue)]) -> Self {
        Self {
            values: entries
                .iter()
                .map(|(key, value)| ((*key).to_owned(), value.clone()))
                .collect(),
        }
    }
}

impl PreferencesSource for FakeSource {
    fn keys(&self) -> Vec<String> {
        self.values.keys().cloned().collect()
    }

    fn value(&self, key: &str) -> Option<PlistValue> {
        self.values.get(key).cloned()
    }
}

fn sample_source() -> FakeSource {
    FakeSource::with(&[
        ("channels.v1", data(r#"[{"name":"a"}]"#)),
        ("channels.v1.mutedSeeded", PlistValue::Bool(true)),
        (
            "selectedChannelID",
            string("5C7A11E1-0000-4000-8000-000000000001"),
        ),
        ("sidebarWidth", real(200.0)),
        // A key whose type does not match
        ("hosts.v1", string("[]")),
        // A key not in the allow list
        ("pollInterval", real(60.0)),
        ("AppleShowScrollBars", string("WhenScrolling")),
    ])
}

#[test]
fn first_launch_writes_each_converted_key_then_the_marker() {
    let store = MemoryStore::new();

    let outcome = import_on_first_launch(&sample_source(), &store);

    assert_eq!(
        outcome,
        ImportOutcome::Imported(ImportReport {
            imported: 4,
            absent: 18 - 4 - 1,
            invalid: 1,
            ignored: 2,
        })
    );
    assert_eq!(
        store.get("channels.v1").as_deref(),
        Some(r#"[{"name":"a"}]"#)
    );
    assert_eq!(
        store.get("channels.v1.mutedSeeded").as_deref(),
        Some("true")
    );
    assert_eq!(
        store.get("selectedChannelID").as_deref(),
        Some(r#""5C7A11E1-0000-4000-8000-000000000001""#)
    );
    assert_eq!(store.get("sidebarWidth").as_deref(), Some("200.0"));
    assert_eq!(store.get(MARKER_KEY).as_deref(), Some("true"));
    // Keys that could not be converted and keys outside the allow list are not written
    assert_eq!(store.get("hosts.v1"), None);
    assert_eq!(store.get("pollInterval"), None);
    assert_eq!(store.get("AppleShowScrollBars"), None);
}

#[test]
fn an_empty_source_still_leaves_the_marker() {
    let store = MemoryStore::new();

    let outcome = import_on_first_launch(&FakeSource::default(), &store);

    assert_eq!(
        outcome,
        ImportOutcome::Imported(ImportReport {
            imported: 0,
            absent: 18,
            invalid: 0,
            ignored: 0,
        })
    );
    assert_eq!(store.get(MARKER_KEY).as_deref(), Some("true"));
}

#[test]
fn running_again_does_nothing() {
    let store = MemoryStore::new();
    import_on_first_launch(&sample_source(), &store);
    store.set("sidebarWidth", "250.0");

    let outcome = import_on_first_launch(&sample_source(), &store);

    assert_eq!(outcome, ImportOutcome::AlreadyImported);
    assert_eq!(store.get("sidebarWidth").as_deref(), Some("250.0"));
}

/// If the marker exists, it does not import again even if the keys to import are gone
#[test]
fn the_marker_alone_blocks_the_import() {
    let store = MemoryStore::new();
    store.set(MARKER_KEY, "true");

    let outcome = import_on_first_launch(&sample_source(), &store);

    assert_eq!(outcome, ImportOutcome::AlreadyImported);
    assert_eq!(store.get("channels.v1"), None);
}

/// If even one piece of the Tauri app's data exists, no key is overwritten. The marker is not written either
#[test]
fn existing_tauri_data_is_never_overwritten() {
    for existing in import_keys() {
        let store = MemoryStore::new();
        store.set(existing, "null");

        let outcome = import_on_first_launch(&sample_source(), &store);

        assert_eq!(outcome, ImportOutcome::ExistingData, "{existing}");
        assert_eq!(store.get(existing).as_deref(), Some("null"), "{existing}");
        assert_eq!(store.get(MARKER_KEY), None, "{existing}");
        let written = import_keys().filter(|key| store.get(key).is_some()).count();
        assert_eq!(written, 1, "{existing}");
    }
}

/// A store that crashes (panics) on the n-th write. Reproduces a run that ended midway through writing the marker and keys
struct CrashingStore {
    inner: MemoryStore,
    writes_left: std::sync::atomic::AtomicUsize,
}

impl KeyValueStore for CrashingStore {
    fn get(&self, key: &str) -> Option<String> {
        self.inner.get(key)
    }

    fn set(&self, key: &str, value: &str) {
        use std::sync::atomic::Ordering;
        let left = self.writes_left.load(Ordering::SeqCst);
        assert!(left > 0, "アプリが終了した");
        self.writes_left.store(left - 1, Ordering::SeqCst);
        self.inner.set(key, value);
    }
}

/// Even if it crashes while writing keys, the next launch starts over from the beginning and finishes
#[test]
fn a_crash_between_the_keys_is_finished_by_the_next_launch() {
    // The write order is the marker (importing), channels.v1, ... Crashing on the third write leaves only channels.v1
    let crashing = CrashingStore {
        inner: MemoryStore::new(),
        writes_left: std::sync::atomic::AtomicUsize::new(2),
    };
    let crashed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        import_on_first_launch(&sample_source(), &crashing)
    }));
    assert!(crashed.is_err());
    let store = crashing.inner;
    assert_eq!(store.get(MARKER_KEY).as_deref(), Some(MARKER_IMPORTING));
    assert!(store.get("channels.v1").is_some());
    assert_eq!(store.get("sidebarWidth"), None);

    let outcome = import_on_first_launch(&sample_source(), &store);

    assert!(matches!(outcome, ImportOutcome::Imported(_)));
    assert_eq!(store.get("sidebarWidth").as_deref(), Some("200.0"));
    assert_eq!(store.get(MARKER_KEY).as_deref(), Some(MARKER_DONE));
}

/// If the in-progress marker remains, keys that were already written are also overwritten with the original values and imported again
#[test]
fn an_importing_marker_restarts_the_import_and_overwrites() {
    let store = MemoryStore::new();
    store.set(MARKER_KEY, MARKER_IMPORTING);
    store.set("channels.v1", r#"[{"name":"partial"}]"#);

    let outcome = import_on_first_launch(&sample_source(), &store);

    assert!(matches!(outcome, ImportOutcome::Imported(_)));
    assert_eq!(
        store.get("channels.v1").as_deref(),
        Some(r#"[{"name":"a"}]"#)
    );
    assert_eq!(store.get(MARKER_KEY).as_deref(), Some(MARKER_DONE));
    // After completion, it does not import again
    assert_eq!(
        import_on_first_launch(&sample_source(), &store),
        ImportOutcome::AlreadyImported
    );
}

/// During the import, the marker is written before the first key
#[test]
fn the_importing_marker_is_written_before_the_first_key() {
    struct Recording(std::sync::Mutex<Vec<String>>, MemoryStore);
    impl KeyValueStore for Recording {
        fn get(&self, key: &str) -> Option<String> {
            self.1.get(key)
        }
        fn set(&self, key: &str, value: &str) {
            self.0.lock().unwrap().push(format!("{key}={value}"));
            self.1.set(key, value);
        }
    }
    let store = Recording(std::sync::Mutex::new(Vec::new()), MemoryStore::new());

    import_on_first_launch(&sample_source(), &store);

    let writes = store.0.lock().unwrap();
    assert_eq!(
        writes.first().map(String::as_str),
        Some(r#"importedFromSwift.v1="importing""#)
    );
    assert_eq!(
        writes.last().map(String::as_str),
        Some("importedFromSwift.v1=true")
    );
}

/// Even a key with a value is not read if it is not in the domain's key list (avoids the fallback to CFPreferences' global domain)
#[test]
fn only_keys_listed_by_the_source_are_read() {
    struct Hiding(FakeSource);
    impl PreferencesSource for Hiding {
        fn keys(&self) -> Vec<String> {
            Vec::new()
        }
        fn value(&self, key: &str) -> Option<PlistValue> {
            self.0.value(key)
        }
    }
    let store = MemoryStore::new();

    let outcome = import_on_first_launch(&Hiding(sample_source()), &store);

    assert_eq!(store.get("channels.v1"), None);
    assert!(matches!(
        outcome,
        ImportOutcome::Imported(ImportReport { imported: 0, .. })
    ));
}

#[test]
fn outcomes_describe_themselves_without_values() {
    let report = ImportReport {
        imported: 3,
        absent: 10,
        invalid: 1,
        ignored: 4,
    };
    assert_eq!(
        ImportOutcome::Imported(report).to_string(),
        "Swift版から取り込んだ: imported=3 absent=10 invalid=1 ignored=4"
    );
    assert!(ImportOutcome::AlreadyImported
        .to_string()
        .contains("済んでいる"));
    assert!(ImportOutcome::ExistingData
        .to_string()
        .contains("Tauri版のデータ"));
}
