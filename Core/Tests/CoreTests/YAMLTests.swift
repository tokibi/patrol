import Foundation
import XCTest
@testable import Core

/// 木を1行に書き出す(行番号は含めない)。plainは`x`、textは`"x"`、nullは`~`
private func dump(_ node: YAMLNode) -> String {
    switch node.value {
    case let .plain(text): text
    case let .text(text): "\"\(text)\""
    case .null: "~"
    case let .mapping(entries): "{" + entries.map { "\($0.key): \(dump($0.value))" }.joined(separator: ", ") + "}"
    case let .sequence(items): "[" + items.map(dump).joined(separator: ", ") + "]"
    }
}

private func parsed(_ text: String, file: StaticString = #filePath, line: UInt = #line) -> String {
    do {
        return dump(try YAML.parse(text))
    } catch {
        XCTFail("パースに失敗: \(error)", file: file, line: line)
        return ""
    }
}

private func parseError(_ text: String, file: StaticString = #filePath, line: UInt = #line) -> SettingsFileError? {
    do {
        let node = try YAML.parse(text)
        XCTFail("エラーになるはずが成功した: \(dump(node))", file: file, line: line)
        return nil
    } catch {
        return error
    }
}

final class YAMLParseTests: XCTestCase {
    func testParsesNestedMappingsAndSequences() {
        let text = """
        version: 1
        channels:
          - id: A
            name: 仕事
            queries:
              - name: Q1
                query: is:open is:pr author:@me
              - name: Q2
                query: is:open
          - id: B
            queries: []
        """

        XCTAssertEqual(
            parsed(text),
            "{version: 1, channels: [{id: A, name: 仕事, queries: [{name: Q1, query: is:open is:pr author:@me}, {name: Q2, query: is:open}]}, {id: B, queries: []}]}"
        )
    }

    func testNodesCarryOneBasedLineNumbers() throws {
        let node = try YAML.parse("a: 1\n\nb:\n  - x: 1\n    y: 2\n")

        guard case let .mapping(entries) = node.value else { return XCTFail("マッピングのはず") }
        XCTAssertEqual(node.line, 1)
        XCTAssertEqual(entries.map(\.line), [1, 3])
        guard case let .sequence(items) = entries[1].value.value else { return XCTFail("シーケンスのはず") }
        XCTAssertEqual(items[0].line, 4)
        guard case let .mapping(itemEntries) = items[0].value else { return XCTFail("マッピングのはず") }
        XCTAssertEqual(itemEntries.map(\.line), [4, 5])
    }

    func testSequenceItemKeyAlignsWithFollowingKeys() {
        XCTAssertEqual(parsed("- a: 1\n  b: 2\n- c: 3\n"), "[{a: 1, b: 2}, {c: 3}]")
        XCTAssertEqual(parsed("-   a: 1\n    b: 2\n"), "[{a: 1, b: 2}]", "ハイフン後の空白が多くても、キーの桁で揃える")
    }

    func testDashAloneIntroducesDeeperBlock() {
        XCTAssertEqual(parsed("-\n  a: 1\n  b: 2\n- x\n"), "[{a: 1, b: 2}, x]")
        XCTAssertEqual(parsed("- - a\n  - b\n- - c\n"), "[[a, b], [c]]")
        XCTAssertEqual(parsed("-\n- x\n"), "[~, x]", "ブロックの無いハイフンだけの項目はnull")
    }

    func testSequenceDirectlyUnderKeyAtSameIndent() {
        let text = """
        queries:
        - name: A
          query: x
        - name: B
          query: y
        other: 1
        """

        XCTAssertEqual(parsed(text), "{queries: [{name: A, query: x}, {name: B, query: y}], other: 1}")
    }

    func testEmptyValueIsNullAndEmptyFlowCollections() {
        XCTAssertEqual(parsed("a:\nb: []\nc: {}\nd: [ ]\n"), "{a: ~, b: [], c: {}, d: []}")
    }

    func testCommentsAndBlankLines() {
        let text = """
        # 先頭のコメント

        a: 1 # 行末のコメント
          # インデントしたコメント行
        b: x#y
        c: "has # inside" # after
        d: 'it''s' # after
        e: # 値の代わりのコメント
        """

        XCTAssertEqual(parsed(text), "{a: 1, b: x#y, c: \"has # inside\", d: \"it's\", e: ~}")
    }

    func testQuotesAndEscapes() {
        XCTAssertEqual(parsed(#"a: "x\ty\n\"z\"\\ \/ \u3042\0""#), "{a: \"x\ty\n\"z\"\\ / あ\0\"}")
        XCTAssertEqual(parsed("a: 'say ''hi'' \\n'\n"), "{a: \"say 'hi' \\n\"}", "単一引用符ではバックスラッシュをそのまま残す")
        XCTAssertEqual(parsed("\"a: b\": 1\n'c d': 2\n"), "{a: b: 1, c d: 2}", "引用符付きキー")
        XCTAssertEqual(parsed("- \"a: b\"\n- 'c'\n"), "[\"a: b\", \"c\"]")
        XCTAssertEqual(parsed("a: \"\"\nb: ''\n"), "{a: \"\", b: \"\"}")
    }

    func testEscapesOtherToolsWrite() {
        // PyYAMLの既定(allow_unicode=False)は非ASCII・制御文字を \x・\u・\U や \a・\e・\_・\N などで書く
        XCTAssertEqual(parsed(#"a: "\u30EC\u30D3\u30E5\u30FC \U0001F600 \x41\a\e\_\N""#), "{a: \"レビュー 😀 A\u{07}\u{1B}\u{A0}\u{85}\"}")
    }

    func testPlainScalarsKeepInnerColonsAndTypesUndecided() throws {
        XCTAssertEqual(parsed("a: http://x:80/y\nb: true\nc: 12\nd: null\n"), "{a: http://x:80/y, b: true, c: 12, d: null}")
        let node = try YAML.parse("a: ~\nb: Null\nc:\nd: x\ne: \"null\"\n")
        guard case let .mapping(entries) = node.value else { return XCTFail("マッピングのはず") }
        XCTAssertEqual(entries.map(\.value.isNull), [true, true, true, false, false], "引用符付きの\"null\"は文字列")
    }

    func testDocumentStartBOMAndCRLF() {
        XCTAssertEqual(parsed("---\na: 1\nb:\n  - x\n"), "{a: 1, b: [x]}")
        XCTAssertEqual(parsed("\u{FEFF}a: 1\n"), "{a: 1}")
        XCTAssertEqual(parsed("a: 1\r\nb:\r\n  - x\r\n  - y\r\n"), "{a: 1, b: [x, y]}")
        XCTAssertEqual(parsed("\u{FEFF}---\r\na: 1\r\n"), "{a: 1}")
    }

    func testCRLFKeepsLineNumbers() {
        XCTAssertEqual(parseError("a: 1\r\nb: 2\r\nb: 3\r\n")?.line, 3)
    }

    func testEmptyDocumentIsNull() throws {
        XCTAssertEqual(parsed(""), "~")
        XCTAssertEqual(parsed("# コメントだけ\n\n"), "~")
        XCTAssertEqual(parsed("---\n"), "~")
        XCTAssertTrue(try YAML.parse("").isNull)
    }

    func testRejectionsReportTheOffendingLine() {
        let cases: [(name: String, text: String, line: Int)] = [
            ("タブインデント", "a:\n\t- x\n", 2),
            ("空白の後のタブ", "a:\n  \tb: 1\n", 2),
            ("深すぎるインデント", "a: 1\n  b: 2\n", 2),
            ("浅すぎて揃わないインデント", "a:\n    b: 1\n  c: 2\n", 3),
            ("ハイフンの桁ずれ", "- a: 1\n   b: 2\n", 2),
            ("閉じていない二重引用符", "a: 1\nb: \"abc\n", 2),
            ("閉じていない単一引用符", "a: 'abc\n", 1),
            ("引用符の後ろの余分な文字", "a: \"x\" y\n", 1),
            ("引用符に接したコメント", "a: \"x\"#y\n", 1),
            ("ブロックスカラー|", "a: |\n  text\n", 1),
            ("ブロックスカラー>", "a: >\n  text\n", 1),
            ("アンカー", "a: &x 1\n", 1),
            ("エイリアス", "a: 1\nb: *x\n", 2),
            ("タグ", "a: !!str 1\n", 1),
            ("空でないフロー配列", "a: [1, 2]\n", 1),
            ("空でないフローマッピング", "a: {b: 1}\n", 1),
            ("キー重複", "a: 1\nb: 2\na: 3\n", 3),
            ("コロンの無い行", "a: 1\nfoo\n", 2),
            ("値に含まれる「: 」", "a: b: c\n", 1),
            ("値が末尾コロン", "a: b:\n", 1),
            ("@で始まる値", "a: @me\n", 1),
            ("ディレクティブ", "%YAML 1.2\n---\na: 1\n", 1),
            ("複合キー", "? a\n: b\n", 1),
            ("不正なエスケープ", "a: \"\\q\"\n", 1),
            ("不正な\\u", "a: \"\\u12\"\n", 1),
            ("サロゲートの\\u", "a: \"\\uD83D\"\n", 1),
            ("短い\\U", "a: \"\\U1F600\"\n", 1),
            ("マッピングの中のハイフン項目", "a: 1\n- b\n", 2),
            ("空のキー", ": 1\n", 1),
        ]

        for testCase in cases {
            XCTAssertEqual(parseError(testCase.text)?.line, testCase.line, testCase.name)
        }
    }

    func testRejectionMessagesNameTheProblem() {
        XCTAssertTrue(parseError("a:\n\tb: 1\n")?.message.contains("タブ") == true)
        XCTAssertTrue(parseError("a: |\n")?.message.contains("ブロックスカラー") == true)
        XCTAssertTrue(parseError("a: &x 1\n")?.message.contains("アンカー") == true)
        XCTAssertTrue(parseError("a: 1\na: 2\n")?.message.contains("「a」") == true)
        XCTAssertEqual(parseError("a: 'x\n")?.errorDescription, "1行目: 引用符が閉じていません")
    }
}

final class YAMLEmitTests: XCTestCase {
    func testTextIsPlainOnlyWhenSafe() {
        let plain = [
            "デフォルト", "レビュー依頼", "自分のPR", "tray.full", "bell.slash", "ghes.example.com",
            "is:open is:pr author:@me", "a b", "it's", "x#y", "a:b", "リポジトリ @me の PR",
        ]
        let quoted = [
            "", "true", "False", "yes", "No", "on", "OFF", "y", "N", "null", "NULL", "~", "~x",
            "- x", "-", "-1", "? x", ": x", ",x", "[x]", "{x}", "#tag", "&a", "*a", "!a", "|x", ">x",
            "'x", "\"x", "%x", "@me", "`x", "=", "<<", "+1", ".5", "123", "1.5", "10.0.0.1",
            " lead", "trail ", "a: b", "a :", "x #y", "end:", "tab\there", "line\nbreak", "cr\rx", "\u{7F}", "a\u{2028}b",
        ]

        for text in plain {
            XCTAssertEqual(emitValue(text), text, "引用符なしで書けるはず: \(text)")
        }
        for text in quoted {
            let output = emitValue(text)
            XCTAssertTrue(output.hasPrefix("\"") && output.hasSuffix("\""), "引用符が要るはず: \(text) → \(output)")
        }
    }

    func testDoubleQuotedEscapes() {
        XCTAssertEqual(emitValue("a\tb\"c\\d"), #""a\tb\"c\\d""#)
        XCTAssertEqual(emitValue("x\ny\tz\r"), #""x\ny\tz\r""#)
        XCTAssertEqual(emitValue("\u{1}"), #""\u0001""#)
        XCTAssertEqual(emitValue("\u{2028}"), #""\u2028""#)
        XCTAssertEqual(emitValue("a\u{80}b"), #""a\u0080b""#, "C1制御文字はYAMLの印字可能文字に含まれない")
        XCTAssertEqual(emitValue("# 日本語"), "\"# 日本語\"", "非ASCIIはそのまま")
    }

    func testEmittedTextParsesBackToTheSameString() throws {
        let samples = [
            "", "true", "- x", "a: b", "#tag", "123", " lead", "trail ", "@me", "日本語 @me", "x #y", "end:",
            "line\nbreak", "tab\there", "quote\"s", "back\\slash", "\u{1}\u{7F}", "a\u{2028}b", "10.0.0.1:8080", "'x", "null",
        ]

        for sample in samples {
            let output = YAML.emit(.mapping([("k", .text(sample)), ("list", .sequence([.text(sample)]))]))
            let node = try YAML.parse(output)
            guard case let .mapping(entries) = node.value,
                  case let .sequence(items) = entries[1].value.value else { return XCTFail("構造が崩れた: \(output)") }
            let values = [entries[0].value, items[0]].map { node -> String? in
                switch node.value {
                case let .plain(text), let .text(text): text
                default: nil
                }
            }
            XCTAssertEqual(values, [sample, sample], "往復で変わった: \(sample.debugDescription) → \(output)")
        }
    }

    func testPlainNodesAreWrittenAsIs() {
        let output = YAML.emit(.mapping([("count", .plain("1")), ("flag", .bool(true)), ("id", .plain("5C7A11E1-0000"))]))

        XCTAssertEqual(output, "count: 1\nflag: true\nid: 5C7A11E1-0000\n")
    }

    func testEmitLayout() {
        let tree = YAMLNode.mapping([
            ("version", .plain("1")),
            ("items", .sequence([
                .mapping([("name", .text("a")), ("tags", .sequence([])), ("meta", .mapping([("k", .text("v"))]))]),
                .text("scalar"),
                .sequence([.text("x"), .text("z")]),
                .mapping([]),
                YAMLNode(line: 0, value: .null),
            ])),
            ("empty", .sequence([])),
            ("none", YAMLNode(line: 0, value: .null)),
            ("true", .text("v")),
        ])

        XCTAssertEqual(YAML.emit(tree, header: "題名\n二行目"), """
        # 題名
        # 二行目
        version: 1
        items:
          - name: a
            tags: []
            meta:
              k: v
          - scalar
          - - x
            - z
          - {}
          -
        empty: []
        none:
        "true": v

        """)
    }

    func testEmittedLayoutParsesBack() throws {
        let tree = YAMLNode.mapping([
            ("items", .sequence([
                .mapping([("name", .text("a")), ("deep", .mapping([("list", .sequence([.mapping([("x", .text("1"))])]))]))]),
                .sequence([.text("x"), .text("z")]),
            ])),
        ])

        let text = YAML.emit(tree, header: "h")

        XCTAssertEqual(parsed(text), "{items: [{name: a, deep: {list: [{x: \"1\"}]}}, [x, z]]}")
    }

    private func emitValue(_ text: String) -> String {
        let output = YAML.emit(.mapping([("k", .text(text))]))
        return String(output.dropFirst(3).dropLast())
    }
}
