import Foundation
import XCTest
import Core

private let ghes = GitHubHost(
    id: UUID(uuidString: "AAAAAAAA-0000-4000-8000-000000000001")!,
    hostname: "ghes.example.com",
    pollInterval: 300
)
private let hostList = [GitHubHost.dotCom, ghes]

private let presetChannels = [ChannelConfig.defaultChannel, ChannelConfig.mutedChannel]

private let presetQueries = QueryConfigStore.presets

/// 別の型に読める、構文として紛らわしい、または特殊な文字を含む文字列
private let awkwardStrings = [
    "true", "yes", "null", "~", "123", "0x1F", ".inf", "2024-01-01", "<<",
    "- x", "a: b", "#tag", "@me", "[x]", "{y}", "*star", "&anchor", "!tag", "%dir", "?",
    " 前後の空白 ", "引用\"符\\と'引用符'", "1行目\n2行目", "\u{80}", "日本語", "😀",
]

private func exported(
    channels: [ChannelConfig] = presetChannels,
    queries: [QueryConfig] = presetQueries,
    hosts: [GitHubHost] = [GitHubHost.dotCom],
    file: StaticString = #filePath,
    line: UInt = #line
) -> String {
    do {
        return try SettingsFile.export(channels: channels, queries: queries, hosts: hosts)
    } catch {
        XCTFail("書き出しに失敗: \(error)", file: file, line: line)
        return ""
    }
}

private func decoded(
    _ text: String, hosts: [GitHubHost] = [GitHubHost.dotCom], file: StaticString = #filePath, line: UInt = #line
) -> ImportedSettings? {
    do {
        return try SettingsFile.decode(text, hosts: hosts)
    } catch {
        XCTFail("読み込みに失敗: \(error)", file: file, line: line)
        return nil
    }
}

private func decodeError(
    _ text: String, hosts: [GitHubHost] = [GitHubHost.dotCom], file: StaticString = #filePath, line: UInt = #line
) -> SettingsFileError? {
    do {
        _ = try SettingsFile.decode(text, hosts: hosts)
        XCTFail("エラーになるはずが成功した", file: file, line: line)
        return nil
    } catch {
        return error
    }
}

final class SettingsFileExportTests: XCTestCase {
    func testExportsPresetsAsExactYAML() {
        XCTAssertEqual(exported(), """
        # Patrol チャンネル・クエリ設定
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

        """)
    }

    func testExportsEmptyListsExplicitly() {
        XCTAssertEqual(exported(channels: [], queries: []), """
        # Patrol チャンネル・クエリ設定
        version: 1
        channels: []

        """)
        XCTAssertTrue(exported(channels: [ChannelConfig.mutedChannel], queries: []).contains("  queries: []\n"))
    }

    func testExportsQueriesUnderTheirChannelInStoredOrder() throws {
        let a = TestData.channel(id: UUID(uuidString: "CCCCCCCC-0000-4000-8000-00000000000A")!, name: "A")
        let b = TestData.channel(id: UUID(uuidString: "CCCCCCCC-0000-4000-8000-00000000000B")!, name: "B")
        let queries = [
            TestData.query(id: UUID(uuidString: "00000000-0000-0000-0000-000000000001")!, name: "b1", channelID: b.id),
            TestData.query(id: UUID(uuidString: "00000000-0000-0000-0000-000000000002")!, name: "a1", channelID: a.id),
            TestData.query(id: UUID(uuidString: "00000000-0000-0000-0000-000000000003")!, name: "b2", channelID: b.id),
        ]

        let imported = try XCTUnwrap(decoded(exported(channels: [a, b], queries: queries)))

        XCTAssertEqual(imported.channels.map(\.name), ["A", "B"])
        XCTAssertEqual(imported.queries.map(\.name), ["a1", "b1", "b2"], "チャンネル順に、チャンネル内は保存順")
    }

    func testQuotesStringsThatAnotherYAMLReaderWouldTakeForAnotherType() {
        let strings = ["true", "yes", "null", "~", "123", "0x1F", ".inf", "2024-01-01", "<<"]
        let channels = strings.map { TestData.channel(id: UUID(), name: $0) }

        let text = exported(channels: channels, queries: [])

        for string in strings {
            XCTAssertTrue(text.contains("name: '\(string)'\n"), "\(string) は引用符付きで書く:\n\(text)")
        }
        XCTAssertTrue(text.contains("showInMenuBar: true\n"), "真偽値は引用符なし")
        XCTAssertTrue(text.contains("version: 1\n"), "versionは整数")
    }

    func testWritesHostnameOnlyForNonDotComHosts() {
        let queries = [
            TestData.query(id: UUID(), name: "dotcom nil", hostID: nil, channelID: ChannelConfig.defaultChannel.id),
            TestData.query(id: UUID(), name: "dotcom id", hostID: GitHubHost.dotCom.id, channelID: ChannelConfig.defaultChannel.id),
            TestData.query(id: UUID(), name: "ghes", hostID: ghes.id, channelID: ChannelConfig.defaultChannel.id),
        ]

        let text = exported(queries: queries, hosts: hostList)

        XCTAssertEqual(text.components(separatedBy: "host:").count - 1, 1)
        XCTAssertTrue(text.contains("    host: ghes.example.com\n"))
    }

    func testSkipsQueriesWhoseChannelDoesNotExist() throws {
        let orphan = TestData.query(id: UUID(), name: "孤児", channelID: UUID())

        let text = exported(queries: presetQueries + [orphan])

        XCTAssertFalse(text.contains("孤児"))
        XCTAssertEqual(try XCTUnwrap(decoded(text)).queries.count, 3)
    }

    func testSkippedOrphanQueryDoesNotNeedItsHost() {
        let orphan = TestData.query(id: UUID(), hostID: UUID(), channelID: UUID())

        XCTAssertNoThrow(try SettingsFile.export(channels: presetChannels, queries: [orphan], hosts: [GitHubHost.dotCom]))
    }

    func testThrowsForQueryWhoseHostIsNotInTheHostList() {
        let query = TestData.query(id: UUID(), name: "迷子", hostID: ghes.id, channelID: ChannelConfig.defaultChannel.id)

        XCTAssertThrowsError(try SettingsFile.export(channels: presetChannels, queries: [query], hosts: [GitHubHost.dotCom])) { error in
            guard let error = error as? SettingsFileError else { return XCTFail("SettingsFileErrorのはず: \(error)") }
            XCTAssertNil(error.line)
            XCTAssertTrue(error.message.contains("迷子"), "クエリ名を示す: \(error.message)")
        }
    }
}

final class SettingsFileRoundTripTests: XCTestCase {
    func testPresetsRoundTrip() throws {
        let imported = try XCTUnwrap(decoded(exported()))

        XCTAssertEqual(imported.channels, presetChannels)
        XCTAssertEqual(imported.queries, presetQueries)
        XCTAssertEqual(imported.hosts, [GitHubHost.dotCom])
        XCTAssertEqual(imported.addedHosts, [])
    }

    func testRoundTripKeepsIDsOrderFlagsHostsAndAwkwardStrings() throws {
        let channels = [
            TestData.channel(
                id: UUID(), name: "true", symbolName: "bell.slash", showsInMenuBar: false,
                notifyNew: false, notifyCI: true, notifyReview: false, notifyComment: true
            ),
            TestData.channel(id: UUID(), name: "- 日本語: #タグ", notifyNew: true, notifyCI: false, notifyReview: true, notifyComment: false),
            TestData.channel(id: UUID(), name: " 前後の空白 ", symbolName: "star"),
            TestData.channel(id: UUID(), name: "引用\"符\\と\n改行"),
        ]
        let queries = [
            TestData.query(id: UUID(), name: "@me のPR", searchQuery: "is:open author:@me label:\"needs review\"", hostID: ghes.id, channelID: channels[1].id),
            TestData.query(id: UUID(), name: "123", searchQuery: "is:open  #x: y", hostID: nil, channelID: channels[0].id),
            TestData.query(id: UUID(), name: "ホスト無し", searchQuery: "is:issue", channelID: channels[1].id),
            TestData.query(id: UUID(), name: "dotCom id", searchQuery: "is:pr", hostID: GitHubHost.dotCom.id, channelID: channels[3].id),
        ]

        let imported = try XCTUnwrap(decoded(exported(channels: channels, queries: queries, hosts: hostList), hosts: hostList))

        XCTAssertEqual(imported.channels, channels)
        // チャンネル順に並ぶ。dotCom idを明示したクエリはhostID nilに正規化される
        var expected = [queries[1], queries[0], queries[2], queries[3]]
        expected[3].hostID = nil
        XCTAssertEqual(imported.queries, expected)
        XCTAssertEqual(imported.hosts, hostList)
        XCTAssertEqual(imported.addedHosts, [])
    }

    func testRoundTripKeepsStringsThatLookLikeOtherTypes() throws {
        let channels = awkwardStrings.map { TestData.channel(id: UUID(), name: $0, symbolName: $0) }
        let queries = awkwardStrings.prefix(QueryConfig.maxQueries).map {
            TestData.query(id: UUID(), name: $0, searchQuery: $0, channelID: channels[0].id)
        }

        let text = exported(channels: channels, queries: queries)
        let imported = try XCTUnwrap(decoded(text))

        XCTAssertEqual(imported.channels, channels, text)
        XCTAssertEqual(imported.queries, queries, text)
    }

    func testExportedTextRoundTripsToTheSameText() throws {
        let first = exported(queries: presetQueries, hosts: hostList)
        let imported = try XCTUnwrap(decoded(first, hosts: hostList))

        let second = exported(channels: imported.channels, queries: imported.queries, hosts: imported.hosts)

        XCTAssertEqual(second, first)
    }

    func testDecodesWindowsLineEndingsAndBOM() throws {
        let text = "\u{FEFF}" + exported().replacingOccurrences(of: "\n", with: "\r\n")

        XCTAssertEqual(try XCTUnwrap(decoded(text)).queries, presetQueries)
    }
}

final class SettingsFileDecodeTests: XCTestCase {
    private let id1 = "5C7A11E1-0000-4000-8000-000000000001"
    private let id2 = "5C7A11E1-0000-4000-8000-000000000002"

    // MARK: Defaults

    func testMinimalChannelGetsDefaults() throws {
        let imported = try XCTUnwrap(decoded("""
        version: 1
        channels:
          - name: 最小
        """))

        let channel = try XCTUnwrap(imported.channels.first)
        XCTAssertEqual(channel.name, "最小")
        XCTAssertEqual(channel.symbolName, ChannelConfig.defaultSymbolName)
        XCTAssertTrue(channel.showsInMenuBar)
        XCTAssertFalse(channel.notifyOnNewMatch || channel.notifyOnCIChange || channel.notifyOnReviewDecision || channel.notifyOnNewComment)
        XCTAssertEqual(imported.queries, [])
    }

    func testPartialNotifyAndNullOptionalsAreDefaults() throws {
        let imported = try XCTUnwrap(decoded("""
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
        """))

        let channel = try XCTUnwrap(imported.channels.first)
        XCTAssertEqual(channel.symbolName, ChannelConfig.defaultSymbolName)
        XCTAssertTrue(channel.showsInMenuBar)
        XCTAssertEqual(
            [channel.notifyOnNewMatch, channel.notifyOnCIChange, channel.notifyOnReviewDecision, channel.notifyOnNewComment],
            [false, true, false, false]
        )
    }

    func testMissingIDsGetFreshUniqueUUIDs() throws {
        let text = """
        version: 1
        channels:
          - name: A
            queries:
              - name: Q1
                query: is:open
              - name: Q2
                query: is:open
          - name: B
        """

        let first = try XCTUnwrap(decoded(text))
        let second = try XCTUnwrap(decoded(text))

        let ids = first.channels.map(\.id) + first.queries.map(\.id)
        XCTAssertEqual(Set(ids).count, 4)
        XCTAssertEqual(first.queries.map(\.channelID), [first.channels[0].id, first.channels[0].id])
        XCTAssertNotEqual(first.channels.map(\.id), second.channels.map(\.id), "読み込みのたびに新しいid")
    }

    func testExplicitIDsAreKeptCaseInsensitively() throws {
        let imported = try XCTUnwrap(decoded("""
        version: 1
        channels:
          - id: \(id1.lowercased())
            name: A
        """))

        XCTAssertEqual(imported.channels.first?.id, UUID(uuidString: id1))
    }

    func testChannelWithNoQueriesAndSequenceStyles() throws {
        let imported = try XCTUnwrap(decoded("""
        version: 1
        channels:
        - name: A
          queries:
          - name: Q
            query: "is:open # not a comment"
        - name: B
          queries: []
        """))

        XCTAssertEqual(imported.channels.map(\.name), ["A", "B"])
        XCTAssertEqual(imported.queries.map(\.searchQuery), ["is:open # not a comment"])
    }

    func testEmptyChannelList() throws {
        let imported = try XCTUnwrap(decoded("version: 1\nchannels: []\n"))

        XCTAssertEqual(imported.channels, [])
        XCTAssertEqual(imported.queries, [])
    }

    // MARK: Hosts

    private func hostFile(_ hosts: [String?]) -> String {
        var text = "version: 1\nchannels:\n  - name: A\n    queries:\n"
        for (index, host) in hosts.enumerated() {
            text += "      - name: Q\(index)\n        query: is:open\n"
            if let host { text += "        host: \(host)\n" }
        }
        return text
    }

    func testGitHubComResolvesToNilHostID() throws {
        let imported = try XCTUnwrap(decoded(hostFile([nil, "github.com", "GitHub.com", "\"github.com\""]), hosts: hostList))

        XCTAssertEqual(imported.queries.map(\.hostID), [nil, nil, nil, nil])
        XCTAssertEqual(imported.addedHosts, [])
    }

    func testExistingHostnameResolvesToItsID() throws {
        let imported = try XCTUnwrap(decoded(hostFile(["ghes.example.com", "GHES.Example.com"]), hosts: hostList))

        XCTAssertEqual(imported.queries.map(\.hostID), [ghes.id, ghes.id])
        XCTAssertEqual(imported.hosts, hostList)
        XCTAssertEqual(imported.addedHosts, [])
    }

    func testUnknownHostnameIsAddedOnceEvenWhenReferencedTwice() throws {
        let imported = try XCTUnwrap(decoded(hostFile(["new.example.com", "ghes.example.com", "new.example.com", "other.example.com:8443"]), hosts: hostList))

        XCTAssertEqual(imported.addedHosts.map(\.hostname), ["new.example.com", "other.example.com:8443"], "初出の順に1つずつ")
        XCTAssertEqual(imported.hosts, hostList + imported.addedHosts)
        let newID = try XCTUnwrap(imported.addedHosts.first?.id)
        XCTAssertEqual(imported.queries.map(\.hostID), [newID, ghes.id, newID, imported.addedHosts[1].id])
        XCTAssertEqual(imported.addedHosts.map(\.pollInterval), [GitHubHost.defaultPollInterval, GitHubHost.defaultPollInterval])
        XCTAssertEqual(Set(imported.hosts.map(\.id)).count, 4)
    }

    func testInvalidHostnameIsRejectedWithLine() {
        for host in ["\"bad host\"", "\"a/b\"", "\"user@evil.com\"", "\"http://x.com\"", "\"-x.com\"", "\"x.com:99999\""] {
            let error = decodeError(hostFile([nil, host]), hosts: hostList)
            XCTAssertEqual(error?.line, 9, "host: \(host)")
        }
    }

    func testHostMustBeAString() {
        XCTAssertEqual(decodeError(hostFile([nil, "\n          - a"]), hosts: hostList)?.line, 9)
    }

    func testYAML11BooleansAreAccepted() throws {
        let imported = try XCTUnwrap(decoded("""
        version: 1
        channels:
          - name: A
            showInMenuBar: no
            notify:
              newMatch: yes
              ciChange: On
              reviewDecision: off
              newComment: true
        """))

        let channel = try XCTUnwrap(imported.channels.first)
        XCTAssertFalse(channel.showsInMenuBar)
        XCTAssertEqual(
            [channel.notifyOnNewMatch, channel.notifyOnCIChange, channel.notifyOnReviewDecision, channel.notifyOnNewComment],
            [true, true, false, true]
        )
    }

    func testReadsFlowStyleAndEveryYAMLStringStyle() throws {
        let imported = try XCTUnwrap(decoded("""
        # コメント
        version: 1
        channels:
          - {name: A, symbol: star, notify: {newMatch: true}, queries: [{name: 'Q 1', query: "is:open"}]}
          - name: |-
              B
            queries:
              - name: >-
                  Q
                  2
                query: is:pr
        """))

        XCTAssertEqual(imported.channels.map(\.name), ["A", "B"])
        XCTAssertEqual(imported.channels.first?.symbolName, "star")
        XCTAssertEqual(imported.channels.first?.notifyOnNewMatch, true)
        XCTAssertEqual(imported.queries.map(\.name), ["Q 1", "Q 2"])
    }

    func testAnchorsAndAliasesAreReadAsTheirTarget() throws {
        let imported = try XCTUnwrap(decoded("""
        version: 1
        channels:
          - name: A
            queries: &shared
              - name: Q
                query: is:open
          - name: B
            queries: *shared
        """))

        XCTAssertEqual(imported.queries.map(\.name), ["Q", "Q"])
        XCTAssertEqual(imported.queries.map(\.channelID), imported.channels.map(\.id))
        XCTAssertEqual(Set(imported.queries.map(\.id)).count, 2, "同じ内容でもクエリごとに新しいid")
    }

    // MARK: Errors

    func testErrorsCarryTheOffendingLine() {
        let cases: [(name: String, text: String, line: Int?)] = [
            ("チャンネルの未知キー", "version: 1\nchannels:\n  - name: A\n    notfy:\n      newMatch: true\n", 4),
            ("クエリの未知キー", "version: 1\nchannels:\n  - name: A\n    queries:\n      - name: Q\n        query: x\n        quary: y\n", 7),
            ("notifyの未知キー", "version: 1\nchannels:\n  - name: A\n    notify:\n      newmatch: true\n", 5),
            ("トップレベルの未知キー", "version: 1\nchannels: []\nqueries: []\n", 3),
            ("nameなし", "version: 1\nchannels:\n  - symbol: star\n", 3),
            ("nameが空の値", "version: 1\nchannels:\n  - name:\n    symbol: star\n", 3),
            ("queryなし", "version: 1\nchannels:\n  - name: A\n    queries:\n      - name: Q\n", 5),
            ("クエリのnameなし", "version: 1\nchannels:\n  - name: A\n    queries:\n      - query: x\n", 5),
            ("versionなし", "channels: []\n", 1),
            ("channelsなし", "version: 1\n", 1),
            ("versionが2", "version: 2\nchannels: []\n", 1),
            ("versionが文字列", "version: one\nchannels: []\n", 1),
            ("versionが引用符付き", "version: \"1\"\nchannels: []\n", 1),
            ("チャンネル名が空文字", "version: 1\nchannels:\n  - name: \"\"\n", 3),
            ("チャンネル名が空白のみ", "version: 1\nchannels:\n  - name: \"   \"\n", 3),
            ("クエリ名が空文字", "version: 1\nchannels:\n  - name: A\n    queries:\n      - name: ''\n        query: x\n", 5),
            ("検索式が空白のみ", "version: 1\nchannels:\n  - name: A\n    queries:\n      - name: Q\n        query: ' '\n", 6),
            ("symbolが空文字", "version: 1\nchannels:\n  - name: A\n    symbol: \"\"\n", 4),
            ("showInMenuBarが引用符付きの真偽値", "version: 1\nchannels:\n  - name: A\n    showInMenuBar: \"true\"\n", 4),
            ("showInMenuBarが真偽値でない", "version: 1\nchannels:\n  - name: A\n    showInMenuBar: maybe\n", 4),
            ("notifyの値が真偽値でない", "version: 1\nchannels:\n  - name: A\n    notify:\n      newMatch: 1\n", 5),
            ("notifyがマッピングでない", "version: 1\nchannels:\n  - name: A\n    notify: true\n", 4),
            ("nameがリスト", "version: 1\nchannels:\n  - name:\n      - x\n", 3),
            ("channelsがマッピング", "version: 1\nchannels:\n  name: A\n", 2),
            ("channelsの要素が文字列", "version: 1\nchannels:\n  - A\n", 3),
            ("queriesがマッピング", "version: 1\nchannels:\n  - name: A\n    queries:\n      name: Q\n", 4),
            ("queriesの要素が文字列", "version: 1\nchannels:\n  - name: A\n    queries:\n      - Q\n", 5),
            ("idがUUIDでない", "version: 1\nchannels:\n  - id: not-a-uuid\n    name: A\n", 3),
            ("トップレベルがリスト", "- a\n", 1),
            ("トップレベルがスカラー", "just text\n", 1),
            ("空のファイル", "", nil),
            ("コメントだけのファイル", "# 何もない\n", nil),
            ("フロー形式のチャンネルが文字列", "version: 1\nchannels: [a]\n", 2),
            ("YAMLの構文エラー", "version: 1\nchannels:\n  - name: A\n   symbol: x\n", 4),
            ("閉じていないフロー", "version: 1\nchannels: [\n  {name: A\n", 4),
            ("タブインデント", "version: 1\nchannels:\n\t- name: A\n", 3),
            ("重複したキー", "version: 1\nchannels: []\nversion: 1\n", 1),
            ("チャンネル内の重複したキー", "version: 1\nchannels:\n  - name: A\n    name: B\n", 3),
            ("未定義のエイリアス", "version: 1\nchannels:\n  - *nothing\n", 3),
            ("複数ドキュメント", "version: 1\nchannels: []\n---\nversion: 1\n", 3),
        ]

        for testCase in cases {
            XCTAssertEqual(decodeError(testCase.text)?.line, testCase.line, testCase.name)
        }
    }

    func testDuplicateChannelIDIsRejectedAtTheDuplicate() {
        let error = decodeError("""
        version: 1
        channels:
          - id: \(id1)
            name: A
          - id: \(id2)
            name: B
          - id: \(id1.lowercased())
            name: C
        """)

        XCTAssertEqual(error?.line, 7)
        XCTAssertTrue(error?.message.contains("重複") == true)
    }

    func testDuplicateQueryIDIsRejectedEvenAcrossChannels() {
        let error = decodeError("""
        version: 1
        channels:
          - name: A
            queries:
              - id: \(id1)
                name: Q1
                query: x
          - name: B
            queries:
              - id: \(id1)
                name: Q2
                query: y
        """)

        XCTAssertEqual(error?.line, 10)
    }

    func testChannelAndQueryMayShareAnID() throws {
        let imported = decoded("""
        version: 1
        channels:
          - id: \(id1)
            name: A
            queries:
              - id: \(id1)
                name: Q
                query: x
        """)

        XCTAssertEqual(imported?.channels.first?.id, imported?.queries.first?.id, "チャンネルとクエリのid空間は別")
    }

    func testTooManyQueriesIsRejectedWithoutLine() throws {
        func file(queryCount: Int) -> String {
            var text = "version: 1\nchannels:\n"
            for channel in 0..<2 {
                text += "  - name: C\(channel)\n    queries:\n"
                for index in 0..<(queryCount / 2) {
                    text += "      - name: Q\(index)\n        query: is:open\n"
                }
            }
            return text
        }

        XCTAssertEqual(try XCTUnwrap(decoded(file(queryCount: QueryConfig.maxQueries))).queries.count, QueryConfig.maxQueries)

        let error = decodeError(file(queryCount: QueryConfig.maxQueries + 2))
        XCTAssertNil(error?.line, "ファイル全体にかかる制限")
        XCTAssertTrue(error?.message.contains("\(QueryConfig.maxQueries)") == true)
    }

    func testAliasesCannotSmuggleInMoreThanTheQueryLimit() {
        let aliases = Array(repeating: "*q", count: QueryConfig.maxQueries).joined(separator: ", ")
        let error = decodeError("""
        version: 1
        channels:
          - name: A
            queries: [&q {name: Q, query: x}, \(aliases)]
        """)

        XCTAssertNil(error?.line)
        XCTAssertTrue(error?.message.contains("\(QueryConfig.maxQueries)") == true)
    }

    func testErrorDescriptionIncludesTheLine() {
        XCTAssertEqual(
            SettingsFileError(line: 7, message: "壊れています").errorDescription,
            "7行目: 壊れています"
        )
        XCTAssertEqual(SettingsFileError(line: nil, message: "壊れています").errorDescription, "壊れています")
        XCTAssertEqual(decodeError("version: 2\nchannels: []\n")?.localizedDescription.hasPrefix("1行目: "), true)
    }
}
