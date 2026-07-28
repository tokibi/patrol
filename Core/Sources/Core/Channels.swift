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
    /// 新しいコメント(会話・レビュー提出)で通知
    public var notifyOnNewComment: Bool

    public static let defaultSymbolName = "tray.full"

    public init(
        id: UUID,
        name: String,
        symbolName: String = ChannelConfig.defaultSymbolName,
        showsInMenuBar: Bool = true,
        notifyOnNewMatch: Bool = false,
        notifyOnCIChange: Bool = false,
        notifyOnReviewDecision: Bool = false,
        notifyOnNewComment: Bool = false
    ) {
        self.id = id
        self.name = name
        self.symbolName = symbolName
        self.showsInMenuBar = showsInMenuBar
        self.notifyOnNewMatch = notifyOnNewMatch
        self.notifyOnCIChange = notifyOnCIChange
        self.notifyOnReviewDecision = notifyOnReviewDecision
        self.notifyOnNewComment = notifyOnNewComment
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        self.init(
            id: try container.decode(UUID.self, forKey: .id),
            name: try container.decode(String.self, forKey: .name),
            symbolName: try container.decode(String.self, forKey: .symbolName),
            showsInMenuBar: try container.decode(Bool.self, forKey: .showsInMenuBar),
            notifyOnNewMatch: try container.decode(Bool.self, forKey: .notifyOnNewMatch),
            notifyOnCIChange: try container.decode(Bool.self, forKey: .notifyOnCIChange),
            notifyOnReviewDecision: try container.decode(Bool.self, forKey: .notifyOnReviewDecision),
            // notifyOnNewComment(Phase 18)導入以前の保存データはキーがない → OFF(既定値)。
            // キー欠落でデコード全体を失敗させるとチャンネル定義が丸ごと初期化されてしまう
            notifyOnNewComment: try container.decodeIfPresent(Bool.self, forKey: .notifyOnNewComment) ?? false
        )
    }

    /// 削除できないデフォルトチャンネル。「チャンネルは常に1つ以上」の不変条件を担う
    public static let defaultChannel = ChannelConfig(
        id: UUID(uuidString: "5C7A11E1-0000-4000-8000-000000000001")!,
        name: "デフォルト",
        showsInMenuBar: true,
        notifyOnNewMatch: true
    )

    /// 「通知なし」規定チャンネル。アプリ内で見るだけで通知は要らないフィルタの受け皿
    /// (旧「未所属」の移行先)。デフォルトチャンネルと違い普通のチャンネルとして扱う:
    /// 補完は初回シードの一度だけで、ユーザーが削除したら復活しない。
    public static let mutedChannel = ChannelConfig(
        id: UUID(uuidString: "5C7A11E1-0000-4000-8000-000000000002")!,
        name: "通知なし",
        symbolName: "bell.slash",
        showsInMenuBar: false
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

    /// 「通知なし」チャンネルをシード済みか。一度だけ補完し、以後は削除を尊重する
    private static let mutedSeededKey = "channels.v1.mutedSeeded"

    /// 不変条件を正規化で保証する: デフォルトチャンネルが無ければ先頭に補完し、
    /// メニューバー表示がオンのチャンネルが1つも無ければデフォルトチャンネルをオンに直す。
    /// 「通知なし」チャンネルは一度だけ末尾にシードする(削除可能なので毎回は補完しない)。
    public func load() -> [ChannelConfig] {
        var channels: [ChannelConfig] = []
        if let data = defaults.data(forKey: Self.key),
           let decoded = try? JSONDecoder().decode([ChannelConfig].self, from: data) {
            channels = decoded
        }
        if !channels.contains(where: { $0.id == ChannelConfig.defaultChannel.id }) {
            channels.insert(.defaultChannel, at: 0)
        }
        if !defaults.bool(forKey: Self.mutedSeededKey) {
            if !channels.contains(where: { $0.id == ChannelConfig.mutedChannel.id }) {
                channels.append(.mutedChannel)
            }
            // シードは保存しないと次回loadで消える(フラグだけ立って補完もされない)ため、
            // この場で永続化する
            save(channels)
            defaults.set(true, forKey: Self.mutedSeededKey)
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
