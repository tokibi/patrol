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

    /// メニューバーのバッジ件数 = レビュー依頼数 + 未読通知数
    public var badgeCount: Int {
        guard let snapshot else { return 0 }
        return snapshot.reviewRequested.count + snapshot.notifications.count
    }

    /// 自分のPRにCI失敗があるか(アイコンの警告表示に使う)
    public var hasCIFailure: Bool {
        snapshot?.myPRs.contains(where: \.isCIFailing) ?? false
    }

    public init() {}
}
