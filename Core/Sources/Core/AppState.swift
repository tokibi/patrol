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
    private static let collapsedQueryIDsKey = "collapsedSections"

    @ObservationIgnored private let defaults: UserDefaults
    private var collapsedQueryIDs: Set<UUID> = []

    public var snapshot: Snapshot?
    public var lastUpdated: Date?
    public var status: AppStatus = .settingUp
    /// 現在のクエリ定義。AppControllerが毎tick更新する(表示・バッジ計算に使う)
    public var configs: [QueryConfig] = []
    /// 現在のチャンネル定義。AppControllerが起動時・毎tick・設定変更時に更新する
    /// (メニューバーのセグメントと通知のルーティングに使う)
    public var channels: [ChannelConfig] = []
    /// 現在のAPIホスト一覧。AppControllerが起動時・毎tick・設定変更時に更新する
    /// (サイドバーのホスト別グループ表示に使う。storeから直接読み込むと変更が観測されない)
    public var hosts: [GitHubHost] = []
    /// タイムラインのイベント履歴(新しい順)。AppControllerが起動時・毎tickに更新する
    public var timelineEvents: [TimelineEvent] = []
    /// サイドバーで選択中のチャンネルid(表示スコープ)。起動間で保持される。
    /// 生の保存値であり削除済みチャンネルを指し得るため、表示側は `effectiveSelectedChannelID` を使う
    public private(set) var selectedChannelID: UUID?

    /// チャンネル選択を更新して永続化する。存在しないid・nilは先頭のチャンネルに置き換える
    /// (チャンネルが1つも存在しない場合は未選択に戻す)
    public func setSelectedChannel(_ id: UUID?) {
        let resolved: UUID? = if let id, channels.contains(where: { $0.id == id }) {
            id
        } else {
            channels.first?.id
        }
        selectedChannelID = resolved
        defaults.set(resolved?.uuidString, forKey: Self.selectedChannelKey)
    }

    /// 表示スコープの実効チャンネルid。未選択・削除済み参照は先頭のチャンネルに読み替える。
    /// チャンネルが1つも存在しない場合は、どのチャンネルとも一致しない番兵(デフォルトチャンネルのid)を
    /// 返すため、参照側の照合・絞り込みの結果は自然に空になる(サイドバー無選択・フィード空・件数0)
    public var effectiveSelectedChannelID: UUID {
        if let id = selectedChannelID, channels.contains(where: { $0.id == id }) {
            return id
        }
        return channels.first?.id ?? ChannelConfig.defaultChannel.id
    }

    /// 指定チャンネル所属のクエリ(保存順を保つ)
    public func queryConfigs(inChannel channelID: UUID) -> [QueryConfig] {
        configs.filter { $0.channelID == channelID }
    }

    /// クエリグループの開閉状態。クエリidはチャンネルをまたいで一意であるため、選択中の
    /// チャンネルが変わっても同じクエリの状態を復元できる
    public func isQueryCollapsed(_ id: UUID) -> Bool {
        collapsedQueryIDs.contains(id)
    }

    /// クエリグループの開閉を切り替えて永続化する
    public func toggleQueryCollapsed(_ id: UUID) {
        if !collapsedQueryIDs.insert(id).inserted {
            collapsedQueryIDs.remove(id)
        }
        persistCollapsedQueryIDs()
    }

    /// ジャンプ先のクエリグループを開いて永続化する
    public func expandQuery(_ id: UUID) {
        guard collapsedQueryIDs.remove(id) != nil else { return }
        persistCollapsedQueryIDs()
    }

    /// 指定チャンネルにスコープしたアクティビティ(畳み前)。イベントはクエリに関連付けられ、
    /// チャンネルへの帰属はクエリの「現在の」所属で解決する(クエリのチャンネル移動に過去の
    /// イベントも追従する)。削除済みクエリのイベントは含めない。nil指定はデフォルト扱い
    public func timelineEvents(
        inChannel channelID: UUID?, archived: Bool? = nil
    ) -> [TimelineEvent] {
        let resolved = channelID ?? ChannelConfig.defaultChannel.id
        let channelByQueryID = Dictionary(
            configs.map { ($0.id, $0.channelID) }, uniquingKeysWith: { first, _ in first }
        )
        return timelineEvents.filter { event in
            guard let queryID = event.queryID else { return false }
            return channelByQueryID[queryID] == resolved
                && (archived.map { event.isArchived == $0 } ?? true)
        }
    }

    /// 指定チャンネルのアクティビティを表示1行単位に畳む。同じ検知(同時刻・同種・
    /// 同一アイテム)を複数クエリが検出した場合は1行にまとめ、クエリの現在名を併記する。
    /// 時刻が異なる場合は別の出来事とみなし、畳まない
    public func timelineEntries(
        inChannel channelID: UUID?, archived: Bool? = nil
    ) -> [TimelineEntry] {
        let nameByQueryID = Dictionary(
            configs.map { ($0.id, $0.name) }, uniquingKeysWith: { first, _ in first }
        )
        var groups: [(event: TimelineEvent, names: [String])] = []
        var indexByKey: [TimelineDedupKey: Int] = [:]
        for event in timelineEvents(inChannel: channelID, archived: archived) {
            guard let queryID = event.queryID, let name = nameByQueryID[queryID] else { continue }
            let key = TimelineDedupKey(event)
            if let index = indexByKey[key] {
                if !groups[index].names.contains(name) {
                    groups[index].names.append(name)
                }
            } else {
                indexByKey[key] = groups.count
                groups.append((event, [name]))
            }
        }
        return groups.map { TimelineEntry(event: $0.event, queryNames: $0.names) }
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
    /// 件数は所属クエリ横断のユニークなアイテム数(複数クエリの同一アイテムは1件)
    public var badgeSegments: [BadgeSegment] {
        guard let snapshot else { return [] }
        let itemsByQueryID = Dictionary(
            snapshot.queries.map { ($0.id, $0.items) },
            uniquingKeysWith: { first, _ in first }
        )
        return channels.filter(\.showsInMenuBar).map { channel in
            let memberQueryIDs = configs.filter { $0.channelID == channel.id }.map(\.id)
            let uniqueItemIDs = Set(memberQueryIDs.flatMap { itemsByQueryID[$0] ?? [] }.map(\.id))
            return BadgeSegment(channelID: channel.id, symbolName: channel.symbolName, count: uniqueItemIDs.count)
        }
    }

    /// CI通知がONのチャンネルに所属するクエリ内にCI失敗PRがあるか(アイコンの警告表示に使う)
    public var hasCIFailure: Bool {
        guard let snapshot else { return false }
        let ciChannelIDs = Set(channels.filter(\.notifyOnCIChange).map(\.id))
        let watchedQueryIDs = Set(
            configs.filter { ciChannelIDs.contains($0.channelID) }.map(\.id)
        )
        return snapshot.queries.contains { query in
            watchedQueryIDs.contains(query.id)
                && query.items.contains { $0.pullRequest?.isCIFailing == true }
        }
    }

    public init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        collapsedQueryIDs = Set(
            (defaults.stringArray(forKey: Self.collapsedQueryIDsKey) ?? [])
                .compactMap(UUID.init(uuidString:))
        )
        if let raw = defaults.string(forKey: Self.selectedChannelKey) {
            selectedChannelID = UUID(uuidString: raw)
        }
    }

    private func persistCollapsedQueryIDs() {
        defaults.set(
            collapsedQueryIDs.map(\.uuidString).sorted(),
            forKey: Self.collapsedQueryIDsKey
        )
    }
}

/// 「同じ検知」の判定キー(クエリ違いの重複畳みに使う)。GitHubのPR/issue番号は
/// 同一リポジトリ内で番号空間を共有するため、repository+numberでアイテムが定まる
private struct TimelineDedupKey: Hashable {
    let occurredAt: Date
    let kind: TimelineEvent.Kind
    let repository: String
    let number: Int?
    let commentAuthor: String?
    let commentExcerpt: String?

    init(_ event: TimelineEvent) {
        occurredAt = event.occurredAt
        kind = event.kind
        repository = event.repository
        number = event.number
        commentAuthor = event.commentAuthor
        commentExcerpt = event.commentExcerpt
    }
}
