import Foundation

/// GitHubClientのモック差し替え点。
public protocol GitHubFetching: Sendable {
    func viewerLogin() async throws -> String
    /// `configs` と同数・同順の結果を返すこと(呼び出し側がzipで対応付ける契約)。
    func fetchSections(_ configs: [SectionConfig]) async throws -> [SectionFetchResult]
    func fetchNotifications(ifModifiedSince: String?) async throws -> NotificationsResult
    func fetchComment(url: URL) async throws -> CommentExcerpt
}

extension GitHubClient: GitHubFetching {}

public enum TickError: Error, Equatable {
    case network
    case auth
    case rateLimited(until: Date?)
}

public enum TickOutcome: Equatable, Sendable {
    case updated(Snapshot, [Event])
    case failed(TickError)
}

/// 1tick分のオーケストレーション: ホスト別に取得 → 前回値補完 → 差分検出 → スナップショット更新。
/// ホスト単位の失敗(認証・障害・レート制限)はそのホストのセクションだけに閉じ込め、
/// 他ホストはポーリングを続ける。全ホスト失敗時のみtick全体の失敗にする(スナップショットは保持)。
public actor PollingService {
    /// 1ホスト分の取得結果。
    private struct HostFetch: Sendable {
        let sections: [SectionFetchResult]
        let notifications: NotificationsResult
    }

    /// コメントキャッシュのキー。URLだけだとホストをまたいで衝突し、
    /// あるホストが同じURLで別ホストのクライアント・キャッシュ内容を横取りできてしまう
    private struct CommentKey: Hashable, Sendable {
        let hostID: UUID
        let url: URL
    }

    private let clientFor: @Sendable (GitHubHost) -> any GitHubFetching
    private let refreshToken: @Sendable (_ hostname: String) async throws -> Void
    private let now: @Sendable () -> Date

    /// ホスト別クライアントのキャッシュ(hostnameが変わったら作り直す)
    private var clients: [String: any GitHubFetching] = [:]
    private var previousSnapshot: Snapshot?
    /// セクションごとの「最後に取得へ成功したホスト+クエリ」(`baselineKey`)。
    /// クエリ変更・ホスト変更・取得失敗の判定に使う。
    private var lastFetchedQueries: [UUID: String] = [:]
    /// `previousSnapshot` の各セクションのitemsがどのベースラインの取得結果か。
    /// 差分イベントは「同じベースライン同士」の比較に限定する(取得失敗中に空へ落ちた
    /// スナップショットを基準に、元のホストへ戻した際の全アイテム再通知を防ぐ)
    private var snapshotBaselines: [UUID: String] = [:]
    /// 通知の条件付きリクエスト用Last-Modified(ホスト単位)
    private var lastModified: [UUID: String] = [:]
    /// サーバのX-Poll-Interval(ホスト単位。ホスト間隔との大きい方を期限計算に使う)
    private var serverPollInterval: [UUID: Int] = [:]
    /// レート制限による取得延期(ホスト単位。他ホストはスキップしない)
    private var deferUntil: [UUID: Date] = [:]
    /// ホスト別の最終取得試行時刻(成功・失敗を問わず)。ホスト別間隔のスケジューリングに使う
    private var lastFetchedAt: [UUID: Date] = [:]
    /// ホスト別の直近エラー(取得成功で解消)。期限待ちでスキップ中のtickでも
    /// 障害表示(hostIssues・セクションのエラー行)を維持するために持ち越す
    private var lastError: [UUID: TickError] = [:]
    /// nextTickDelay()が計画した「次のtickで取得するホスト」。
    /// nil = 全ホスト対象(初回・強制更新・計画なしの直接呼び出し)
    private var plannedFetch: Set<UUID>?
    /// 直近のtickに渡されたホスト一覧(nextTickDelayの期限計算に使う)
    private var knownHosts: [GitHubHost] = []
    /// 通知詳細のキャッシュ(帰属ホスト+コメントURL単位)。失敗したURLはリトライしない。
    private var commentCache: [CommentKey: CommentExcerpt] = [:]
    private var failedCommentURLs: Set<CommentKey> = []

    public init(
        clientFor: @escaping @Sendable (GitHubHost) -> any GitHubFetching,
        refreshToken: @escaping @Sendable (_ hostname: String) async throws -> Void = { _ in },
        now: @escaping @Sendable () -> Date = { Date() }
    ) {
        self.clientFor = clientFor
        self.refreshToken = refreshToken
        self.now = now
    }

    /// 単一ホスト(github.com)構成の簡便イニシャライザ。
    public init(
        client: any GitHubFetching,
        refreshToken: @escaping @Sendable () async throws -> Void = {},
        now: @escaping @Sendable () -> Date = { Date() }
    ) {
        self.init(
            clientFor: { _ in client },
            refreshToken: { _ in try await refreshToken() },
            now: now
        )
    }

    public func tick(configs: [SectionConfig], hosts: [GitHubHost] = [.dotCom]) async -> TickOutcome {
        let hostByID = Dictionary(hosts.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })

        // 一覧から消えたホストの持ち越し状態は破棄する(条件付きリクエスト・レート制限延期・
        // スケジュール・クライアントを残さない。期限計算も削除済みホストに引きずられなくなる)
        lastModified = lastModified.filter { hostByID[$0.key] != nil }
        serverPollInterval = serverPollInterval.filter { hostByID[$0.key] != nil }
        deferUntil = deferUntil.filter { hostByID[$0.key] != nil }
        lastFetchedAt = lastFetchedAt.filter { hostByID[$0.key] != nil }
        lastError = lastError.filter { hostByID[$0.key] != nil }
        knownHosts = Array(hostByID.values)
        let currentClientKeys = Set(hostByID.values.map(Self.clientKey))
        clients = clients.filter { currentClientKeys.contains($0.key) }

        // ホスト別にグループ化(定義順を保つ)。一覧にないホストのセクションはapplyでエラー表示
        var configsByHost: [UUID: [SectionConfig]] = [:]
        for config in configs {
            let hostID = config.hostID ?? GitHubHost.dotCom.id
            guard hostByID[hostID] != nil else { continue }
            configsByHost[hostID, default: []].append(config)
        }

        // 取得対象の選定。レート制限延期中のホストはAPIを呼ばない。
        // それ以外は「計画対象(nextTickDelayが立てた予定)・期限到来・未取得」のホストだけ取得し、
        // 期限前のホストはスキップして前回値を保持する(通知はセクションの有無に関わらず対象)。
        // 計画なし(初回・invalidateSchedule後・直接呼び出し)は従来通り全ホストを取得する
        let plan = plannedFetch
        plannedFetch = nil
        var fetchTargets: [GitHubHost] = []
        for host in hostByID.values {
            if let until = deferUntil[host.id], now() < until {
                lastError[host.id] = .rateLimited(until: until)
                continue
            }
            let isDue = plan == nil
                || plan?.contains(host.id) == true
                || lastFetchedAt[host.id].map { now() >= $0.addingTimeInterval(interval(of: host)) } ?? true
            guard isDue else { continue }
            deferUntil[host.id] = nil
            fetchTargets.append(host)
        }

        // ホスト単位で並列取得(各ホスト内はセクション → 通知の順)
        var fetches: [UUID: HostFetch] = [:]
        let results = await withTaskGroup(of: (UUID, Result<HostFetch, TickError>).self) { group in
            for host in fetchTargets {
                let client = client(for: host)
                let hostConfigs = configsByHost[host.id] ?? []
                let ifModifiedSince = lastModified[host.id]
                let refreshToken = refreshToken
                group.addTask {
                    let result = await Self.fetchHost(
                        client: client,
                        hostname: host.hostname,
                        configs: hostConfigs,
                        ifModifiedSince: ifModifiedSince,
                        refreshToken: refreshToken
                    )
                    return (host.id, result)
                }
            }
            var collected: [(UUID, Result<HostFetch, TickError>)] = []
            for await entry in group {
                collected.append(entry)
            }
            return collected
        }
        for (hostID, result) in results {
            lastFetchedAt[hostID] = now()
            switch result {
            case let .success(fetch):
                fetches[hostID] = fetch
                lastError[hostID] = nil
            case let .failure(error):
                if case let .rateLimited(until) = error {
                    deferUntil[hostID] = until
                }
                lastError[hostID] = error
            }
        }

        // 全ホストが失敗状態(今回失敗、または失敗のまま期限・レート制限を待機中)のときだけ
        // tick全体の失敗にする(前回スナップショットを保持)。健全なホストがスキップ中なら
        // 部分障害としてhostIssuesで可視化しつつ .updated を返す
        if fetches.isEmpty, !hostByID.isEmpty,
           hostByID.keys.allSatisfy({ lastError[$0] != nil }) {
            return .failed(Self.worstError(hostByID.keys.compactMap { lastError[$0] }))
        }

        let (snapshot, events) = await apply(
            configs: configs,
            hostByID: hostByID,
            configsByHost: configsByHost,
            fetches: fetches,
            hostErrors: lastError
        )
        return .updated(snapshot, events)
    }

    /// 次にいずれかのホストの期限(レート制限中は解除時刻との遅い方)が来るまでの秒数。
    /// 併せて次のtickで取得するホストを計画する(起床時刻までに期限が来るホスト)。
    /// 下限1秒(ビジーループ防止)。ホスト不明(tick未実行)時は60秒
    public func nextTickDelay() -> TimeInterval {
        guard !knownHosts.isEmpty else { return 60 }
        let reference = now()
        let attempts = knownHosts.map { host in (host.id, nextAttempt(of: host)) }
        let earliest = attempts.map(\.1).min() ?? reference
        let wake = max(earliest, reference.addingTimeInterval(1))
        // 浮動小数の丸めで期限ちょうどのホストが漏れないよう、僅かな余裕を持たせる
        plannedFetch = Set(attempts.filter { $0.1 <= wake.addingTimeInterval(0.5) }.map(\.0))
        return wake.timeIntervalSince(reference)
    }

    /// 次のtickで全ホストを取得する(セクション定義・ホスト設定変更の即時反映用)。
    public func invalidateSchedule() {
        plannedFetch = nil
    }

    private func interval(of host: GitHubHost) -> TimeInterval {
        max(host.pollInterval, TimeInterval(serverPollInterval[host.id] ?? 0))
    }

    private func nextAttempt(of host: GitHubHost) -> Date {
        let due = (lastFetchedAt[host.id] ?? .distantPast).addingTimeInterval(interval(of: host))
        if let deferred = deferUntil[host.id] {
            return max(due, deferred)
        }
        return due
    }

    /// 既読化した通知をローカル状態から取り除く。
    /// 該当ホストの条件付きリクエストもリセットし、次のtickで必ずサーバの最新状態を取り直す
    /// (304の前回値補完で既読分が復活しないようにするため)。他ホストには影響しない。
    public func markNotificationsRead(_ ids: Set<String>) {
        let affectedHosts = Set(
            (previousSnapshot?.notifications ?? []).filter { ids.contains($0.id) }.map(\.hostID)
        )
        previousSnapshot?.notifications.removeAll { ids.contains($0.id) }
        for hostID in affectedHosts {
            lastModified[hostID] = nil
        }
    }

    // MARK: - Private

    private static func clientKey(_ host: GitHubHost) -> String {
        "\(host.id.uuidString):\(host.hostname)"
    }

    private func client(for host: GitHubHost) -> any GitHubFetching {
        let key = Self.clientKey(host)
        if let cached = clients[key] {
            return cached
        }
        let client = clientFor(host)
        clients[key] = client
        return client
    }

    /// 1ホスト分の取得。401は該当ホストのトークンをリフレッシュして1回だけリトライする。
    private static func fetchHost(
        client: any GitHubFetching,
        hostname: String,
        configs: [SectionConfig],
        ifModifiedSince: String?,
        refreshToken: @Sendable (String) async throws -> Void
    ) async -> Result<HostFetch, TickError> {
        func fetchBoth() async throws -> HostFetch {
            let sections = try await client.fetchSections(configs)
            let notifications = try await client.fetchNotifications(ifModifiedSince: ifModifiedSince)
            return HostFetch(sections: sections, notifications: notifications)
        }
        do {
            return .success(try await fetchBoth())
        } catch GitHubClientError.unauthorized {
            do {
                try await refreshToken(hostname)
                return .success(try await fetchBoth())
            } catch {
                return .failure(Self.tickError(for: error))
            }
        } catch {
            return .failure(Self.tickError(for: error))
        }
    }

    private static func tickError(for error: any Error) -> TickError {
        switch error {
        case GitHubClientError.unauthorized:
            .auth
        // トークン取得失敗(gh未ログイン等)も認証エラー扱い(クライアントのtokenクロージャから飛ぶ)
        case is TokenError:
            .auth
        case let GitHubClientError.rateLimited(resetAt):
            .rateLimited(until: resetAt)
        default:
            .network
        }
    }

    /// 全ホスト失敗の代表エラーを選ぶ。authは全ホストがauthのときだけ返す
    /// (呼び出し側がauthでポーリングを恒久停止するため。一部ホストのauth失敗は恒常的でも、
    ///  残りのホストの失敗は一時的なことが多く、次のtickで回復し得る)。
    /// rateLimitedは最も早いresetを返す(その時点でどれかのホストが再開できる)。
    private static func worstError(_ errors: some Collection<TickError>) -> TickError {
        if !errors.isEmpty, errors.allSatisfy({ $0 == .auth }) {
            return .auth
        }
        var hasRateLimit = false
        var earliestReset: Date?
        for error in errors {
            if case let .rateLimited(until) = error {
                hasRateLimit = true
                if let until {
                    earliestReset = min(earliestReset ?? until, until)
                }
            }
        }
        return hasRateLimit ? .rateLimited(until: earliestReset) : .network
    }

    /// 「既知セクション」判定のキー。ホストを含めることで、ホストの付け替えも
    /// クエリ変更と同じ扱い(1tickのイベント抑制+前回値補完の停止)になる
    private static func baselineKey(_ config: SectionConfig) -> String {
        "\((config.hostID ?? GitHubHost.dotCom.id).uuidString):\(config.query)"
    }

    private static func hostErrorLabel(_ error: TickError) -> String {
        switch error {
        case .auth:
            "認証エラー"
        case .rateLimited:
            "レート制限中"
        case .network:
            "接続エラー"
        }
    }

    private static func hostErrorMessage(_ error: TickError, hostname: String) -> String {
        "\(hostErrorLabel(error))(\(hostname))"
    }

    private func apply(
        configs: [SectionConfig],
        hostByID: [UUID: GitHubHost],
        configsByHost: [UUID: [SectionConfig]],
        fetches: [UUID: HostFetch],
        hostErrors: [UUID: TickError]
    ) async -> (Snapshot, [Event]) {
        // 通知: ホストごとに 更新/304/失敗 を判定し、全ホスト分を統合する。
        // 失敗・スキップ・304のホストは前回分を維持(充実化済み)。一覧から消えたホストの分は落ちる
        let previousNotifications = previousSnapshot?.notifications ?? []
        var keptNotifications: [NotificationItem] = []
        var updatedGroups: [(hostID: UUID, client: any GitHubFetching, items: [NotificationItem])] = []
        for host in hostByID.values {
            switch fetches[host.id]?.notifications {
            case .none:
                keptNotifications += previousNotifications.filter { $0.hostID == host.id }
            case let .notModified(pollInterval):
                keptNotifications += previousNotifications.filter { $0.hostID == host.id }
                serverPollInterval[host.id] = pollInterval ?? serverPollInterval[host.id]
            case let .updated(newItems, newLastModified, pollInterval):
                // RESTデコード時はホストを知らないため、ここで取得元ホストを帰属させる
                updatedGroups.append((host.id, client(for: host), newItems.map { $0.assigned(to: host.id) }))
                lastModified[host.id] = newLastModified ?? lastModified[host.id]
                serverPollInterval[host.id] = pollInterval ?? serverPollInterval[host.id]
            }
        }
        let enrichedNew = await enrich(
            updatedGroups,
            retained: Set(keptNotifications.compactMap { item in
                item.latestCommentURL.map { CommentKey(hostID: item.hostID, url: $0) }
            })
        )
        // updatedAt同値はidで安定化する(不安定ソートによるtickごとの順序揺れ=無用なUI更新を防ぐ)
        let notificationItems = (keptNotifications + enrichedNew)
            .sorted { $0.updatedAt == $1.updatedAt ? $0.id < $1.id : $0.updatedAt > $1.updatedAt }

        // セクション単位の取得結果(取得成功したホストの分だけ)をconfigに対応付ける
        var resultByConfigID: [UUID: SectionFetchResult] = [:]
        for (hostID, hostConfigs) in configsByHost {
            guard let fetch = fetches[hostID] else { continue }
            // 件数不一致(GitHubFetching実装の契約違反)は誤帰属を避けて前回値補完に落とす
            guard fetch.sections.count == hostConfigs.count else { continue }
            for (config, result) in zip(hostConfigs, fetch.sections) {
                resultByConfigID[config.id] = result
            }
        }

        let previousSections = Dictionary(
            (previousSnapshot?.sections ?? []).map { ($0.id, $0) },
            uniquingKeysWith: { first, _ in first }
        )
        // 「既知」判定と差分の基準はこのtick開始時点の値で行う(ループ内の更新に影響されないようコピー)
        let knownQueries = lastFetchedQueries
        let baselinesAtStart = snapshotBaselines

        var sections: [SectionSnapshot] = []
        for config in configs {
            let hostID = config.hostID ?? GitHubHost.dotCom.id
            guard let host = hostByID[hostID] else {
                sections.append(SectionSnapshot(id: config.id, items: [], errorMessage: "ホストが見つかりません"))
                snapshotBaselines.removeValue(forKey: config.id)
                continue
            }
            // 前tickまでに同じホスト+クエリで取得成功しているセクションだけが「既知」
            let isKnown = knownQueries[config.id] == Self.baselineKey(config)
            let previousItems = previousSections[config.id]?.items ?? []

            if let result = resultByConfigID[config.id] {
                let items: [WorkItem]
                if let fetched = result.items {
                    items = fetched
                    lastFetchedQueries[config.id] = Self.baselineKey(config)
                    snapshotBaselines[config.id] = Self.baselineKey(config)
                } else if isKnown {
                    // 取得失敗は前回値で補完(ホスト・クエリが変わっていない場合のみ。基準もそのまま)
                    items = previousItems
                } else {
                    items = []
                    snapshotBaselines.removeValue(forKey: config.id)
                }
                sections.append(SectionSnapshot(id: config.id, items: items, errorMessage: result.errorMessage))
            } else {
                // ホスト単位の失敗・期限待ちスキップ。前回値で補完し、失敗中はホスト名入りのエラーを表示する
                // (スキップ中も直近エラーが残っていれば表示を維持する。健全なスキップはエラーなし)
                let message = hostErrors[hostID].map { Self.hostErrorMessage($0, hostname: host.hostname) }
                if !isKnown {
                    snapshotBaselines.removeValue(forKey: config.id)
                }
                sections.append(SectionSnapshot(
                    id: config.id,
                    items: isKnown ? previousItems : [],
                    errorMessage: message
                ))
            }
        }

        // 定義から消えたセクションの基準は捨てる
        let configIDs = Set(configs.map(\.id))
        snapshotBaselines = snapshotBaselines.filter { configIDs.contains($0.key) }

        // 失敗中のホストをUI向けに可視化する(該当ホストの表示が前回値であることを示す)。
        // 期限待ちでスキップ中のホストも直近エラーが未解消なら含める。
        // messageはホスト名を含まない短形(表示側がhostnameと自由に合成できるように)
        let hostIssues = hostErrors
            .compactMap { hostID, error -> HostIssue? in
                guard let host = hostByID[hostID] else { return nil }
                return HostIssue(
                    hostID: hostID,
                    hostname: host.hostname,
                    message: Self.hostErrorLabel(error)
                )
            }
            .sorted { $0.hostname < $1.hostname }

        let snapshot = Snapshot(sections: sections, notifications: notificationItems, hostIssues: hostIssues)

        // 前回スナップショットのitemsが現在のホスト+クエリの取得結果でないセクションは
        // 差分の対象から外す → 「新しくマッチした」の基準は変更後に初めて成功した取得結果になる。
        // ホスト・クエリの変更だけでなく、取得失敗中に空へ落ちた状態からの復帰もここで除外される
        var effectiveOld = previousSnapshot
        if effectiveOld != nil {
            let configByID = Dictionary(configs.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
            effectiveOld!.sections.removeAll { section in
                guard let config = configByID[section.id] else { return true }
                return baselinesAtStart[section.id] != Self.baselineKey(config)
            }
        }

        let events = SnapshotDiff.events(old: effectiveOld, new: snapshot, configs: configs)
        previousSnapshot = snapshot
        return (snapshot, events)
    }

    /// 通知に最新コメントの抜粋を充填する。帰属ホスト+コメントURL単位でキャッシュし、
    /// 未取得分だけ帰属ホストのクライアントで並列取得する。
    /// 失敗はそのまま(表示は従来通り)でリトライしない。
    /// `retained` は今回更新のなかったホストの現役キー(キャッシュを消さないために渡す)。
    private func enrich(
        _ groups: [(hostID: UUID, client: any GitHubFetching, items: [NotificationItem])],
        retained: Set<CommentKey>
    ) async -> [NotificationItem] {
        var clientByKey: [CommentKey: any GitHubFetching] = [:]
        for group in groups {
            for url in group.items.compactMap(\.latestCommentURL) {
                clientByKey[CommentKey(hostID: group.hostID, url: url)] = group.client
            }
        }
        let currentKeys = Set(clientByKey.keys).union(retained)
        let pending = Set(clientByKey.keys).subtracting(commentCache.keys).subtracting(failedCommentURLs)

        if !pending.isEmpty {
            let fetched = await withTaskGroup(of: (CommentKey, CommentExcerpt?).self) { group in
                for key in pending {
                    guard let client = clientByKey[key] else { continue }
                    group.addTask { (key, try? await client.fetchComment(url: key.url)) }
                }
                var results: [(CommentKey, CommentExcerpt?)] = []
                for await result in group {
                    results.append(result)
                }
                return results
            }
            for (key, excerpt) in fetched {
                if let excerpt {
                    commentCache[key] = excerpt
                } else {
                    failedCommentURLs.insert(key)
                }
            }
        }

        // 既読になった通知の分は捨ててキャッシュの成長を抑える
        commentCache = commentCache.filter { currentKeys.contains($0.key) }
        failedCommentURLs = failedCommentURLs.intersection(currentKeys)

        return groups.flatMap(\.items).map { item in
            guard let url = item.latestCommentURL,
                  let excerpt = commentCache[CommentKey(hostID: item.hostID, url: url)] else { return item }
            var enriched = item
            enriched.commentAuthor = excerpt.author
            enriched.commentExcerpt = excerpt.body
            enriched.commentWebURL = excerpt.htmlURL
            return enriched
        }
    }
}

private extension NotificationItem {
    /// 取得元ホストを付け替えたコピー。
    func assigned(to hostID: UUID) -> NotificationItem {
        NotificationItem(
            threadID: threadID,
            hostID: hostID,
            title: title,
            repository: repository,
            reason: reason,
            updatedAt: updatedAt,
            webURL: webURL,
            latestCommentURL: latestCommentURL,
            commentAuthor: commentAuthor,
            commentExcerpt: commentExcerpt,
            commentWebURL: commentWebURL
        )
    }
}
