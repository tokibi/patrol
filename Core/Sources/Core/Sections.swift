import Foundation

/// ユーザー定義セクション。表示・通知・バッジの単位。
public struct SectionConfig: Equatable, Identifiable, Sendable, Codable {
    public var id: UUID
    public var name: String
    /// セクションのアイコン(SF Symbol名)。一覧・ポップオーバー・メニューバーで使う
    public var symbolName: String
    /// GitHub検索クエリ(保存形式はこれに統一。フォームUIはこれを生成する)
    public var query: String
    /// 新しくセクションにマッチしたら通知
    public var notifyOnNewMatch: Bool
    /// セクション内PRのCI失敗・回復で通知
    public var notifyOnCIChange: Bool
    /// セクション内PRの承認・要修正で通知
    public var notifyOnReviewDecision: Bool
    /// メニューバーの件数に含める
    public var includeInBadge: Bool
    /// ポップオーバーの一覧に表示する(表示専用。ポーリング・通知・バッジには影響しない)
    public var isVisible: Bool
    /// 取得先ホスト(`GitHubHost.id`)。nil = github.com
    public var hostID: UUID?
    /// 所属チャンネル(`ChannelConfig.id`)。nil = 未所属(ポップオーバー表示専用)
    public var channelID: UUID?

    public static let defaultSymbolName = "tray.full"

    public init(
        id: UUID,
        name: String,
        symbolName: String = SectionConfig.defaultSymbolName,
        query: String,
        notifyOnNewMatch: Bool,
        notifyOnCIChange: Bool,
        notifyOnReviewDecision: Bool,
        includeInBadge: Bool,
        isVisible: Bool = true,
        hostID: UUID? = nil,
        channelID: UUID? = nil
    ) {
        self.id = id
        self.name = name
        self.symbolName = symbolName
        self.query = query
        self.notifyOnNewMatch = notifyOnNewMatch
        self.notifyOnCIChange = notifyOnCIChange
        self.notifyOnReviewDecision = notifyOnReviewDecision
        self.includeInBadge = includeInBadge
        self.isVisible = isVisible
        self.hostID = hostID
        self.channelID = channelID
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        self.init(
            id: try container.decode(UUID.self, forKey: .id),
            name: try container.decode(String.self, forKey: .name),
            // symbolName(Phase 6)/isVisible(Phase 7)導入以前の保存データはキーがないためデフォルト補完
            symbolName: try container.decodeIfPresent(String.self, forKey: .symbolName)
                ?? SectionConfig.defaultSymbolName,
            query: try container.decode(String.self, forKey: .query),
            notifyOnNewMatch: try container.decode(Bool.self, forKey: .notifyOnNewMatch),
            notifyOnCIChange: try container.decode(Bool.self, forKey: .notifyOnCIChange),
            notifyOnReviewDecision: try container.decode(Bool.self, forKey: .notifyOnReviewDecision),
            includeInBadge: try container.decode(Bool.self, forKey: .includeInBadge),
            isVisible: try container.decodeIfPresent(Bool.self, forKey: .isVisible) ?? true,
            // hostID(Phase 9)導入以前の保存データはキーがない → github.com(nil)
            hostID: try container.decodeIfPresent(UUID.self, forKey: .hostID),
            // channelID(Phase 16)導入以前の保存データはキーがない → 未所属(nil)
            channelID: try container.decodeIfPresent(UUID.self, forKey: .channelID)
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
            symbolName: "eye",
            query: "is:open is:pr review-requested:@me",
            notifyOnNewMatch: true,
            notifyOnCIChange: false,
            notifyOnReviewDecision: false,
            includeInBadge: true,
            channelID: ChannelConfig.defaultChannel.id
        ),
        SectionConfig(
            id: UUID(uuidString: "9DA9DE28-0000-4000-8000-000000000002")!,
            name: "自分のPR",
            symbolName: "paperplane",
            query: "is:open is:pr author:@me",
            notifyOnNewMatch: false,
            notifyOnCIChange: true,
            notifyOnReviewDecision: true,
            includeInBadge: false
        ),
        SectionConfig(
            id: UUID(uuidString: "9DA9DE28-0000-4000-8000-000000000003")!,
            name: "アサインissue",
            symbolName: "smallcircle.filled.circle",
            query: "is:open is:issue assignee:@me",
            notifyOnNewMatch: false,
            notifyOnCIChange: false,
            notifyOnReviewDecision: false,
            includeInBadge: false
        ),
    ]
}
