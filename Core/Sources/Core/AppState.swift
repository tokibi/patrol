import Foundation
import Observation

public enum AppStatus: Equatable, Sendable {
    case settingUp
    case ok
    case networkError
    case authError(message: String)
    case rateLimited(until: Date?)
}

/// UI層が表示する唯一のアプリ状態。
@Observable @MainActor
public final class AppState {
    public var snapshot: Snapshot?
    public var lastUpdated: Date?
    public var status: AppStatus = .settingUp
    /// 現在のセクション定義。AppControllerが毎tick更新する(表示・バッジ計算に使う)
    public var configs: [SectionConfig] = []
    /// 現在のAPIホスト一覧。AppControllerが起動時・毎tick・設定変更時に更新する
    /// (サイドバーのホスト別グループ表示に使う。storeを直接読むと変更が観測されない)
    public var hosts: [GitHubHost] = []
    /// タイムラインのイベント履歴(新しい順)。AppControllerが起動時・毎tickに更新する
    public var timelineEvents: [TimelineEvent] = []

    /// メニューバーに並べるセグメント(アイコン+件数)
    public struct BadgeSegment: Equatable, Sendable {
        public let symbolName: String
        public let count: Int

        public init(symbolName: String, count: Int) {
            self.symbolName = symbolName
            self.count = count
        }
    }

    /// 「バッジに含める」がONのセクションを設定順に、それぞれの件数で並べる
    public var badgeSegments: [BadgeSegment] {
        guard let snapshot else { return [] }
        let countByID = Dictionary(
            snapshot.sections.map { ($0.id, $0.items.count) },
            uniquingKeysWith: { first, _ in first }
        )
        return configs
            .filter(\.includeInBadge)
            .map { BadgeSegment(symbolName: $0.symbolName, count: countByID[$0.id] ?? 0) }
    }

    /// CI通知がONのセクション内にCI失敗PRがあるか(アイコンの警告表示に使う)
    public var hasCIFailure: Bool {
        guard let snapshot else { return false }
        let ciIDs = Set(configs.filter(\.notifyOnCIChange).map(\.id))
        return snapshot.sections.contains { section in
            ciIDs.contains(section.id)
                && section.items.contains { $0.pullRequest?.isCIFailing == true }
        }
    }

    /// 通知ペイン・サイドバーの通知トグル用の未読数(全ホスト合算)。
    public var unreadNotificationCount: Int {
        snapshot?.notifications.count ?? 0
    }

    /// メニューバーに出す未読通知数。「メニューバーの通知件数に含める」がONのホストの通知だけを
    /// 合算する。ONのホストが1つもなければnil(ベルアイコンごと非表示)
    public var menuBarNotificationCount: Int? {
        let includedHostIDs = Set(hosts.filter(\.includeInBadge).map(\.id))
        guard !includedHostIDs.isEmpty else { return nil }
        return snapshot?.notifications.count { includedHostIDs.contains($0.hostID) } ?? 0
    }

    public init() {}
}
