import Foundation
import Yams

/// 設定ファイルの読み書きの失敗。行に紐づく失敗は `line`(1始まり)を持つ
public struct SettingsFileError: Error, Equatable, Sendable, LocalizedError {
    public let line: Int?
    public let message: String

    public init(line: Int?, message: String) {
        self.line = line
        self.message = message
    }

    public var errorDescription: String? {
        line.map { "\($0)行目: \(message)" } ?? message
    }
}

/// 設定ファイルから読み込んだ内容。保存形式(`ChannelConfig`・`QueryConfig`・`GitHubHost`)のまま返す
public struct ImportedSettings: Equatable, Sendable {
    public let channels: [ChannelConfig]
    /// チャンネル順に平らにしたクエリ(保存形式)
    public let queries: [QueryConfig]
    /// 保存するホスト一覧(既存 + `addedHosts`)
    public let hosts: [GitHubHost]
    /// ファイルが参照していた未登録ホスト(確認表示用)
    public let addedHosts: [GitHubHost]
}

/// チャンネルとクエリのYAML設定ファイル(version 1)。
/// クエリは所属チャンネルの下に入れ子にするため、存在しないチャンネルを参照するクエリは書けない。
/// ホストはidでなくホスト名で参照し、読み込み先の端末のホスト一覧に対して解決する。
/// 読み書きはYamsに任せ、テキストとの間には `Yams.Node` だけを置く。
/// 検証はすべてここ(ファイルという外部入力との境界)で行い、読んだ後の型は信頼できる
public enum SettingsFile {
    private static let version = 1
    private static let header = "# Patrol チャンネル・クエリ設定\n"

    // MARK: - Keys

    private enum RootKey: String, CaseIterable { case version, channels }
    private enum ChannelKey: String, CaseIterable { case id, name, symbol, showInMenuBar, notify, queries }
    private enum NotifyKey: String, CaseIterable { case newMatch, ciChange, reviewDecision, newComment }
    private enum QueryKey: String, CaseIterable { case id, name, query, host }

    // MARK: - Export

    /// `queries` のうち所属チャンネルが `channels` に無いものは書かない
    /// (アプリ上でも見えず、UIから直せないため)。ホスト一覧に無いホストを指すクエリは
    /// 取得先が分からず、github.com として書くと意味が変わるため失敗させる
    public static func export(
        channels: [ChannelConfig], queries: [QueryConfig], hosts: [GitHubHost]
    ) throws(SettingsFileError) -> String {
        var channelNodes: [Node] = []
        for channel in channels {
            var queryNodes: [Node] = []
            for query in queries where query.channelID == channel.id {
                var fields: [(QueryKey, Node)] = [
                    (.id, text(query.id.uuidString)),
                    (.name, text(query.name)),
                    (.query, text(query.searchQuery)),
                ]
                if let hostID = query.hostID {
                    guard let host = hosts.first(where: { $0.id == hostID }) else {
                        throw SettingsFileError(line: nil, message: "クエリ「\(query.name)」のホストが見つかりません")
                    }
                    if host.hostname != GitHubHost.dotCom.hostname {
                        fields.append((.host, text(host.hostname)))
                    }
                }
                queryNodes.append(mapping(fields))
            }
            channelNodes.append(mapping([
                (ChannelKey.id, text(channel.id.uuidString)),
                (.name, text(channel.name)),
                (.symbol, text(channel.symbolName)),
                (.showInMenuBar, flag(channel.showsInMenuBar)),
                (.notify, mapping([
                    (NotifyKey.newMatch, flag(channel.notifyOnNewMatch)),
                    (.ciChange, flag(channel.notifyOnCIChange)),
                    (.reviewDecision, flag(channel.notifyOnReviewDecision)),
                    (.newComment, flag(channel.notifyOnNewComment)),
                ])),
                (.queries, Node(queryNodes)),
            ]))
        }
        let root = mapping([
            (RootKey.version, .scalar(version.represented())),
            (.channels, Node(channelNodes)),
        ])
        do {
            return try header + Yams.serialize(node: root, indent: 2, width: -1, allowUnicode: true)
        } catch {
            throw SettingsFileError(line: nil, message: "YAMLを書き出せません(\(error))")
        }
    }

    /// 文字列は `represented()` を通す。`true` や `123` のように別の型として読み戻される文字列は引用符付きで書かれる
    private static func text(_ value: String) -> Node { .scalar(value.represented()) }

    private static func flag(_ value: Bool) -> Node { .scalar(value.represented()) }

    private static func mapping<Key: RawRepresentable>(_ fields: [(Key, Node)]) -> Node where Key.RawValue == String {
        Node(fields.map { (Node($0.0.rawValue), $0.1) })
    }

    // MARK: - Decode

    /// `hosts` は読み込み先の現在のホスト一覧。ファイルが参照する未登録ホストは
    /// 初出の順に1つずつ追加して返す。型はYAMLの解決に従う
    /// (`yes` は真偽値、引用符付きの `"true"` は文字列)
    public static func decode(_ text: String, hosts: [GitHubHost]) throws(SettingsFileError) -> ImportedSettings {
        let top = try Fields<RootKey>(try compose(text), what: "ファイル全体")

        let versionEntry = try top.required(.version)
        guard let fileVersion = versionEntry.value.int else {
            throw SettingsFileError(line: versionEntry.line, message: "「version」は整数で書いてください")
        }
        guard fileVersion == version else {
            throw SettingsFileError(line: versionEntry.line, message: "version \(fileVersion) には対応していません(対応: \(version))")
        }

        let channelNodes = try top.sequence(top.required(.channels))

        var channels: [ChannelConfig] = []
        var queries: [QueryConfig] = []
        var channelIDs = Set<UUID>()
        var queryIDs = Set<UUID>()
        var resolver = HostResolver(existing: hosts)
        for channelNode in channelNodes {
            let (channel, queryNodes) = try decodeChannel(channelNode, usedIDs: &channelIDs)
            channels.append(channel)
            for queryNode in queryNodes {
                // エイリアスで膨らませたファイルを全部読まないよう、上限は読みながら確認する
                guard queries.count < QueryConfig.maxQueries else {
                    throw SettingsFileError(line: nil, message: "クエリは合計\(QueryConfig.maxQueries)件までです")
                }
                queries.append(try decodeQuery(queryNode, channelID: channel.id, usedIDs: &queryIDs, resolver: &resolver))
            }
        }
        return ImportedSettings(
            channels: channels,
            queries: queries,
            hosts: hosts + resolver.added,
            addedHosts: resolver.added
        )
    }

    private static func compose(_ text: String) throws(SettingsFileError) -> Node {
        let root: Node?
        do {
            root = try Yams.compose(yaml: text)
        } catch {
            throw readError(error)
        }
        guard let root else {
            throw SettingsFileError(line: nil, message: "ファイルが空です")
        }
        return root
    }

    /// 位置を持つYamsのエラーは行番号つきにする(`mark.line` は1始まり)
    private static func readError(_ error: any Error) -> SettingsFileError {
        switch error as? YamlError {
        case let .scanner(_, problem, mark, _), let .parser(_, problem, mark, _), let .composer(_, problem, mark, _):
            return SettingsFileError(line: mark.line, message: "YAMLとして読めません(\(problem))")
        case let .duplicatedKeysInMapping(duplicates, context):
            let keys = duplicates.map { "「\($0)」" }.joined()
            return SettingsFileError(line: context.mark.line, message: "キー\(keys)が重複しています")
        case let .reader(problem, _, _, _):
            return SettingsFileError(line: nil, message: "YAMLとして読めません(\(problem))")
        default:
            return SettingsFileError(line: nil, message: "YAMLとして読めません(\(error))")
        }
    }

    private static func decodeChannel(
        _ node: Node, usedIDs: inout Set<UUID>
    ) throws(SettingsFileError) -> (ChannelConfig, queries: [Node]) {
        let fields = try Fields<ChannelKey>(node, what: "チャンネル")
        var channel = ChannelConfig(
            id: try fields.uuid(.id, usedIDs: &usedIDs),
            name: try fields.requiredString(.name)
        )
        if let symbol = try fields.optionalString(.symbol) {
            channel.symbolName = symbol
        }
        channel.showsInMenuBar = try fields.bool(.showInMenuBar) ?? true
        if let notifyEntry = fields.optional(.notify) {
            let notify = try Fields<NotifyKey>(notifyEntry.value, what: "notify")
            channel.notifyOnNewMatch = try notify.bool(.newMatch) ?? false
            channel.notifyOnCIChange = try notify.bool(.ciChange) ?? false
            channel.notifyOnReviewDecision = try notify.bool(.reviewDecision) ?? false
            channel.notifyOnNewComment = try notify.bool(.newComment) ?? false
        }
        var queryNodes: [Node] = []
        if let queriesEntry = fields.optional(.queries) {
            queryNodes = try fields.sequence(queriesEntry)
        }
        return (channel, queryNodes)
    }

    private static func decodeQuery(
        _ node: Node, channelID: UUID, usedIDs: inout Set<UUID>, resolver: inout HostResolver
    ) throws(SettingsFileError) -> QueryConfig {
        let fields = try Fields<QueryKey>(node, what: "クエリ")
        var query = QueryConfig(
            id: try fields.uuid(.id, usedIDs: &usedIDs),
            name: try fields.requiredString(.name),
            searchQuery: try fields.requiredString(.query),
            channelID: channelID
        )
        if let hostEntry = fields.optional(.host) {
            query.hostID = try resolver.resolve(try fields.string(hostEntry), line: hostEntry.line)
        }
        return query
    }
}

// MARK: - Helpers

/// 未登録ホスト名を初出の順に1つずつ登録しながら、ホスト名を `QueryConfig.hostID` に解決する
private struct HostResolver {
    let existing: [GitHubHost]
    private(set) var added: [GitHubHost] = []

    init(existing: [GitHubHost]) {
        self.existing = existing
    }

    /// github.com は nil(= github.com)
    mutating func resolve(_ rawHostname: String, line: Int?) throws(SettingsFileError) -> UUID? {
        let hostname = rawHostname.lowercased()
        if hostname == GitHubHost.dotCom.hostname { return nil }
        guard GitHubHost.isValidHostname(hostname) else {
            throw SettingsFileError(line: line, message: "ホスト名「\(rawHostname)」は使えません(例: ghes.example.com)")
        }
        if let known = (existing + added).first(where: { $0.hostname == hostname }) {
            return known.id
        }
        let host = GitHubHost(id: UUID(), hostname: hostname)
        added.append(host)
        return host.id
    }
}

/// マッピング1つ分のキー検証と型付き読み出し。未知のキーはタイプミスを拾うためエラーにする。
/// 値が空(`key:` / `null` / `~`)のキーは、任意キーでは未指定、必須キーでは欠落として扱う。
/// 行番号はエントリではキーの行、値が別の型だった場合は値の行を指す
private struct Fields<Key: RawRepresentable & CaseIterable & Hashable> where Key.RawValue == String {
    struct Entry {
        let key: Key
        let line: Int?
        let value: Node
    }

    let what: String
    let line: Int?
    private let entries: [Key: Entry]

    init(_ node: Node, what: String) throws(SettingsFileError) {
        guard let mapping = node.mapping else {
            throw SettingsFileError(line: node.mark?.line, message: "\(what)は「キー: 値」の組で書いてください")
        }
        var entries: [Key: Entry] = [:]
        for (keyNode, value) in mapping {
            guard let key = keyNode.scalar.flatMap({ Key(rawValue: $0.string) }) else {
                let allowed = Key.allCases.map(\.rawValue).joined(separator: " ")
                throw SettingsFileError(
                    line: keyNode.mark?.line,
                    message: "\(what)に未知のキー「\(keyNode.scalar?.string ?? "?")」があります(使えるキー: \(allowed))"
                )
            }
            entries[key] = Entry(key: key, line: keyNode.mark?.line, value: value)
        }
        self.what = what
        self.line = node.mark?.line
        self.entries = entries
    }

    func optional(_ key: Key) -> Entry? {
        entries[key].flatMap { $0.value.null == nil ? $0 : nil }
    }

    func required(_ key: Key) throws(SettingsFileError) -> Entry {
        if let entry = optional(key) { return entry }
        throw SettingsFileError(line: entries[key]?.line ?? line, message: "\(what)に「\(key.rawValue)」がありません")
    }

    func sequence(_ entry: Entry) throws(SettingsFileError) -> [Node] {
        guard let sequence = entry.value.sequence else {
            throw SettingsFileError(line: entry.line, message: "「\(entry.key.rawValue)」はリストで書いてください")
        }
        return Array(sequence)
    }

    func string(_ entry: Entry) throws(SettingsFileError) -> String {
        guard let text = entry.value.scalar?.string else {
            throw SettingsFileError(line: entry.line, message: "「\(entry.key.rawValue)」は文字列で書いてください")
        }
        return text
    }

    func requiredString(_ key: Key) throws(SettingsFileError) -> String {
        try nonEmpty(required(key))
    }

    func optionalString(_ key: Key) throws(SettingsFileError) -> String? {
        guard let entry = optional(key) else { return nil }
        return try nonEmpty(entry)
    }

    /// 空白・改行だけの文字列は空として弾く。値そのものは加工せず返す
    private func nonEmpty(_ entry: Entry) throws(SettingsFileError) -> String {
        let text = try string(entry)
        guard !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            throw SettingsFileError(line: entry.line, message: "「\(entry.key.rawValue)」は空にできません")
        }
        return text
    }

    /// YAMLの真偽値(`true` / `yes` / `on` と `false` / `no` / `off`。大文字小文字は問わない)だけを受け付ける。
    /// 引用符付きは文字列なので弾く
    func bool(_ key: Key) throws(SettingsFileError) -> Bool? {
        guard let entry = optional(key) else { return nil }
        guard let value = entry.value.bool else {
            throw SettingsFileError(line: entry.line, message: "「\(key.rawValue)」は true か false で書いてください")
        }
        return value
    }

    /// 省略時は新しいUUID。ファイル内で重複するidは、別のチャンネル(クエリ)が履歴を取り合うため弾く
    func uuid(_ key: Key, usedIDs: inout Set<UUID>) throws(SettingsFileError) -> UUID {
        guard let entry = optional(key) else { return UUID() }
        guard let id = UUID(uuidString: try string(entry)) else {
            throw SettingsFileError(line: entry.line, message: "「\(key.rawValue)」はUUIDの形式で書いてください")
        }
        guard usedIDs.insert(id).inserted else {
            throw SettingsFileError(line: entry.line, message: "\(key.rawValue) \(id.uuidString) が重複しています")
        }
        return id
    }
}
