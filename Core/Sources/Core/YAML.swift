import Foundation

/// YAMLの木。テキストとドメイン型(`SettingsFile`)の間の唯一の中間表現。
/// 外部のYAMLライブラリは使わず、設定ファイルに要る部分集合だけを自前で読み書きする
/// (SPEC「Ask first」: 外部依存の追加を避ける)。
struct YAMLNode: Equatable, Sendable {
    struct Entry: Equatable, Sendable {
        let key: String
        /// キーが書かれた行(1始まり)。書き出し用に組み立てたノードは0
        let line: Int
        let value: YAMLNode
    }

    enum Value: Equatable, Sendable {
        /// 引用符なしのスカラー。型(真偽値・整数・文字列)は読む側が決める。書き出しはそのまま
        case plain(String)
        /// 文字列。読み込みでは引用符付きスカラー。書き出しは安全なら引用符なし、そうでなければ二重引用符
        case text(String)
        case null
        case mapping([Entry])
        case sequence([YAMLNode])
    }

    /// 1始まり。書き出し用に組み立てたノードは0
    let line: Int
    let value: Value

    /// 空の値(`key:` / `null` / `~`)
    var isNull: Bool {
        switch value {
        case .null: true
        case let .plain(text): ["null", "Null", "NULL", "~"].contains(text)
        default: false
        }
    }
}

// MARK: - Building

extension YAMLNode {
    static func plain(_ text: String) -> YAMLNode { YAMLNode(line: 0, value: .plain(text)) }
    static func text(_ text: String) -> YAMLNode { YAMLNode(line: 0, value: .text(text)) }
    static func bool(_ flag: Bool) -> YAMLNode { .plain(flag ? "true" : "false") }
    static func sequence(_ items: [YAMLNode]) -> YAMLNode { YAMLNode(line: 0, value: .sequence(items)) }
    static func mapping(_ pairs: [(String, YAMLNode)]) -> YAMLNode {
        YAMLNode(line: 0, value: .mapping(pairs.map { Entry(key: $0.0, line: 0, value: $0.1) }))
    }
}

enum YAML {
    /// テキストを木へ読む。空のテキストは `.null`。形式エラーは行番号つきで投げる
    static func parse(_ text: String) throws(SettingsFileError) -> YAMLNode {
        var parser = Parser(lines: try Parser.split(text))
        return try parser.parseDocument()
    }

    /// 木をテキストへ書く。`header` は先頭に置くコメント行(`#` なし、複数行可)
    static func emit(_ node: YAMLNode, header: String? = nil) -> String {
        var lines = header.map { $0.split(separator: "\n", omittingEmptySubsequences: false).map { "# \($0)" } } ?? []
        switch node.value {
        case .mapping, .sequence:
            Emitter.emitBlock(node, indent: 0, into: &lines)
        case .null:
            break
        case .plain, .text:
            lines.append(Emitter.inlineValue(node))
        }
        return lines.joined(separator: "\n") + "\n"
    }
}

// MARK: - Emit

private enum Emitter {
    static func emitBlock(_ node: YAMLNode, indent: Int, into lines: inout [String]) {
        let pad = String(repeating: " ", count: indent)
        switch node.value {
        case let .mapping(entries):
            for entry in entries {
                let head = "\(pad)\(scalar(entry.key)):"
                if isBlock(entry.value) {
                    lines.append(head)
                    emitBlock(entry.value, indent: indent + 2, into: &lines)
                } else if entry.value.value == .null {
                    lines.append(head)
                } else {
                    lines.append("\(head) \(inlineValue(entry.value))")
                }
            }
        case let .sequence(items):
            for item in items {
                if isBlock(item) {
                    // 最初の行をハイフンの行に載せる(`- key: v`)
                    let start = lines.count
                    emitBlock(item, indent: indent + 2, into: &lines)
                    lines[start] = "\(pad)- " + String(lines[start].dropFirst(indent + 2))
                } else if item.value == .null {
                    lines.append("\(pad)-")
                } else {
                    lines.append("\(pad)- \(inlineValue(item))")
                }
            }
        default:
            lines.append(pad + inlineValue(node))
        }
    }

    /// 次の行以降に続くブロック(空でないマッピング・シーケンス)か
    private static func isBlock(_ node: YAMLNode) -> Bool {
        switch node.value {
        case let .mapping(entries): !entries.isEmpty
        case let .sequence(items): !items.isEmpty
        default: false
        }
    }

    /// 1行に収まる値(スカラー・空コレクション)
    static func inlineValue(_ node: YAMLNode) -> String {
        switch node.value {
        case let .plain(text): text
        case let .text(text): scalar(text)
        case .null: "null"
        case .mapping: "{}"
        case .sequence: "[]"
        }
    }

    static func scalar(_ text: String) -> String {
        isPlainSafe(text) ? text : quoted(text)
    }

    /// 引用符なしで書いても読み戻しで同じ文字列になる(他のYAMLパーサでも同様)条件。
    /// 型が変わる語(true・数値・null)や構文の記号を含むものは引用符で囲む
    private static func isPlainSafe(_ text: String) -> Bool {
        guard let first = text.first, let last = text.last else { return false }
        if first.isWhitespace || last.isWhitespace { return false }
        if "-?:,[]{}#&*!|>'\"%@`=<+.~0123456789".contains(first) { return false }
        if text.unicodeScalars.contains(where: isSpecial) { return false }
        if text.contains(": ") || text.contains(" #") || last == ":" { return false }
        return !["true", "false", "yes", "no", "on", "off", "y", "n", "null"].contains(text.lowercased())
    }

    /// そのままは書けない文字。YAMLの印字可能文字に含まれない制御文字(C0・DEL・C1)・U+FFFE・U+FFFFと、
    /// YAML 1.1のパーサ(PyYAMLなど)が改行として扱う文字(NEL・LS・PS)
    private static func isSpecial(_ scalar: Unicode.Scalar) -> Bool {
        switch scalar.value {
        case 0..<0x20, 0x7F...0x9F, 0x2028, 0x2029, 0xFFFE, 0xFFFF: true
        default: false
        }
    }

    private static func quoted(_ text: String) -> String {
        var result = "\""
        for scalar in text.unicodeScalars {
            switch scalar {
            case "\\": result += "\\\\"
            case "\"": result += "\\\""
            case "\n": result += "\\n"
            case "\t": result += "\\t"
            case "\r": result += "\\r"
            default:
                if isSpecial(scalar) {
                    let hex = String(scalar.value, radix: 16, uppercase: true)
                    result += "\\u" + String(repeating: "0", count: 4 - hex.count) + hex
                } else {
                    result.unicodeScalars.append(scalar)
                }
            }
        }
        return result + "\""
    }
}

// MARK: - Parse

/// コメント・空行を除いた1行。`indent` は先頭の空白の数、`content` はその後ろ(末尾の空白なし)
private struct Line {
    let number: Int
    let indent: Int
    let content: [Unicode.Scalar]
}

/// 行単位の再帰下降パーサ。`- key: v` の項目は、ハイフンの後ろを「キーの桁をインデントとする1行」として
/// 読み直すことで、通常のマッピングと同じ経路で扱う
private struct Parser {
    var lines: [Line]
    var position = 0

    init(lines: [Line]) {
        self.lines = lines
    }

    /// BOM・CRLF・タブインデント・コメント行・空行・先頭の `---` を処理して行に分ける
    static func split(_ text: String) throws(SettingsFileError) -> [Line] {
        var scalars = text.unicodeScalars
        if scalars.first == "\u{FEFF}" { scalars.removeFirst() }
        let normalized = String(scalars).replacingOccurrences(of: "\r\n", with: "\n")
        var result: [Line] = []
        for (offset, raw) in normalized.unicodeScalars.split(separator: "\n", omittingEmptySubsequences: false).enumerated() {
            var chars = Array(raw)
            while let last = chars.last, last == " " || last == "\t" { chars.removeLast() }
            let indent = chars.prefix { $0 == " " }.count
            guard indent < chars.count else { continue }
            let number = offset + 1
            if chars[indent] == "\t" {
                throw SettingsFileError(line: number, message: "インデントにタブは使えません(空白を使ってください)")
            }
            let content = Array(chars[indent...])
            if content[0] == "#" { continue }
            if result.isEmpty, indent == 0, content == Array("---".unicodeScalars) { continue }
            result.append(Line(number: number, indent: indent, content: content))
        }
        return result
    }

    mutating func parseDocument() throws(SettingsFileError) -> YAMLNode {
        guard let first = lines.first else { return YAMLNode(line: 1, value: .null) }
        let node = try parseBlock(indent: first.indent)
        if position < lines.count { throw Self.misaligned(lines[position]) }
        return node
    }

    private static func misaligned(_ line: Line) -> SettingsFileError {
        SettingsFileError(line: line.number, message: "インデントが合っていません")
    }

    private static func isSequenceItem(_ content: [Unicode.Scalar]) -> Bool {
        content.first == "-" && (content.count == 1 || content[1] == " ")
    }

    private mutating func parseBlock(indent: Int) throws(SettingsFileError) -> YAMLNode {
        if Self.isSequenceItem(lines[position].content) {
            return try parseSequence(indent: indent)
        }
        return try parseMapping(indent: indent)
    }

    private mutating func parseMapping(indent: Int) throws(SettingsFileError) -> YAMLNode {
        let firstLine = lines[position].number
        var entries: [YAMLNode.Entry] = []
        while position < lines.count {
            let line = lines[position]
            if line.indent < indent { break }
            if line.indent > indent { throw Self.misaligned(line) }
            if Self.isSequenceItem(line.content) {
                throw SettingsFileError(line: line.number, message: "ここに「- 」の項目は置けません")
            }
            guard let (key, rest) = try Self.splitKey(line.content, line: line.number) else {
                try Self.rejectReservedStart(line.content[0], line: line.number)
                throw SettingsFileError(line: line.number, message: "「キー: 値」の形式で書いてください")
            }
            if entries.contains(where: { $0.key == key }) {
                throw SettingsFileError(line: line.number, message: "キー「\(key)」が重複しています")
            }
            position += 1
            let value = try parseValue(rest: rest, line: line.number, parentIndent: indent, allowsSameIndentSequence: true)
            entries.append(YAMLNode.Entry(key: key, line: line.number, value: value))
        }
        return YAMLNode(line: firstLine, value: .mapping(entries))
    }

    private mutating func parseSequence(indent: Int) throws(SettingsFileError) -> YAMLNode {
        let firstLine = lines[position].number
        var items: [YAMLNode] = []
        while position < lines.count {
            let line = lines[position]
            if line.indent < indent { break }
            if line.indent > indent { throw Self.misaligned(line) }
            // 同じインデントのキーはシーケンスの終わり(`key:` の直下に同じ桁で `- a` を書く形)
            guard Self.isSequenceItem(line.content) else { break }
            let afterDash = line.content.dropFirst()
            let spaces = afterDash.prefix { $0 == " " }.count
            let rest = Array(afterDash.dropFirst(spaces))
            let childIndent = line.indent + 1 + spaces
            let isBlank = rest.isEmpty || rest[0] == "#"
            var startsBlock = false
            if !isBlank {
                startsBlock = Self.isSequenceItem(rest)
                if !startsBlock {
                    startsBlock = try Self.splitKey(rest, line: line.number) != nil
                }
            }
            if startsBlock {
                lines[position] = Line(number: line.number, indent: childIndent, content: rest)
                items.append(try parseBlock(indent: childIndent))
            } else {
                position += 1
                items.append(try parseValue(rest: rest, line: line.number, parentIndent: indent, allowsSameIndentSequence: false))
            }
        }
        return YAMLNode(line: firstLine, value: .sequence(items))
    }

    /// 値の部分。同じ行に値が無ければ、次の行以降のブロック(または空)になる
    private mutating func parseValue(
        rest: [Unicode.Scalar], line: Int, parentIndent: Int, allowsSameIndentSequence: Bool
    ) throws(SettingsFileError) -> YAMLNode {
        if let inline = try Self.parseInline(rest, line: line) { return inline }
        guard position < lines.count else { return YAMLNode(line: line, value: .null) }
        let next = lines[position]
        if next.indent > parentIndent {
            return try parseBlock(indent: next.indent)
        }
        if allowsSameIndentSequence, next.indent == parentIndent, Self.isSequenceItem(next.content) {
            return try parseSequence(indent: parentIndent)
        }
        return YAMLNode(line: line, value: .null)
    }

    // MARK: Scalars

    /// `キー: 値` の分割。区切りが無ければnil
    private static func splitKey(
        _ content: [Unicode.Scalar], line: Int
    ) throws(SettingsFileError) -> (key: String, rest: [Unicode.Scalar])? {
        guard let first = content.first else { return nil }
        if first == "\"" || first == "'" {
            let (key, end) = try parseQuoted(content, line: line)
            var index = end
            while index < content.count, content[index] == " " { index += 1 }
            guard index < content.count, content[index] == ":",
                  index + 1 == content.count || content[index + 1] == " " else { return nil }
            return (key, Array(content[(index + 1)...]))
        }
        for index in content.indices where content[index] == ":" && (index + 1 == content.count || content[index + 1] == " ") {
            let key = String(String.UnicodeScalarView(content[..<index])).trimmingCharacters(in: .whitespaces)
            if key.isEmpty { throw SettingsFileError(line: line, message: "キーが空です") }
            try rejectReservedStart(first, line: line)
            if first == "[" || first == "{" {
                throw SettingsFileError(line: line, message: "フロー形式のキーは未対応です")
            }
            return (key, Array(content[(index + 1)...]))
        }
        return nil
    }

    /// 同じ行の値。空(コメントのみ)ならnil
    private static func parseInline(_ rest: [Unicode.Scalar], line: Int) throws(SettingsFileError) -> YAMLNode? {
        guard let start = rest.firstIndex(where: { $0 != " " }), rest[start] != "#" else { return nil }
        let first = rest[start]
        if first == "\"" || first == "'" {
            let (text, end) = try parseQuoted(rest, from: start, line: line)
            let tail = rest[end...]
            let trimmed = tail.drop { $0 == " " }
            // 閉じ引用符の直後はコメントも空白を挟む必要がある
            guard trimmed.isEmpty || (trimmed.first == "#" && tail.first == " ") else {
                throw SettingsFileError(line: line, message: "引用符付きの値の後ろに余分な文字があります")
            }
            return YAMLNode(line: line, value: .text(text))
        }
        let body = stripComment(rest[start...])
        if first == "[" || first == "{" {
            switch String(String.UnicodeScalarView(body)).filter({ $0 != " " }) {
            case "[]": return YAMLNode(line: line, value: .sequence([]))
            case "{}": return YAMLNode(line: line, value: .mapping([]))
            default: throw SettingsFileError(line: line, message: "空でないフロー形式([…]・{…})は未対応です。ブロック形式で書いてください")
            }
        }
        try rejectReservedStart(first, line: line)
        let text = String(String.UnicodeScalarView(body))
        if text.contains(": ") || text.hasSuffix(":") {
            throw SettingsFileError(line: line, message: "値に「: 」を含めるときは引用符で囲んでください")
        }
        return YAMLNode(line: line, value: .plain(text))
    }

    /// 空白の直後の `#` からをコメントとして落とし、末尾の空白も落とす
    private static func stripComment(_ scalars: ArraySlice<Unicode.Scalar>) -> [Unicode.Scalar] {
        var end = scalars.endIndex
        for index in scalars.indices where scalars[index] == "#" && index > scalars.startIndex
            && (scalars[index - 1] == " " || scalars[index - 1] == "\t") {
            end = index
            break
        }
        var body = Array(scalars[..<end])
        while let last = body.last, last == " " || last == "\t" { body.removeLast() }
        return body
    }

    private static func rejectReservedStart(_ first: Unicode.Scalar, line: Int) throws(SettingsFileError) {
        let message: String
        switch first {
        case "|", ">": message = "ブロックスカラー(| >)は未対応です"
        case "&", "*": message = "アンカー・エイリアスは未対応です"
        case "!": message = "タグは未対応です"
        case "%": message = "ディレクティブは未対応です"
        case "?": message = "複合キー(?)は未対応です"
        case "@", "`": message = "「@」「`」で始まる値は予約されています。引用符で囲んでください"
        default: return
        }
        throw SettingsFileError(line: line, message: message)
    }

    /// 二重引用符内のエスケープ(YAML 1.2)。他のツール(PyYAMLは既定で非ASCIIを `\x`・`\u`・`\U` で書く)の出力も読めるよう全種を受け付ける
    private static let simpleEscapes: [Unicode.Scalar: Unicode.Scalar] = [
        "0": "\0", "a": "\u{07}", "b": "\u{08}", "t": "\t", "\t": "\t", "n": "\n", "v": "\u{0B}",
        "f": "\u{0C}", "r": "\r", "e": "\u{1B}", " ": " ", "\"": "\"", "/": "/", "\\": "\\",
        "N": "\u{85}", "_": "\u{A0}", "L": "\u{2028}", "P": "\u{2029}",
    ]
    private static let hexEscapeLengths: [Unicode.Scalar: Int] = ["x": 2, "u": 4, "U": 8]

    /// 引用符付きスカラー。`from` は開き引用符の位置、戻り値の `end` は閉じ引用符の次の位置
    private static func parseQuoted(
        _ scalars: [Unicode.Scalar], from start: Int = 0, line: Int
    ) throws(SettingsFileError) -> (text: String, end: Int) {
        let quote = scalars[start]
        var text = String.UnicodeScalarView()
        var index = start + 1
        while index < scalars.count {
            let scalar = scalars[index]
            if scalar == quote {
                if quote == "'", index + 1 < scalars.count, scalars[index + 1] == "'" {
                    text.append("'")
                    index += 2
                    continue
                }
                return (String(text), index + 1)
            }
            guard scalar == "\\", quote == "\"" else {
                text.append(scalar)
                index += 1
                continue
            }
            guard index + 1 < scalars.count else { break }
            let escape = scalars[index + 1]
            if let digitCount = hexEscapeLengths[escape] {
                let digits = String(String.UnicodeScalarView(scalars[(index + 2)...].prefix(digitCount)))
                guard digits.count == digitCount, let code = UInt32(digits, radix: 16), let decoded = Unicode.Scalar(code) else {
                    throw SettingsFileError(line: line, message: "エスケープ \\\(escape) の後ろは16進数\(digitCount)桁にしてください")
                }
                text.append(decoded)
                index += 2 + digitCount
                continue
            }
            guard let decoded = simpleEscapes[escape] else {
                throw SettingsFileError(line: line, message: "未対応のエスケープ「\\\(escape)」です")
            }
            text.append(decoded)
            index += 2
        }
        throw SettingsFileError(line: line, message: "引用符が閉じていません")
    }
}
