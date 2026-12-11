use std::path::Path;
use std::sync::Arc;

use patrol_core::ids::SequentialIdGenerator;
use patrol_core::kv_store::KeyValueStore;
use patrol_core::swift_import::{
    import_on_first_launch, ImportOutcome, ImportReport, PlistNumber, PlistValue, MARKER_KEY,
};
use patrol_core::Core;

use super::*;
use crate::file_store::FileStore;

/// Swift版の `JSONEncoder` が書く形の、チャンネル定義1件(架空の値)
fn channels_json() -> &'static str {
    r#"[{"id":"CCCCCCCC-0000-4000-8000-000000000001","name":"仕事","symbolName":"flag","showsInMenuBar":true,"notifyOnNewMatch":true,"notifyOnCIChange":true,"notifyOnReviewDecision":false,"notifyOnNewComment":true}]"#
}

fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..4 {
            if i <= chunk.len() {
                text.push(char::from(TABLE[((n >> (18 - 6 * i)) & 63) as usize]));
            } else {
                text.push('=');
            }
        }
    }
    text
}

/// Swift版のUserDefaultsと同じ型で値を持つplistファイルを書き、そのドメイン(拡張子なしの絶対パス)を返す。
/// CFPreferencesは絶対パスをドメインとして読める。実際の `com.tokibi.Patrol` には触れない
fn write_domain(directory: &Path) -> String {
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>channels.v1</key><data>{channels}</data>
<key>channels.v1.mutedSeeded</key><true/>
<key>selectedChannelID</key><string>CCCCCCCC-0000-4000-8000-000000000001</string>
<key>collapsedSections</key><array><string>9DA9DE28-0000-4000-8000-000000000002</string></array>
<key>sidebarWidth</key><real>200</real>
<key>rightPaneWidth</key><integer>390</integer>
<key>rightPaneVisible</key><false/>
<key>KeyboardShortcuts_togglePopover</key><string>{{"carbonKeyCode":35,"carbonModifiers":768}}</string>
<key>notificationGroupHeights</key><dict><key>a</key><real>1.5</real></dict>
<key>lastOpened</key><date>2026-01-01T00:00:00Z</date>
<key>AppleShowScrollBars</key><string>WhenScrolling</string>
</dict></plist>"#,
        channels = base64(channels_json().as_bytes())
    );
    let path = directory.join("swift-domain");
    std::fs::write(path.with_extension("plist"), plist).unwrap();
    path.to_str().unwrap().to_owned()
}

#[test]
fn reads_every_plist_type_from_a_domain() {
    let directory = tempfile::tempdir().unwrap();
    let source = CfPreferences::new(&write_domain(directory.path()));

    let mut keys = source.keys();
    keys.sort();
    assert_eq!(keys.len(), 11);
    assert!(keys.contains(&"channels.v1".to_owned()));

    assert_eq!(
        source.value("channels.v1"),
        Some(PlistValue::Data(channels_json().as_bytes().to_vec()))
    );
    assert_eq!(
        source.value("channels.v1.mutedSeeded"),
        Some(PlistValue::Bool(true))
    );
    assert_eq!(
        source.value("rightPaneVisible"),
        Some(PlistValue::Bool(false))
    );
    assert_eq!(
        source.value("selectedChannelID"),
        Some(PlistValue::String(
            "CCCCCCCC-0000-4000-8000-000000000001".to_owned()
        ))
    );
    assert_eq!(
        source.value("collapsedSections"),
        Some(PlistValue::Array(vec![PlistValue::String(
            "9DA9DE28-0000-4000-8000-000000000002".to_owned()
        )]))
    );
    assert_eq!(
        source.value("sidebarWidth"),
        Some(PlistValue::Number(PlistNumber::Real(200.0)))
    );
    assert_eq!(
        source.value("rightPaneWidth"),
        Some(PlistValue::Number(PlistNumber::Int(390)))
    );
    assert_eq!(
        source.value("notificationGroupHeights"),
        Some(PlistValue::Dict(BTreeMap::from([(
            "a".to_owned(),
            PlistValue::Number(PlistNumber::Real(1.5))
        )])))
    );
    // 2026-01-01T00:00:00Z は 2001-01-01 から 25年(うるう年6回)= 9131日
    assert_eq!(
        source.value("lastOpened"),
        Some(PlistValue::Date(9131.0 * 86_400.0))
    );
    assert_eq!(source.value("missing"), None);
}

#[test]
fn a_domain_without_values_has_no_keys() {
    let directory = tempfile::tempdir().unwrap();
    let source = CfPreferences::new(directory.path().join("nothing").to_str().unwrap());

    assert!(source.keys().is_empty());
    assert_eq!(source.value("channels.v1"), None);
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "The test reads the core's state directly. It is not shown on screen"
)]
fn imports_into_a_file_store_that_the_core_reads_and_is_a_no_op_the_second_time() {
    let directory = tempfile::tempdir().unwrap();
    let source = CfPreferences::new(&write_domain(directory.path()));
    let store = Arc::new(FileStore::new(directory.path().join("data")));

    let outcome = import_on_first_launch(&source, store.as_ref());

    assert_eq!(
        outcome,
        ImportOutcome::Imported(ImportReport {
            imported: 8,
            absent: 10,
            invalid: 0,
            ignored: 3,
        })
    );
    assert_eq!(store.get(MARKER_KEY).as_deref(), Some("true"));
    assert_eq!(
        store.get("KeyboardShortcuts_togglePopover").as_deref(),
        Some(r#"{"carbonKeyCode":35,"carbonModifiers":768}"#)
    );
    assert_eq!(store.get("rightPaneWidth").as_deref(), Some("390"));
    assert_eq!(store.get("sidebarWidth").as_deref(), Some("200.0"));
    assert_eq!(store.get("rightPaneVisible").as_deref(), Some("false"));

    let core = Core::new(
        store.clone(),
        Box::new(chrono::Utc::now),
        Box::new(SequentialIdGenerator::new()),
        patrol_core::locale::Locale::Ja,
        crate::copy::initial_names,
    );
    let view = core.view();
    // チャンネルに属さないクエリは末尾の未所属グループになるため、チャンネルのグループだけを見る
    let channels: Vec<_> = view
        .sidebar
        .groups
        .iter()
        .filter(|group| group.channel.is_some())
        .collect();
    assert_eq!(channels.len(), 1);
    assert_eq!(
        channels[0].channel.as_ref().map(|c| c.name.as_str()),
        Some("仕事")
    );
    assert!(channels[0].selected);
    // Swiftが小数(200.0)や整数(390)で保存した幅とペインの開閉を、コアがそのまま読む
    assert_eq!(view.layout.sidebar_width, 200.0);
    assert_eq!(view.layout.activity_width, 390.0);
    assert!(!view.layout.activity_visible);

    assert_eq!(
        import_on_first_launch(&source, store.as_ref()),
        ImportOutcome::AlreadyImported
    );
}
