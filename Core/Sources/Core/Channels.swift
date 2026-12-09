import Foundation

/// メニューバー表示とmacOS通知の出口となる単位。
/// クエリにマッチしたアイテム・差分イベントは所属チャンネルへルーティングされる。
public struct ChannelConfig: Equatable, Identifiable, Sendable, Codable {
    public var id: UUID
    public var name: String
    /// メニューバーのセグメントに使うアイコン(SF Symbol名)
    public var symbolName: String
    /// メニューバーにセグメント(アイコン+件数)を表示する。オフ = 通知専用
    public var showsInMenuBar: Bool
    /// 新しくクエリにマッチしたら通知
    public var notifyOnNewMatch: Bool
    /// チェック失敗・回復で通知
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
            // notifyOnNewComment(Phase 18)導入以前の保存データにはキーがないため、OFF(既定値)とする。
            // キー欠落でデコード全体を失敗させると、チャンネル定義が丸ごと初期化されてしまう
            notifyOnNewComment: try container.decodeIfPresent(Bool.self, forKey: .notifyOnNewComment) ?? false
        )
    }

    /// 初回起動時にシードされる規定チャンネル。シード後は通常のチャンネルとして扱い、
    /// 削除した場合は復活しない(チャンネル0件も許容する。選択の読み替え先が存在しない場合の
    /// 番兵idとしても使う。AppState.effectiveSelectedChannelIDを参照)
    public static let defaultChannel = ChannelConfig(
        id: UUID(uuidString: "5C7A11E1-0000-4000-8000-000000000001")!,
        name: "デフォルト",
        showsInMenuBar: true,
        notifyOnNewMatch: true
    )

    /// 「通知なし」規定チャンネル。アプリ内で確認するのみで通知が不要なクエリの受け皿
    /// (旧「未所属」の移行先)。補完は初回シードの一度だけで、ユーザーが削除した場合は復活しない。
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

    /// 規定チャンネルの補完はどちらも一度だけ行う。デフォルトチャンネルは保存データが存在しない初回に、
    /// 「通知なし」チャンネルは初回シードフラグに基づいて末尾に追加する。以後はどちらも削除を尊重し、
    /// チャンネル0件・全チャンネル非表示も許容する(メニューバーでは、バッジ対象が存在しない場合の
    /// フォールバックアイコンが到達性を守る。MenuBarLabel.renderを参照)。
    public func load() -> [ChannelConfig] {
        var channels: [ChannelConfig] = []
        let stored = defaults.data(forKey: Self.key)
        if let stored, let decoded = try? JSONDecoder().decode([ChannelConfig].self, from: stored) {
            channels = decoded
        }
        if stored == nil {
            channels = [.defaultChannel]
        }
        if !defaults.bool(forKey: Self.mutedSeededKey) {
            if !channels.contains(where: { $0.id == ChannelConfig.mutedChannel.id }) {
                channels.append(.mutedChannel)
            }
            // シードを保存しないと次回のloadで失われる(フラグのみ立ち、補完もされない)ため、
            // この場で永続化する
            save(channels)
            defaults.set(true, forKey: Self.mutedSeededKey)
        }
        return channels
    }

    public func save(_ channels: [ChannelConfig]) {
        guard let data = try? JSONEncoder().encode(channels) else { return }
        defaults.set(data, forKey: Self.key)
    }
}
