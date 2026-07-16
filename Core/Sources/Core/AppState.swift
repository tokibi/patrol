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

    /// メニューバーのバッジ件数 = 「バッジに含める」がONのセクションのアイテム合計
    public var badgeCount: Int {
        guard let snapshot else { return 0 }
        let badgedIDs = Set(configs.filter(\.includeInBadge).map(\.id))
        return snapshot.sections
            .filter { badgedIDs.contains($0.id) }
            .reduce(0) { $0 + $1.items.count }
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

    public var unreadNotificationCount: Int {
        snapshot?.notifications.count ?? 0
    }

    public init() {}
}
