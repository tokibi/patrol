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
    private static let selectedChannelKey = "selectedChannelID"

    @ObservationIgnored private let defaults: UserDefaults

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
    /// サイドバーで選択中のチャンネルid(表示スコープ)。起動間で保持される。
    /// 生の保存値なので削除済みチャンネルを指し得る。表示側は `effectiveSelectedChannelID` を使う
    public private(set) var selectedChannelID: UUID?

    /// チャンネル選択を更新して永続化する。存在しないid・nilはデフォルトチャンネルへ寄せる
    public func setSelectedChannel(_ id: UUID?) {
        let resolved: UUID = if let id, channels.contains(where: { $0.id == id }) {
            id
        } else {
            ChannelConfig.defaultChannel.id
        }
        selectedChannelID = resolved
        defaults.set(resolved.uuidString, forKey: Self.selectedChannelKey)
    }

    /// 表示スコープの実効チャンネルid。未選択・削除済み参照はデフォルトチャンネルに読み替える
    public var effectiveSelectedChannelID: UUID {
        if let id = selectedChannelID, channels.contains(where: { $0.id == id }) {
            return id
        }
        return ChannelConfig.defaultChannel.id
    }

    /// 指定チャンネル所属のフィルタ(保存順を保つ)
    public func filterConfigs(inChannel channelID: UUID) -> [SectionConfig] {
        configs.filter { $0.channelID == channelID }
    }

    /// 指定チャンネルにスコープしたアクティビティ。通知由来(チャンネルに属さない)は常に含める。
    /// nil帰属のPR/issue系(スナップショット導入前の旧データ)は出さない。nil指定はデフォルト扱い
    public func timelineEvents(inChannel channelID: UUID?) -> [TimelineEvent] {
        let resolved = channelID ?? ChannelConfig.defaultChannel.id
        return timelineEvents.filter { $0.kind == .notification || $0.channelID == resolved }
    }

    /// メニューバーに並べるセグメント(アイコン+件数)。
    /// channelIDはセグメントクリック→チャンネル選択の対応付けに使う
    public struct BadgeSegment: Equatable, Sendable {
        public let channelID: UUID
        public let symbolName: String
        public let count: Int

        public init(channelID: UUID, symbolName: String, count: Int) {
            self.channelID = channelID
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
            return BadgeSegment(channelID: channel.id, symbolName: channel.symbolName, count: uniqueItemIDs.count)
        }
    }

    /// CI通知がONのチャンネルに所属するフィルタ内にCI失敗PRがあるか(アイコンの警告表示に使う)
    public var hasCIFailure: Bool {
        guard let snapshot else { return false }
        let ciChannelIDs = Set(channels.filter(\.notifyOnCIChange).map(\.id))
        let watchedSectionIDs = Set(
            configs.filter { ciChannelIDs.contains($0.channelID) }.map(\.id)
        )
        return snapshot.sections.contains { section in
            watchedSectionIDs.contains(section.id)
                && section.items.contains { $0.pullRequest?.isCIFailing == true }
        }
    }

    public init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        if let raw = defaults.string(forKey: Self.selectedChannelKey) {
            selectedChannelID = UUID(uuidString: raw)
        }
    }
}
