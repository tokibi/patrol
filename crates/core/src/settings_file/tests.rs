//! A port of SettingsFileTests.swift.

use proptest::prelude::*;

use super::*;
use crate::channels::ChannelConfig;
use crate::hosts::GitHubHost;
use crate::ids::SequentialIdGenerator;
use crate::queries::QueryConfigStore;
use crate::test_data;

fn hosts_with_ghes() -> Vec<GitHubHost> {
    vec![GitHubHost::dot_com(), test_data::ghes()]
}

fn preset_channels() -> Vec<ChannelConfig> {
    vec![
        ChannelConfig::default_channel(&crate::test_support::ja_names()),
        ChannelConfig::muted_channel(&crate::test_support::ja_names()),
    ]
}

fn preset_queries() -> Vec<QueryConfig> {
    QueryConfigStore::presets(&crate::test_support::ja_names())
}

/// Strings that can be read as another type, are confusing as syntax, or contain special characters
const AWKWARD_STRINGS: [&str; 26] = [
    "true",
    "yes",
    "null",
    "~",
    "123",
    "0x1F",
    ".inf",
    "2024-01-01",
    "<<",
    "- x",
    "a: b",
    "#tag",
    "@me",
    "[x]",
    "{y}",
    "*star",
    "&anchor",
    "!tag",
    "%dir",
    "?",
    " 前後の空白 ",
    "引用\"符\\と'引用符'",
    "1行目\n2行目",
    "\u{80}",
    "日本語",
    "😀",
];

fn exported(channels: &[ChannelConfig], queries: &[QueryConfig], hosts: &[GitHubHost]) -> String {
    export(channels, queries, hosts).unwrap_or_else(|error| panic!("書き出しに失敗: {error}"))
}

fn exported_presets() -> String {
    exported(
        &preset_channels(),
        &preset_queries(),
        &[GitHubHost::dot_com()],
    )
}

fn decoded(text: &str) -> ImportedSettings {
    decoded_with(text, &[GitHubHost::dot_com()])
}

fn decoded_with(text: &str, hosts: &[GitHubHost]) -> ImportedSettings {
    decode(text, hosts, &mut SequentialIdGenerator::new())
        .unwrap_or_else(|error| panic!("読み込みに失敗: {error}"))
}

fn decode_error(text: &str) -> SettingsFileError {
    decode_error_with(text, &[GitHubHost::dot_com()])
}

fn decode_error_with(text: &str, hosts: &[GitHubHost]) -> SettingsFileError {
    match decode(text, hosts, &mut SequentialIdGenerator::new()) {
        Ok(_) => panic!("エラーになるはずが成功した: {text:?}"),
        Err(error) => error,
    }
}

fn channel_named(name: &str) -> ChannelConfig {
    ChannelConfig {
        id: ChannelId::new(test_data::unique_uuid()),
        name: name.to_owned(),
        ..test_data::channel()
    }
}

fn query_in(channel_id: ChannelId, name: &str, search_query: &str) -> QueryConfig {
    QueryConfig {
        id: QueryId::new(test_data::unique_uuid()),
        name: name.to_owned(),
        search_query: search_query.to_owned(),
        host_id: None,
        channel_id,
    }
}

const ID1: &str = "5C7A11E1-0000-4000-8000-000000000001";
const ID2: &str = "5C7A11E1-0000-4000-8000-000000000002";

// MARK: - SettingsFileExportTests

#[test]
fn exports_presets_as_exact_yaml() {
    assert_eq!(
        exported_presets(),
        "\
# Patrol channels and queries
version: 1
channels:
- id: 5C7A11E1-0000-4000-8000-000000000001
  name: デフォルト
  symbol: tray.full
  showInMenuBar: true
  notify:
    newMatch: true
    ciChange: false
    reviewDecision: false
    newComment: false
  queries:
  - id: 9DA9DE28-0000-4000-8000-000000000001
    name: レビュー依頼
    query: is:open is:pr review-requested:@me
- id: 5C7A11E1-0000-4000-8000-000000000002
  name: 通知なし
  symbol: bell.slash
  showInMenuBar: false
  notify:
    newMatch: false
    ciChange: false
    reviewDecision: false
    newComment: false
  queries:
  - id: 9DA9DE28-0000-4000-8000-000000000002
    name: 自分のPR
    query: is:open is:pr author:@me
  - id: 9DA9DE28-0000-4000-8000-000000000003
    name: アサインissue
    query: is:open is:issue assignee:@me
"
    );
}

#[test]
fn exports_empty_lists_explicitly() {
    assert_eq!(
        exported(&[], &[], &[GitHubHost::dot_com()]),
        "# Patrol channels and queries\nversion: 1\nchannels: []\n"
    );
    assert!(exported(
        &[ChannelConfig::muted_channel(
            &crate::test_support::ja_names()
        )],
        &[],
        &[GitHubHost::dot_com()]
    )
    .contains("  queries: []\n"));
}

#[test]
fn exports_queries_under_their_channel_in_stored_order() {
    let a = ChannelConfig {
        id: ChannelId::from_u128(0xCCCCCCCC_0000_4000_8000_00000000000A),
        name: "A".to_owned(),
        ..test_data::channel()
    };
    let b = ChannelConfig {
        id: ChannelId::from_u128(0xCCCCCCCC_0000_4000_8000_00000000000B),
        name: "B".to_owned(),
        ..test_data::channel()
    };
    let queries = [
        QueryConfig::new(QueryId::from_u128(1), "b1", "is:open is:pr", b.id),
        QueryConfig::new(QueryId::from_u128(2), "a1", "is:open is:pr", a.id),
        QueryConfig::new(QueryId::from_u128(3), "b2", "is:open is:pr", b.id),
    ];

    let imported = decoded(&exported(&[a, b], &queries, &[GitHubHost::dot_com()]));

    let channel_names: Vec<&str> = imported.channels.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(channel_names, ["A", "B"]);
    // In channel order, and within a channel in stored order
    let query_names: Vec<&str> = imported.queries.iter().map(|q| q.name.as_str()).collect();
    assert_eq!(query_names, ["a1", "b1", "b2"]);
}

#[test]
fn quotes_strings_that_another_yaml_reader_would_take_for_another_type() {
    let strings = [
        "true",
        "yes",
        "null",
        "~",
        "123",
        "0x1F",
        ".inf",
        "2024-01-01",
        "<<",
    ];
    let channels: Vec<ChannelConfig> = strings.iter().map(|name| channel_named(name)).collect();

    let text = exported(&channels, &[], &[GitHubHost::dot_com()]);

    for string in strings {
        assert!(
            text.contains(&format!("name: '{string}'\n")),
            "{string} は引用符付きで書く:\n{text}"
        );
    }
    assert!(text.contains("showInMenuBar: true\n"), "真偽値は引用符なし");
    assert!(text.contains("version: 1\n"), "versionは整数");
}

#[test]
fn writes_hostname_only_for_non_dot_com_hosts() {
    let default_id = ChannelConfig::DEFAULT_CHANNEL_ID;
    let ghes = test_data::ghes();
    let queries = [
        query_in(default_id, "dotcom nil", "is:open"),
        QueryConfig {
            host_id: Some(GitHubHost::DOT_COM_ID),
            ..query_in(default_id, "dotcom id", "is:open")
        },
        QueryConfig {
            host_id: Some(ghes.id),
            ..query_in(default_id, "ghes", "is:open")
        },
    ];

    let text = exported(&preset_channels(), &queries, &hosts_with_ghes());

    assert_eq!(text.matches("host:").count(), 1);
    assert!(text.contains("    host: ghes.example.com\n"));
}

#[test]
fn skips_queries_whose_channel_does_not_exist() {
    let orphan = query_in(ChannelId::new(test_data::unique_uuid()), "孤児", "is:open");
    let mut queries = preset_queries();
    queries.push(orphan);

    let text = exported(&preset_channels(), &queries, &[GitHubHost::dot_com()]);

    assert!(!text.contains("孤児"));
    assert_eq!(decoded(&text).queries.len(), 3);
}

#[test]
fn skipped_orphan_query_does_not_need_its_host() {
    let orphan = QueryConfig {
        host_id: Some(HostId::new(test_data::unique_uuid())),
        ..query_in(ChannelId::new(test_data::unique_uuid()), "", "is:open")
    };

    assert!(export(&preset_channels(), &[orphan], &[GitHubHost::dot_com()]).is_ok());
}

#[test]
fn throws_for_query_whose_host_is_not_in_the_host_list() {
    let query = QueryConfig {
        host_id: Some(test_data::ghes().id),
        ..query_in(ChannelConfig::DEFAULT_CHANNEL_ID, "迷子", "is:open")
    };

    let error = export(&preset_channels(), &[query], &[GitHubHost::dot_com()]).unwrap_err();

    assert_eq!(
        error,
        SettingsFileError::new(
            None,
            SettingsFileErrorKind::QueryHostMissing {
                query: "迷子".to_owned()
            }
        ),
        "クエリ名を示す"
    );
}

// MARK: - SettingsFileRoundTripTests

#[test]
fn presets_round_trip() {
    let imported = decoded(&exported_presets());

    assert_eq!(imported.channels, preset_channels());
    assert_eq!(imported.queries, preset_queries());
    assert_eq!(imported.hosts, vec![GitHubHost::dot_com()]);
    assert_eq!(imported.added_hosts, Vec::<GitHubHost>::new());
}

#[test]
fn round_trip_keeps_ids_order_flags_hosts_and_awkward_strings() {
    let channels = vec![
        ChannelConfig {
            symbol_name: "bell.slash".to_owned(),
            shows_in_menu_bar: false,
            notify_on_new_match: false,
            notify_on_ci_change: true,
            notify_on_review_decision: false,
            notify_on_new_comment: true,
            ..channel_named("true")
        },
        ChannelConfig {
            notify_on_new_match: true,
            notify_on_ci_change: false,
            notify_on_review_decision: true,
            notify_on_new_comment: false,
            ..channel_named("- 日本語: #タグ")
        },
        ChannelConfig {
            symbol_name: "star".to_owned(),
            ..channel_named(" 前後の空白 ")
        },
        channel_named("引用\"符\\と\n改行"),
    ];
    let ghes = test_data::ghes();
    let queries = vec![
        QueryConfig {
            host_id: Some(ghes.id),
            ..query_in(
                channels[1].id,
                "@me のPR",
                "is:open author:@me label:\"needs review\"",
            )
        },
        query_in(channels[0].id, "123", "is:open  #x: y"),
        query_in(channels[1].id, "ホスト無し", "is:issue"),
        QueryConfig {
            host_id: Some(GitHubHost::DOT_COM_ID),
            ..query_in(channels[3].id, "dotCom id", "is:pr")
        },
    ];

    let hosts = hosts_with_ghes();
    let imported = decoded_with(&exported(&channels, &queries, &hosts), &hosts);

    assert_eq!(imported.channels, channels);
    // Lined up in channel order. A query with an explicit dotCom id is normalized to hostID nil
    let mut expected = vec![
        queries[1].clone(),
        queries[0].clone(),
        queries[2].clone(),
        queries[3].clone(),
    ];
    expected[3].host_id = None;
    assert_eq!(imported.queries, expected);
    assert_eq!(imported.hosts, hosts);
    assert_eq!(imported.added_hosts, Vec::<GitHubHost>::new());
}

#[test]
fn round_trip_keeps_strings_that_look_like_other_types() {
    let channels: Vec<ChannelConfig> = AWKWARD_STRINGS
        .iter()
        .map(|string| ChannelConfig {
            symbol_name: (*string).to_owned(),
            ..channel_named(string)
        })
        .collect();
    let queries: Vec<QueryConfig> = AWKWARD_STRINGS
        .iter()
        .take(QueryConfig::MAX_QUERIES)
        .map(|string| query_in(channels[0].id, string, string))
        .collect();

    let text = exported(&channels, &queries, &[GitHubHost::dot_com()]);
    let imported = decoded(&text);

    assert_eq!(imported.channels, channels, "{text}");
    assert_eq!(imported.queries, queries, "{text}");
}

#[test]
fn exported_text_round_trips_to_the_same_text() {
    let hosts = hosts_with_ghes();
    let first = exported(&preset_channels(), &preset_queries(), &hosts);
    let imported = decoded_with(&first, &hosts);

    let second = exported(&imported.channels, &imported.queries, &imported.hosts);

    assert_eq!(second, first);
}

#[test]
fn decodes_windows_line_endings_and_bom() {
    let text = format!("\u{FEFF}{}", exported_presets().replace('\n', "\r\n"));

    assert_eq!(decoded(&text).queries, preset_queries());
}

// MARK: - SettingsFileDecodeTests: Defaults

#[test]
fn minimal_channel_gets_defaults() {
    let imported = decoded("version: 1\nchannels:\n  - name: 最小");

    let channel = &imported.channels[0];
    assert_eq!(channel.name, "最小");
    assert_eq!(channel.symbol_name, ChannelConfig::DEFAULT_SYMBOL_NAME);
    assert!(channel.shows_in_menu_bar);
    assert!(
        !(channel.notify_on_new_match
            || channel.notify_on_ci_change
            || channel.notify_on_review_decision
            || channel.notify_on_new_comment)
    );
    assert_eq!(imported.queries, Vec::<QueryConfig>::new());
}

#[test]
fn partial_notify_and_null_optionals_are_defaults() {
    let imported = decoded(
        "\
version: 1
channels:
  - name: A
    symbol:
    showInMenuBar: ~
    notify:
      ciChange: True
      newComment: FALSE
      newMatch: null
    queries:
",
    );

    let channel = &imported.channels[0];
    assert_eq!(channel.symbol_name, ChannelConfig::DEFAULT_SYMBOL_NAME);
    assert!(channel.shows_in_menu_bar);
    assert_eq!(
        [
            channel.notify_on_new_match,
            channel.notify_on_ci_change,
            channel.notify_on_review_decision,
            channel.notify_on_new_comment
        ],
        [false, true, false, false]
    );
}

#[test]
fn missing_ids_get_fresh_unique_uuids() {
    let text = "\
version: 1
channels:
  - name: A
    queries:
      - name: Q1
        query: is:open
      - name: Q2
        query: is:open
  - name: B
";
    let hosts = [GitHubHost::dot_com()];
    let mut ids = SequentialIdGenerator::new();

    let first = decode(text, &hosts, &mut ids).unwrap();
    let second = decode(text, &hosts, &mut ids).unwrap();

    let all_ids: HashSet<Uuid> = first
        .channels
        .iter()
        .map(|channel| channel.id.as_uuid())
        .chain(first.queries.iter().map(|query| query.id.as_uuid()))
        .collect();
    assert_eq!(all_ids.len(), 4);
    let channel_ids: Vec<ChannelId> = first.channels.iter().map(|channel| channel.id).collect();
    assert_eq!(
        first
            .queries
            .iter()
            .map(|query| query.channel_id)
            .collect::<Vec<_>>(),
        [channel_ids[0], channel_ids[0]]
    );
    assert_ne!(
        channel_ids,
        second
            .channels
            .iter()
            .map(|channel| channel.id)
            .collect::<Vec<_>>(),
        "読み込みのたびに新しいid"
    );
}

#[test]
fn explicit_ids_are_kept_case_insensitively() {
    let imported = decoded(&format!(
        "version: 1\nchannels:\n  - id: {}\n    name: A\n",
        ID1.to_lowercase()
    ));

    assert_eq!(
        imported.channels.first().map(|channel| channel.id),
        ChannelId::parse(ID1)
    );
}

#[test]
fn channel_with_no_queries_and_sequence_styles() {
    let imported = decoded(
        "\
version: 1
channels:
- name: A
  queries:
  - name: Q
    query: \"is:open # not a comment\"
- name: B
  queries: []
",
    );

    let names: Vec<&str> = imported.channels.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["A", "B"]);
    let queries: Vec<&str> = imported
        .queries
        .iter()
        .map(|q| q.search_query.as_str())
        .collect();
    assert_eq!(queries, ["is:open # not a comment"]);
}

#[test]
fn empty_channel_list() {
    let imported = decoded("version: 1\nchannels: []\n");

    assert_eq!(imported.channels, Vec::<ChannelConfig>::new());
    assert_eq!(imported.queries, Vec::<QueryConfig>::new());
}

// MARK: Hosts

fn host_file(hosts: &[Option<&str>]) -> String {
    let mut text = String::from("version: 1\nchannels:\n  - name: A\n    queries:\n");
    for (index, host) in hosts.iter().enumerate() {
        text += &format!("      - name: Q{index}\n        query: is:open\n");
        if let Some(host) = host {
            text += &format!("        host: {host}\n");
        }
    }
    text
}

#[test]
fn git_hub_com_resolves_to_nil_host_id() {
    let imported = decoded_with(
        &host_file(&[
            None,
            Some("github.com"),
            Some("GitHub.com"),
            Some("\"github.com\""),
        ]),
        &hosts_with_ghes(),
    );

    let host_ids: Vec<Option<HostId>> = imported.queries.iter().map(|q| q.host_id).collect();
    assert_eq!(host_ids, [None, None, None, None]);
    assert_eq!(imported.added_hosts, Vec::<GitHubHost>::new());
}

#[test]
fn existing_hostname_resolves_to_its_id() {
    let ghes = test_data::ghes();
    let imported = decoded_with(
        &host_file(&[Some("ghes.example.com"), Some("GHES.Example.com")]),
        &hosts_with_ghes(),
    );

    let host_ids: Vec<Option<HostId>> = imported.queries.iter().map(|q| q.host_id).collect();
    assert_eq!(host_ids, [Some(ghes.id), Some(ghes.id)]);
    assert_eq!(imported.hosts, hosts_with_ghes());
    assert_eq!(imported.added_hosts, Vec::<GitHubHost>::new());
}

#[test]
fn unknown_hostname_is_added_once_even_when_referenced_twice() {
    let ghes = test_data::ghes();
    let imported = decoded_with(
        &host_file(&[
            Some("new.example.com"),
            Some("ghes.example.com"),
            Some("new.example.com"),
            Some("other.example.com:8443"),
        ]),
        &hosts_with_ghes(),
    );

    // One at a time, in order of first appearance
    let added_names: Vec<&str> = imported
        .added_hosts
        .iter()
        .map(|h| h.hostname.as_str())
        .collect();
    assert_eq!(added_names, ["new.example.com", "other.example.com:8443"]);
    let mut expected_hosts = hosts_with_ghes();
    expected_hosts.extend(imported.added_hosts.clone());
    assert_eq!(imported.hosts, expected_hosts);
    let new_id = imported.added_hosts[0].id;
    let host_ids: Vec<Option<HostId>> = imported.queries.iter().map(|q| q.host_id).collect();
    assert_eq!(
        host_ids,
        [
            Some(new_id),
            Some(ghes.id),
            Some(new_id),
            Some(imported.added_hosts[1].id)
        ]
    );
    let intervals: Vec<f64> = imported
        .added_hosts
        .iter()
        .map(|h| h.poll_interval)
        .collect();
    assert_eq!(intervals, [GitHubHost::DEFAULT_POLL_INTERVAL; 2]);
    let unique: HashSet<HostId> = imported.hosts.iter().map(|h| h.id).collect();
    assert_eq!(unique.len(), 4);
}

#[test]
fn invalid_hostname_is_rejected_with_line() {
    for host in [
        "\"bad host\"",
        "\"a/b\"",
        "\"user@evil.com\"",
        "\"http://x.com\"",
        "\"-x.com\"",
        "\"x.com:99999\"",
    ] {
        let error = decode_error_with(&host_file(&[None, Some(host)]), &hosts_with_ghes());
        assert_eq!(error.line, Some(9), "host: {host}");
    }
}

#[test]
fn host_must_be_a_string() {
    let error = decode_error_with(
        &host_file(&[None, Some("\n          - a")]),
        &hosts_with_ghes(),
    );

    assert_eq!(error.line, Some(9));
}

#[test]
fn yaml11_booleans_are_accepted() {
    let imported = decoded(
        "\
version: 1
channels:
  - name: A
    showInMenuBar: no
    notify:
      newMatch: yes
      ciChange: On
      reviewDecision: off
      newComment: true
",
    );

    let channel = &imported.channels[0];
    assert!(!channel.shows_in_menu_bar);
    assert_eq!(
        [
            channel.notify_on_new_match,
            channel.notify_on_ci_change,
            channel.notify_on_review_decision,
            channel.notify_on_new_comment
        ],
        [true, true, false, true]
    );
}

#[test]
fn reads_flow_style_and_every_yaml_string_style() {
    let imported = decoded(
        "\
# コメント
version: 1
channels:
  - {name: A, symbol: star, notify: {newMatch: true}, queries: [{name: 'Q 1', query: \"is:open\"}]}
  - name: |-
      B
    queries:
      - name: >-
          Q
          2
        query: is:pr
",
    );

    let names: Vec<&str> = imported.channels.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["A", "B"]);
    assert_eq!(imported.channels[0].symbol_name, "star");
    assert!(imported.channels[0].notify_on_new_match);
    let query_names: Vec<&str> = imported.queries.iter().map(|q| q.name.as_str()).collect();
    assert_eq!(query_names, ["Q 1", "Q 2"]);
}

#[test]
fn anchors_and_aliases_are_read_as_their_target() {
    let imported = decoded(
        "\
version: 1
channels:
  - name: A
    queries: &shared
      - name: Q
        query: is:open
  - name: B
    queries: *shared
",
    );

    let names: Vec<&str> = imported.queries.iter().map(|q| q.name.as_str()).collect();
    assert_eq!(names, ["Q", "Q"]);
    let query_channels: Vec<ChannelId> = imported.queries.iter().map(|q| q.channel_id).collect();
    let channel_ids: Vec<ChannelId> = imported.channels.iter().map(|c| c.id).collect();
    assert_eq!(query_channels, channel_ids);
    let unique: HashSet<QueryId> = imported.queries.iter().map(|q| q.id).collect();
    assert_eq!(unique.len(), 2, "同じ内容でもクエリごとに新しいid");
}

// MARK: Errors

#[test]
fn errors_carry_the_offending_line() {
    let cases: &[(&str, &str, Option<usize>)] = &[
        ("チャンネルの未知キー", "version: 1\nchannels:\n  - name: A\n    notfy:\n      newMatch: true\n", Some(4)),
        ("クエリの未知キー", "version: 1\nchannels:\n  - name: A\n    queries:\n      - name: Q\n        query: x\n        quary: y\n", Some(7)),
        ("notifyの未知キー", "version: 1\nchannels:\n  - name: A\n    notify:\n      newmatch: true\n", Some(5)),
        ("トップレベルの未知キー", "version: 1\nchannels: []\nqueries: []\n", Some(3)),
        ("nameなし", "version: 1\nchannels:\n  - symbol: star\n", Some(3)),
        ("nameが空の値", "version: 1\nchannels:\n  - name:\n    symbol: star\n", Some(3)),
        ("queryなし", "version: 1\nchannels:\n  - name: A\n    queries:\n      - name: Q\n", Some(5)),
        ("クエリのnameなし", "version: 1\nchannels:\n  - name: A\n    queries:\n      - query: x\n", Some(5)),
        ("versionなし", "channels: []\n", Some(1)),
        ("channelsなし", "version: 1\n", Some(1)),
        ("versionが2", "version: 2\nchannels: []\n", Some(1)),
        ("versionが文字列", "version: one\nchannels: []\n", Some(1)),
        ("versionが引用符付き", "version: \"1\"\nchannels: []\n", Some(1)),
        ("チャンネル名が空文字", "version: 1\nchannels:\n  - name: \"\"\n", Some(3)),
        ("チャンネル名が空白のみ", "version: 1\nchannels:\n  - name: \"   \"\n", Some(3)),
        ("クエリ名が空文字", "version: 1\nchannels:\n  - name: A\n    queries:\n      - name: ''\n        query: x\n", Some(5)),
        ("検索式が空白のみ", "version: 1\nchannels:\n  - name: A\n    queries:\n      - name: Q\n        query: ' '\n", Some(6)),
        ("symbolが空文字", "version: 1\nchannels:\n  - name: A\n    symbol: \"\"\n", Some(4)),
        ("showInMenuBarが引用符付きの真偽値", "version: 1\nchannels:\n  - name: A\n    showInMenuBar: \"true\"\n", Some(4)),
        ("showInMenuBarが真偽値でない", "version: 1\nchannels:\n  - name: A\n    showInMenuBar: maybe\n", Some(4)),
        ("notifyの値が真偽値でない", "version: 1\nchannels:\n  - name: A\n    notify:\n      newMatch: 1\n", Some(5)),
        ("notifyがマッピングでない", "version: 1\nchannels:\n  - name: A\n    notify: true\n", Some(4)),
        ("nameがリスト", "version: 1\nchannels:\n  - name:\n      - x\n", Some(3)),
        ("channelsがマッピング", "version: 1\nchannels:\n  name: A\n", Some(2)),
        ("channelsの要素が文字列", "version: 1\nchannels:\n  - A\n", Some(3)),
        ("queriesがマッピング", "version: 1\nchannels:\n  - name: A\n    queries:\n      name: Q\n", Some(4)),
        ("queriesの要素が文字列", "version: 1\nchannels:\n  - name: A\n    queries:\n      - Q\n", Some(5)),
        ("idがUUIDでない", "version: 1\nchannels:\n  - id: not-a-uuid\n    name: A\n", Some(3)),
        ("トップレベルがリスト", "- a\n", Some(1)),
        ("トップレベルがスカラー", "just text\n", Some(1)),
        ("空のファイル", "", None),
        ("コメントだけのファイル", "# 何もない\n", None),
        ("フロー形式のチャンネルが文字列", "version: 1\nchannels: [a]\n", Some(2)),
        ("YAMLの構文エラー", "version: 1\nchannels:\n  - name: A\n   symbol: x\n", Some(4)),
        ("閉じていないフロー", "version: 1\nchannels: [\n  {name: A\n", Some(4)),
        ("タブインデント", "version: 1\nchannels:\n\t- name: A\n", Some(3)),
        ("重複したキー", "version: 1\nchannels: []\nversion: 1\n", Some(1)),
        ("チャンネル内の重複したキー", "version: 1\nchannels:\n  - name: A\n    name: B\n", Some(3)),
        ("未定義のエイリアス", "version: 1\nchannels:\n  - *nothing\n", Some(3)),
        ("複数ドキュメント", "version: 1\nchannels: []\n---\nversion: 1\n", Some(3)),
    ];

    for &(name, text, line) in cases {
        assert_eq!(decode_error(text).line, line, "{name}");
    }
}

#[test]
fn duplicate_channel_id_is_rejected_at_the_duplicate() {
    let error = decode_error(&format!(
        "\
version: 1
channels:
  - id: {ID1}
    name: A
  - id: {ID2}
    name: B
  - id: {}
    name: C
",
        ID1.to_lowercase()
    ));

    assert_eq!(error.line, Some(7));
    assert_eq!(
        error.kind,
        SettingsFileErrorKind::DuplicateId {
            key: "id".to_owned(),
            id: ID1.to_owned()
        }
    );
}

#[test]
fn duplicate_query_id_is_rejected_even_across_channels() {
    let error = decode_error(&format!(
        "\
version: 1
channels:
  - name: A
    queries:
      - id: {ID1}
        name: Q1
        query: x
  - name: B
    queries:
      - id: {ID1}
        name: Q2
        query: y
"
    ));

    assert_eq!(error.line, Some(10));
}

#[test]
fn channel_and_query_may_share_an_id() {
    let imported = decoded(&format!(
        "\
version: 1
channels:
  - id: {ID1}
    name: A
    queries:
      - id: {ID1}
        name: Q
        query: x
"
    ));

    // Channels and queries have separate id spaces
    assert_eq!(
        imported
            .channels
            .first()
            .map(|channel| channel.id.as_uuid()),
        imported.queries.first().map(|query| query.id.as_uuid())
    );
}

#[test]
fn too_many_queries_is_rejected_without_line() {
    fn file(query_count: usize) -> String {
        let mut text = String::from("version: 1\nchannels:\n");
        for channel in 0..2 {
            text += &format!("  - name: C{channel}\n    queries:\n");
            for index in 0..(query_count / 2) {
                text += &format!("      - name: Q{index}\n        query: is:open\n");
            }
        }
        text
    }

    assert_eq!(
        decoded(&file(QueryConfig::MAX_QUERIES)).queries.len(),
        QueryConfig::MAX_QUERIES
    );

    let error = decode_error(&file(QueryConfig::MAX_QUERIES + 2));
    assert_eq!(error.line, None, "ファイル全体にかかる制限");
    assert_eq!(
        error.kind,
        SettingsFileErrorKind::TooManyQueries {
            max: QueryConfig::MAX_QUERIES
        }
    );
}

#[test]
fn aliases_cannot_smuggle_in_more_than_the_query_limit() {
    let aliases = ["*q"; QueryConfig::MAX_QUERIES].join(", ");
    let error = decode_error(&format!(
        "\
version: 1
channels:
  - name: A
    queries: [&q {{name: Q, query: x}}, {aliases}]
"
    ));

    assert_eq!(error.line, None);
    assert_eq!(
        error.kind,
        SettingsFileErrorKind::TooManyQueries {
            max: QueryConfig::MAX_QUERIES
        }
    );
}

#[test]
fn the_developer_description_includes_the_line() {
    let with_line = SettingsFileError::new(Some(7), SettingsFileErrorKind::Empty);
    assert!(with_line.to_string().starts_with("line 7: "));
    let without_line = SettingsFileError::new(None, SettingsFileErrorKind::Empty);
    assert!(!without_line.to_string().contains("line"));
}

// MARK: - Properties

fn arbitrary_text() -> impl Strategy<Value = String> {
    // Reading rejects an empty string and a whitespace-only string. A leading BOM is dropped by Yams's reader, so it is not included
    "[ -~\n\t\u{a0}\u{3000}éあ😀]{1,16}"
        .prop_filter("空白のみは読み込みで拒否される", |text| {
            !text.chars().all(is_whitespace_or_newline)
        })
}

proptest! {
    /// For any string, reading back the written YAML gives the same value (a string that can be read as another type is protected by quotes)
    #[test]
    fn exported_strings_survive_a_round_trip(
        channel_name in arbitrary_text(),
        symbol in arbitrary_text(),
        query_name in arbitrary_text(),
        search_query in arbitrary_text(),
        flags in proptest::array::uniform5(any::<bool>()),
    ) {
        let channel = ChannelConfig {
            id: ChannelId::from_u128(1),
            name: channel_name,
            symbol_name: symbol,
            shows_in_menu_bar: flags[0],
            notify_on_new_match: flags[1],
            notify_on_ci_change: flags[2],
            notify_on_review_decision: flags[3],
            notify_on_new_comment: flags[4],
        };
        let query = QueryConfig::new(QueryId::from_u128(2), query_name, search_query, channel.id);
        let hosts = [GitHubHost::dot_com()];

        let text = export(std::slice::from_ref(&channel), std::slice::from_ref(&query), &hosts).unwrap();
        let imported = decode(&text, &hosts, &mut SequentialIdGenerator::new()).unwrap();

        // Writing out again what was read gives the same text
        let rewritten = export(&imported.channels, &imported.queries, &hosts).unwrap();
        prop_assert_eq!(&rewritten, &text);
        prop_assert_eq!(imported.channels, vec![channel]);
        prop_assert_eq!(imported.queries, vec![query]);
    }
}
