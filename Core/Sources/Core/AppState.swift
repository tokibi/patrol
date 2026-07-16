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

    /// レビュー依頼数(メニューバーのセクション別表示に使う)
    public var reviewRequestedCount: Int {
        snapshot?.reviewRequested.count ?? 0
    }

    /// 未読通知数(メニューバーのセクション別表示に使う)
    public var unreadNotificationCount: Int {
        snapshot?.notifications.count ?? 0
    }

    /// 自分のPRにCI失敗があるか(アイコンの警告表示に使う)
    public var hasCIFailure: Bool {
        snapshot?.myPRs.contains(where: \.isCIFailing) ?? false
    }

    public init() {}
}
