import Foundation
import Yams

/// 設定ファイルの読み書きで発生したエラー。特定の行に起因するエラーは、`line` に行番号(1始まり)を保持する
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
    /// チャンネル順に平坦化したクエリ(保存形式)
    public let queries: [QueryConfig]
    /// 保存するホスト一覧(既存 + `addedHosts`)
    public let hosts: [GitHubHost]
    /// ファイルで参照されている未登録のホスト(確認ダイアログでの表示用)
    public let addedHosts: [GitHubHost]
}

/// チャンネルとクエリのYAML設定ファイル(version 1)。
/// クエリを所属チャンネルの下に入れ子にするため、存在しないチャンネルを参照するクエリは記述できない。
/// ホストはidではなくホスト名で参照し、読み込み先の端末のホスト一覧に照らして解決する。
/// YAMLの解析と生成はYamsが担い、テキストとドメイン型の間の中間表現は `Yams.Node` のみとする。
/// 検証はすべてここ(ファイルという外部入力との境界)で行うため、読み込み後の型は信頼できる
public enum SettingsFile {
    private static let version = 1
    private static let header = "# Patrol チャンネル・クエリ設定\n"

    // MARK: - Keys

    private enum RootKey: String, CaseIterable { case version, channels }
    private enum ChannelKey: String, CaseIterable { case id, name, symbol, showInMenuBar, notify, queries }
    private enum NotifyKey: String, CaseIterable { case newMatch, ciChange, reviewDecision, newComment }
    private enum QueryKey: String, CaseIterable { case id, name, query, host }

    // MARK: - Export

    /// `queries` のうち、所属チャンネルが `channels` に存在しないものは書き出さない
    /// (アプリ上に表示されず、UIから修正できないため)。ホスト一覧に存在しないホストを参照するクエリは、
    /// 取得先を特定できず、github.com として書き出すと意味が変わってしまうため、エラーにする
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
                        throw SettingsFileError(line: nil, message: "クエリ「\(query.name)」の取得先ホストが、ホスト一覧に登録されていません")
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
            throw SettingsFileError(line: nil, message: "YAMLの生成に失敗しました(\(error))")
        }
    }

    /// 文字列を `represented()` に通し、`true` や `123` のように別の型として読み戻される文字列を引用符で囲んで書き出す
    private static func text(_ value: String) -> Node { .scalar(value.represented()) }

    private static func flag(_ value: Bool) -> Node { .scalar(value.represented()) }

    private static func mapping<Key: RawRepresentable>(_ fields: [(Key, Node)]) -> Node where Key.RawValue == String {
        Node(fields.map { (Node($0.0.rawValue), $0.1) })
    }

    // MARK: - Decode

    /// `hosts` は読み込み先の現在のホスト一覧で、ファイルで参照されている未登録のホストは
    /// 初出の順に1つずつ追加して返す。値の型はYAMLの型解決に従う
    /// (`yes` は真偽値、引用符付きの `"true"` は文字列)
    public static func decode(_ text: String, hosts: [GitHubHost]) throws(SettingsFileError) -> ImportedSettings {
        let top = try Fields<RootKey>(try compose(text), what: "ファイルの最上位")

        let versionEntry = try top.required(.version)
        guard let fileVersion = versionEntry.value.int else {
            throw SettingsFileError(line: versionEntry.line, message: "「version」には整数を指定してください")
        }
        guard fileVersion == version else {
            throw SettingsFileError(line: versionEntry.line, message: "version \(fileVersion) には対応していません(対応しているバージョン: \(version))")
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
                // エイリアスで肥大化させたファイルをすべて読み込まないよう、上限は読み込みながら確認する
                guard queries.count < QueryConfig.maxQueries else {
                    throw SettingsFileError(line: nil, message: "クエリは合計\(QueryConfig.maxQueries)件まで登録できます")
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

    /// 位置情報を持つYamsのエラーは、行番号付きのエラーに変換する(`mark.line` は1始まり)
    private static func readError(_ error: any Error) -> SettingsFileError {
        switch error as? YamlError {
        case let .scanner(_, problem, mark, _), let .parser(_, problem, mark, _), let .composer(_, problem, mark, _):
            return SettingsFileError(line: mark.line, message: "YAMLとして解析できません(\(problem))")
        case let .duplicatedKeysInMapping(duplicates, context):
            let keys = duplicates.map { "「\($0)」" }.joined()
            return SettingsFileError(line: context.mark.line, message: "キー\(keys)が重複しています")
        case let .reader(problem, _, _, _):
            return SettingsFileError(line: nil, message: "YAMLとして解析できません(\(problem))")
        default:
            return SettingsFileError(line: nil, message: "YAMLとして解析できません(\(error))")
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

/// 未登録のホスト名を初出の順に1つずつ登録しながら、ホスト名を `QueryConfig.hostID` に解決する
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
            throw SettingsFileError(line: line, message: "ホスト名「\(rawHostname)」は無効です(例: ghes.example.com)")
        }
        if let known = (existing + added).first(where: { $0.hostname == hostname }) {
            return known.id
        }
        let host = GitHubHost(id: UUID(), hostname: hostname)
        added.append(host)
        return host.id
    }
}

/// マッピング1つ分のキーを検証し、型付きで値を読み出す。タイプミスを検出するため、不明なキーはエラーにする。
/// 値が空(`key:` / `null` / `~`)のキーは、任意キーでは未指定、必須キーでは欠落として扱う。
/// エラーの行番号は、エントリについてはキーの行、値の型が異なる場合は値の行を指す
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
            throw SettingsFileError(line: node.mark?.line, message: "\(what)は「キー: 値」の形式で記述してください")
        }
        var entries: [Key: Entry] = [:]
        for (keyNode, value) in mapping {
            guard let key = keyNode.scalar.flatMap({ Key(rawValue: $0.string) }) else {
                let allowed = Key.allCases.map(\.rawValue).joined(separator: " ")
                throw SettingsFileError(
                    line: keyNode.mark?.line,
                    message: "\(what)に不明なキー「\(keyNode.scalar?.string ?? "?")」があります(使用できるキー: \(allowed))"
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
        throw SettingsFileError(line: entries[key]?.line ?? line, message: "\(what)に必須のキー「\(key.rawValue)」がありません")
    }

    func sequence(_ entry: Entry) throws(SettingsFileError) -> [Node] {
        guard let sequence = entry.value.sequence else {
            throw SettingsFileError(line: entry.line, message: "「\(entry.key.rawValue)」にはリストを指定してください")
        }
        return Array(sequence)
    }

    func string(_ entry: Entry) throws(SettingsFileError) -> String {
        guard let text = entry.value.scalar?.string else {
            throw SettingsFileError(line: entry.line, message: "「\(entry.key.rawValue)」には文字列を指定してください")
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

    /// 空白や改行のみの文字列は空とみなして拒否する。値そのものは加工せずに返す
    private func nonEmpty(_ entry: Entry) throws(SettingsFileError) -> String {
        let text = try string(entry)
        guard !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            throw SettingsFileError(line: entry.line, message: "「\(entry.key.rawValue)」は空にできません")
        }
        return text
    }

    /// YAMLの真偽値(`true` / `yes` / `on` と `false` / `no` / `off`。大文字小文字は問わない)のみを受け付ける。
    /// 引用符付きの値は文字列として解釈されるため拒否する
    func bool(_ key: Key) throws(SettingsFileError) -> Bool? {
        guard let entry = optional(key) else { return nil }
        guard let value = entry.value.bool else {
            throw SettingsFileError(line: entry.line, message: "「\(key.rawValue)」には true または false を指定してください")
        }
        return value
    }

    /// 省略時は新しいUUIDを割り当てる。ファイル内で重複するidは、別々のチャンネル(クエリ)が
    /// 同じ履歴に関連付けられてしまうため拒否する
    func uuid(_ key: Key, usedIDs: inout Set<UUID>) throws(SettingsFileError) -> UUID {
        guard let entry = optional(key) else { return UUID() }
        guard let id = UUID(uuidString: try string(entry)) else {
            throw SettingsFileError(line: entry.line, message: "「\(key.rawValue)」にはUUID形式の値を指定してください")
        }
        guard usedIDs.insert(id).inserted else {
            throw SettingsFileError(line: entry.line, message: "\(key.rawValue)「\(id.uuidString)」が重複しています")
        }
        return id
    }
}
