import Foundation

/// メニューバー表示とmacOS通知の出口となる単位。
/// フィルタにマッチしたアイテム・差分イベントは所属チャンネルへルーティングされる。
public struct ChannelConfig: Equatable, Identifiable, Sendable, Codable {
    public var id: UUID
    public var name: String
    /// メニューバーのセグメントに使うアイコン(SF Symbol名)
    public var symbolName: String
    /// メニューバーにセグメント(アイコン+件数)を出す。オフ = 通知専用
    public var showsInMenuBar: Bool
    /// 新しくフィルタにマッチしたら通知
    public var notifyOnNewMatch: Bool
    /// CI失敗・回復で通知
    public var notifyOnCIChange: Bool
    /// 承認・要修正で通知
    public var notifyOnReviewDecision: Bool

    public static let defaultSymbolName = "tray.full"

    public init(
        id: UUID,
        name: String,
        symbolName: String = ChannelConfig.defaultSymbolName,
        showsInMenuBar: Bool = true,
        notifyOnNewMatch: Bool = false,
        notifyOnCIChange: Bool = false,
        notifyOnReviewDecision: Bool = false
    ) {
        self.id = id
        self.name = name
        self.symbolName = symbolName
        self.showsInMenuBar = showsInMenuBar
        self.notifyOnNewMatch = notifyOnNewMatch
        self.notifyOnCIChange = notifyOnCIChange
        self.notifyOnReviewDecision = notifyOnReviewDecision
    }

    /// 削除できないデフォルトチャンネル。「チャンネルは常に1つ以上」の不変条件を担う
    public static let defaultChannel = ChannelConfig(
        id: UUID(uuidString: "5C7A11E1-0000-4000-8000-000000000001")!,
        name: "デフォルト",
        showsInMenuBar: true,
        notifyOnNewMatch: true
    )
}

/// チャンネル定義のUserDefaults永続化。並び順はメニューバーのセグメント順。
@MainActor
public final class ChannelConfigStore {
    private static let key = "channels.v1"
    private let defaults: UserDefaults

    public init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
    }

    /// 不変条件を正規化で保証する: デフォルトチャンネルが無ければ先頭に補完し、
    /// メニューバー表示がオンのチャンネルが1つも無ければデフォルトチャンネルをオンに直す。
    public func load() -> [ChannelConfig] {
        var channels: [ChannelConfig] = []
        if let data = defaults.data(forKey: Self.key),
           let decoded = try? JSONDecoder().decode([ChannelConfig].self, from: data) {
            channels = decoded
        }
        if !channels.contains(where: { $0.id == ChannelConfig.defaultChannel.id }) {
            channels.insert(.defaultChannel, at: 0)
        }
        if !channels.contains(where: \.showsInMenuBar),
           let index = channels.firstIndex(where: { $0.id == ChannelConfig.defaultChannel.id }) {
            channels[index].showsInMenuBar = true
        }
        return channels
    }

    public func save(_ channels: [ChannelConfig]) {
        guard let data = try? JSONEncoder().encode(channels) else { return }
        defaults.set(data, forKey: Self.key)
    }
}
