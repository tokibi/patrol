import Foundation

/// ユーザー定義セクション。表示とチャンネルへのルーティングの単位。
/// 出口(メニューバー表示・macOS通知)の設定は所属チャンネル側が持つ。
public struct SectionConfig: Equatable, Identifiable, Sendable, Codable {
    public var id: UUID
    public var name: String
    /// GitHub検索クエリ(保存形式はこれに統一。フォームUIはこれを生成する)
    public var query: String
    /// ポップオーバーの一覧に表示する(表示専用。ポーリング・ルーティングには影響しない)
    public var isVisible: Bool
    /// 取得先ホスト(`GitHubHost.id`)。nil = github.com
    public var hostID: UUID?
    /// 所属チャンネル(`ChannelConfig.id`)。必須(Phase 17で未所属を廃止)
    public var channelID: UUID

    public init(
        id: UUID,
        name: String,
        query: String,
        isVisible: Bool = true,
        hostID: UUID? = nil,
        channelID: UUID
    ) {
        self.id = id
        self.name = name
        self.query = query
        self.isVisible = isVisible
        self.hostID = hostID
        self.channelID = channelID
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        self.init(
            id: try container.decode(UUID.self, forKey: .id),
            name: try container.decode(String.self, forKey: .name),
            query: try container.decode(String.self, forKey: .query),
            // isVisible(Phase 7)導入以前の保存データはキーがないためデフォルト補完
            isVisible: try container.decodeIfPresent(Bool.self, forKey: .isVisible) ?? true,
            // hostID(Phase 9)導入以前の保存データはキーがない → github.com(nil)
            hostID: try container.decodeIfPresent(UUID.self, forKey: .hostID),
            // 旧・未所属(Phase 16はキーなし=導入以前 / null=未所属)は「通知なし」チャンネルへ移行。
            // 撤廃済みの旧キー(通知・バッジトグル、symbolName)は読まずに捨てる
            channelID: try container.decodeIfPresent(UUID.self, forKey: .channelID)
                ?? ChannelConfig.mutedChannel.id
        )
    }

    /// 全セクションをGraphQL 1クエリにエイリアスで束ねるための上限
    public static let maxSections = 10
}

/// セクション定義のUserDefaults永続化。
@MainActor
public final class SectionConfigStore {
    private static let key = "sections.v1"
    private let defaults: UserDefaults

    public init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
    }

    public func load() -> [SectionConfig] {
        guard let data = defaults.data(forKey: Self.key),
              let sections = try? JSONDecoder().decode([SectionConfig].self, from: data) else {
            return Self.presets
        }
        return sections
    }

    public func save(_ sections: [SectionConfig]) {
        guard let data = try? JSONEncoder().encode(sections) else { return }
        defaults.set(data, forKey: Self.key)
    }

    /// 初回起動時のプリセット(従来の固定3セクション相当)。
    /// idを固定し、呼び出しごとに同一インスタンスを返す(差分検出がid対応のため)。
    public static let presets: [SectionConfig] = [
        SectionConfig(
            id: UUID(uuidString: "9DA9DE28-0000-4000-8000-000000000001")!,
            name: "レビュー依頼",
            query: "is:open is:pr review-requested:@me",
            channelID: ChannelConfig.defaultChannel.id
        ),
        SectionConfig(
            id: UUID(uuidString: "9DA9DE28-0000-4000-8000-000000000002")!,
            name: "自分のPR",
            query: "is:open is:pr author:@me",
            channelID: ChannelConfig.mutedChannel.id
        ),
        SectionConfig(
            id: UUID(uuidString: "9DA9DE28-0000-4000-8000-000000000003")!,
            name: "アサインissue",
            query: "is:open is:issue assignee:@me",
            channelID: ChannelConfig.mutedChannel.id
        ),
    ]
}
