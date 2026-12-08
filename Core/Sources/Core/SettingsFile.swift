import Foundation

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
/// 検証はすべてここ(ファイルという外部入力との境界)で行い、読んだ後の型は信頼できる
public enum SettingsFile {
    private static let version = 1

    // MARK: - Export

    /// `queries` のうち所属チャンネルが `channels` に無いものは書かない
    /// (アプリ上でも見えず、UIから直せないため)。ホスト一覧に無いホストを指すクエリは
    /// 取得先が分からず、github.comとして書くと意味が変わるため失敗させる
    public static func export(
        channels: [ChannelConfig], queries: [QueryConfig], hosts: [GitHubHost]
    ) throws(SettingsFileError) -> String {
        var channelNodes: [YAMLNode] = []
        for channel in channels {
            var queryNodes: [YAMLNode] = []
            for query in queries where query.channelID == channel.id {
                var fields: [(String, YAMLNode)] = [
                    ("id", .plain(query.id.uuidString)),
                    ("name", .text(query.name)),
                    ("query", .text(query.searchQuery)),
                ]
                if let hostID = query.hostID {
                    guard let host = hosts.first(where: { $0.id == hostID }) else {
                        throw SettingsFileError(line: nil, message: "クエリ「\(query.name)」のホストが見つかりません")
                    }
                    if host.hostname != GitHubHost.dotCom.hostname {
                        fields.append(("host", .text(host.hostname)))
                    }
                }
                queryNodes.append(.mapping(fields))
            }
            channelNodes.append(.mapping([
                ("id", .plain(channel.id.uuidString)),
                ("name", .text(channel.name)),
                ("symbol", .text(channel.symbolName)),
                ("showInMenuBar", .bool(channel.showsInMenuBar)),
                ("notify", .mapping([
                    ("newMatch", .bool(channel.notifyOnNewMatch)),
                    ("ciChange", .bool(channel.notifyOnCIChange)),
                    ("reviewDecision", .bool(channel.notifyOnReviewDecision)),
                    ("newComment", .bool(channel.notifyOnNewComment)),
                ])),
                ("queries", .sequence(queryNodes)),
            ]))
        }
        let root = YAMLNode.mapping([
            ("version", .plain(String(version))),
            ("channels", .sequence(channelNodes)),
        ])
        return YAML.emit(root, header: "Patrol チャンネル・クエリ設定")
    }

    // MARK: - Decode

    /// `hosts` は読み込み先の現在のホスト一覧。ファイルが参照する未登録ホストは
    /// 初出の順に1つずつ追加して返す
    public static func decode(_ text: String, hosts: [GitHubHost]) throws(SettingsFileError) -> ImportedSettings {
        let root = try YAML.parse(text)
        let top = try Fields(root, what: "ファイル全体", allowed: ["version", "channels"])

        let versionEntry = try top.required("version")
        guard case let .plain(versionText) = versionEntry.value.value, let fileVersion = Int(versionText) else {
            throw SettingsFileError(line: versionEntry.line, message: "「version」は整数で書いてください")
        }
        guard fileVersion == version else {
            throw SettingsFileError(line: versionEntry.line, message: "version \(fileVersion) には対応していません(対応: \(version))")
        }

        let channelsEntry = try top.required("channels")
        guard case let .sequence(channelNodes) = channelsEntry.value.value else {
            throw SettingsFileError(line: channelsEntry.line, message: "「channels」はリストで書いてください")
        }

        var channels: [ChannelConfig] = []
        var queries: [QueryConfig] = []
        var channelIDs = Set<UUID>()
        var queryIDs = Set<UUID>()
        var resolver = HostResolver(existing: hosts)
        for channelNode in channelNodes {
            let (channel, queryNodes) = try decodeChannel(channelNode, usedIDs: &channelIDs)
            channels.append(channel)
            for queryNode in queryNodes {
                queries.append(try decodeQuery(queryNode, channelID: channel.id, usedIDs: &queryIDs, resolver: &resolver))
            }
        }
        guard queries.count <= QueryConfig.maxQueries else {
            throw SettingsFileError(
                line: nil,
                message: "クエリは合計\(QueryConfig.maxQueries)件までです(ファイルには\(queries.count)件あります)"
            )
        }
        return ImportedSettings(
            channels: channels,
            queries: queries,
            hosts: hosts + resolver.added,
            addedHosts: resolver.added
        )
    }

    private static func decodeChannel(
        _ node: YAMLNode, usedIDs: inout Set<UUID>
    ) throws(SettingsFileError) -> (ChannelConfig, queries: [YAMLNode]) {
        let fields = try Fields(
            node, what: "チャンネル",
            allowed: ["id", "name", "symbol", "showInMenuBar", "notify", "queries"]
        )
        var channel = ChannelConfig(
            id: try fields.id(usedIDs: &usedIDs),
            name: try fields.requiredString("name")
        )
        if let symbol = try fields.optionalString("symbol") {
            channel.symbolName = symbol
        }
        channel.showsInMenuBar = try fields.bool("showInMenuBar") ?? true
        if let notifyEntry = fields.optional("notify") {
            let notify = try Fields(
                notifyEntry.value, what: "notify",
                allowed: ["newMatch", "ciChange", "reviewDecision", "newComment"]
            )
            channel.notifyOnNewMatch = try notify.bool("newMatch") ?? false
            channel.notifyOnCIChange = try notify.bool("ciChange") ?? false
            channel.notifyOnReviewDecision = try notify.bool("reviewDecision") ?? false
            channel.notifyOnNewComment = try notify.bool("newComment") ?? false
        }
        var queryNodes: [YAMLNode] = []
        if let queriesEntry = fields.optional("queries") {
            guard case let .sequence(nodes) = queriesEntry.value.value else {
                throw SettingsFileError(line: queriesEntry.line, message: "「queries」はリストで書いてください")
            }
            queryNodes = nodes
        }
        return (channel, queryNodes)
    }

    private static func decodeQuery(
        _ node: YAMLNode, channelID: UUID, usedIDs: inout Set<UUID>, resolver: inout HostResolver
    ) throws(SettingsFileError) -> QueryConfig {
        let fields = try Fields(node, what: "クエリ", allowed: ["id", "name", "query", "host"])
        var query = QueryConfig(
            id: try fields.id(usedIDs: &usedIDs),
            name: try fields.requiredString("name"),
            searchQuery: try fields.requiredString("query"),
            channelID: channelID
        )
        if let hostEntry = fields.optional("host") {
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
    mutating func resolve(_ rawHostname: String, line: Int) throws(SettingsFileError) -> UUID? {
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
/// 値が空(`key:` / `null` / `~`)のキーは、任意キーでは未指定、必須キーでは欠落として扱う
private struct Fields {
    let node: YAMLNode
    let what: String
    let entries: [YAMLNode.Entry]

    init(_ node: YAMLNode, what: String, allowed: [String]) throws(SettingsFileError) {
        guard case let .mapping(entries) = node.value else {
            throw SettingsFileError(line: node.line, message: "\(what)は「キー: 値」の組で書いてください")
        }
        for entry in entries where !allowed.contains(entry.key) {
            throw SettingsFileError(
                line: entry.line,
                message: "\(what)に未知のキー「\(entry.key)」があります(使えるキー: \(allowed.joined(separator: " ")))"
            )
        }
        self.node = node
        self.what = what
        self.entries = entries
    }

    func optional(_ key: String) -> YAMLNode.Entry? {
        entries.first { $0.key == key && !$0.value.isNull }
    }

    func required(_ key: String) throws(SettingsFileError) -> YAMLNode.Entry {
        if let entry = optional(key) { return entry }
        let line = entries.first { $0.key == key }?.line ?? node.line
        throw SettingsFileError(line: line, message: "\(what)に「\(key)」がありません")
    }

    func string(_ entry: YAMLNode.Entry) throws(SettingsFileError) -> String {
        switch entry.value.value {
        case let .plain(text), let .text(text): return text
        default: throw SettingsFileError(line: entry.line, message: "「\(entry.key)」は文字列で書いてください")
        }
    }

    func requiredString(_ key: String) throws(SettingsFileError) -> String {
        try nonEmpty(required(key))
    }

    func optionalString(_ key: String) throws(SettingsFileError) -> String? {
        guard let entry = optional(key) else { return nil }
        return try nonEmpty(entry)
    }

    /// 空白・改行だけの文字列は空として弾く。値そのものは加工せず返す
    private func nonEmpty(_ entry: YAMLNode.Entry) throws(SettingsFileError) -> String {
        let text = try string(entry)
        guard !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            throw SettingsFileError(line: entry.line, message: "「\(entry.key)」は空にできません")
        }
        return text
    }

    /// 引用符なしの `true` / `false`(大文字小文字は YAML 1.1 の表記ゆれまで)だけを真偽値とする
    func bool(_ key: String) throws(SettingsFileError) -> Bool? {
        guard let entry = optional(key) else { return nil }
        if case let .plain(text) = entry.value.value {
            if ["true", "True", "TRUE"].contains(text) { return true }
            if ["false", "False", "FALSE"].contains(text) { return false }
        }
        throw SettingsFileError(line: entry.line, message: "「\(key)」は true か false で書いてください")
    }

    /// 省略時は新しいUUID。ファイル内で重複するidは、別のチャンネル(クエリ)が履歴を取り合うため弾く
    func id(usedIDs: inout Set<UUID>) throws(SettingsFileError) -> UUID {
        guard let entry = optional("id") else { return UUID() }
        guard let id = UUID(uuidString: try string(entry)) else {
            throw SettingsFileError(line: entry.line, message: "「id」はUUIDの形式で書いてください")
        }
        guard usedIDs.insert(id).inserted else {
            throw SettingsFileError(line: entry.line, message: "id \(id.uuidString) が重複しています")
        }
        return id
    }
}
