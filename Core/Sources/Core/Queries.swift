import Foundation

/// ユーザー定義クエリ。検索条件とチャンネルへのルーティングの単位。
/// 出口(メニューバー表示・macOS通知)の設定は所属チャンネル側が持つ。
public struct QueryConfig: Equatable, Identifiable, Sendable, Codable {
    public var id: UUID
    public var name: String
    /// GitHubの検索式(保存形式はこれに統一。フォームUIはこれを生成する)
    public var searchQuery: String
    /// 取得先ホスト(`GitHubHost.id`)。nil = github.com
    public var hostID: UUID?
    /// 所属チャンネル(`ChannelConfig.id`)。必須(Phase 17で未所属を廃止)
    public var channelID: UUID

    // 既存の保存データとの互換性を維持するため、保存キーは旧名(セクション→フィルタ→クエリと
    // 改名してきた)のままとし、コード上の名前のみを変えている
    private enum CodingKeys: String, CodingKey {
        case id, name, hostID, channelID
        case searchQuery = "query"
    }

    public init(
        id: UUID,
        name: String,
        searchQuery: String,
        hostID: UUID? = nil,
        channelID: UUID
    ) {
        self.id = id
        self.name = name
        self.searchQuery = searchQuery
        self.hostID = hostID
        self.channelID = channelID
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        self.init(
            id: try container.decode(UUID.self, forKey: .id),
            name: try container.decode(String.self, forKey: .name),
            searchQuery: try container.decode(String.self, forKey: .searchQuery),
            // hostID(Phase 9)導入以前の保存データにはキーがないため、github.com(nil)とする
            hostID: try container.decodeIfPresent(UUID.self, forKey: .hostID),
            // 旧・未所属(Phase 16はキーなし=導入以前 / null=未所属)は「通知なし」チャンネルへ移行。
            // 撤廃済みの旧キー(通知・バッジトグル、symbolName)は読み込まずに破棄する
            channelID: try container.decodeIfPresent(UUID.self, forKey: .channelID)
                ?? ChannelConfig.mutedChannel.id
        )
    }

    /// 全クエリをGraphQLの1リクエストにエイリアスで束ねるための上限
    public static let maxQueries = 10
}

extension Array where Element == QueryConfig {
    /// `source` チャンネル所属のクエリを `destination` チャンネルへ付け替える(チャンネル削除時の移動)。
    /// チャンネル内の表示順は保存順に従うため、移したクエリは元の相対順のまま
    /// 移動先チャンネルの末尾に並べる(移動先にクエリが存在しない場合は全体の末尾)
    public func reassigningChannel(from source: UUID, to destination: UUID) -> [QueryConfig] {
        let moved = filter { $0.channelID == source }.map { query in
            var query = query
            query.channelID = destination
            return query
        }
        guard !moved.isEmpty else { return self }
        var rest = filter { $0.channelID != source }
        let insertionIndex = rest.lastIndex { $0.channelID == destination }.map { $0 + 1 } ?? rest.endIndex
        rest.insert(contentsOf: moved, at: insertionIndex)
        return rest
    }
}

/// クエリ定義のUserDefaults永続化。
@MainActor
public final class QueryConfigStore {
    // 旧名Section時代の保存データとの互換性を維持するため、キーは据え置く
    private static let key = "sections.v1"
    private let defaults: UserDefaults

    public init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
    }

    public func load() -> [QueryConfig] {
        guard let data = defaults.data(forKey: Self.key),
              let queries = try? JSONDecoder().decode([QueryConfig].self, from: data) else {
            return Self.presets
        }
        return queries
    }

    public func save(_ queries: [QueryConfig]) {
        guard let data = try? JSONEncoder().encode(queries) else { return }
        defaults.set(data, forKey: Self.key)
    }

    /// 初回起動時のプリセット(従来の固定3クエリ相当)。
    /// idを固定し、呼び出しごとに同一インスタンスを返す(差分検出がid対応のため)。
    /// 不変の値のため、MainActorに隔離しない(設定ファイルのテストなど、純粋なコードから参照する)
    nonisolated public static let presets: [QueryConfig] = [
        QueryConfig(
            id: UUID(uuidString: "9DA9DE28-0000-4000-8000-000000000001")!,
            name: "レビュー依頼",
            searchQuery: "is:open is:pr review-requested:@me",
            channelID: ChannelConfig.defaultChannel.id
        ),
        QueryConfig(
            id: UUID(uuidString: "9DA9DE28-0000-4000-8000-000000000002")!,
            name: "自分のPR",
            searchQuery: "is:open is:pr author:@me",
            channelID: ChannelConfig.mutedChannel.id
        ),
        QueryConfig(
            id: UUID(uuidString: "9DA9DE28-0000-4000-8000-000000000003")!,
            name: "アサインissue",
            searchQuery: "is:open is:issue assignee:@me",
            channelID: ChannelConfig.mutedChannel.id
        ),
    ]
}
