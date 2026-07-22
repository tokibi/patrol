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
    /// 現在のチャンネル定義。AppControllerが起動時・毎tick・設定変更時に更新する
    /// (メニューバーのセグメントと通知のルーティングに使う)
    public var channels: [ChannelConfig] = []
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

    /// メニューバー表示がONのチャンネルを並び順に、それぞれの件数で並べる。
    /// 件数は所属フィルタ横断のユニークなアイテム数(複数フィルタの同一アイテムは1件)
    public var badgeSegments: [BadgeSegment] {
        guard let snapshot else { return [] }
        let itemsBySectionID = Dictionary(
            snapshot.sections.map { ($0.id, $0.items) },
            uniquingKeysWith: { first, _ in first }
        )
        return channels.filter(\.showsInMenuBar).map { channel in
            let memberSectionIDs = configs.filter { $0.channelID == channel.id }.map(\.id)
            let uniqueItemIDs = Set(memberSectionIDs.flatMap { itemsBySectionID[$0] ?? [] }.map(\.id))
            return BadgeSegment(symbolName: channel.symbolName, count: uniqueItemIDs.count)
        }
    }

    /// CI通知がONのチャンネルに所属するフィルタ内にCI失敗PRがあるか(アイコンの警告表示に使う)
    public var hasCIFailure: Bool {
        guard let snapshot else { return false }
        let ciChannelIDs = Set(channels.filter(\.notifyOnCIChange).map(\.id))
        let watchedSectionIDs = Set(
            configs.filter { config in
                guard let channelID = config.channelID else { return false }
                return ciChannelIDs.contains(channelID)
            }.map(\.id)
        )
        return snapshot.sections.contains { section in
            watchedSectionIDs.contains(section.id)
                && section.items.contains { $0.pullRequest?.isCIFailing == true }
        }
    }

    public init() {}
}
