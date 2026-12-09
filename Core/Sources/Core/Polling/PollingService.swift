import Foundation

/// GitHubClientのモック差し替え点。
public protocol GitHubFetching: Sendable {
    func viewerLogin() async throws -> String
    /// `configs` と同数・同順の結果を返すこと(呼び出し側がzipで対応付ける契約)。
    func fetchQueries(_ configs: [QueryConfig]) async throws -> [QueryFetchResult]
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
/// ホスト単位の失敗(認証・障害・レート制限)はそのホストのクエリのみに閉じ込め、
/// 他ホストはポーリングを続ける。全ホスト失敗時のみtick全体の失敗にする(スナップショットは保持)。
public actor PollingService {
    /// 1ホスト分の取得結果。
    private struct HostFetch: Sendable {
        let queries: [QueryFetchResult]
    }

    private let clientFor: @Sendable (GitHubHost) -> any GitHubFetching
    private let refreshToken: @Sendable (_ hostname: String) async throws -> Void
    private let now: @Sendable () -> Date

    /// ホスト別クライアントのキャッシュ(hostnameが変わった場合は作り直す)
    private var clients: [String: any GitHubFetching] = [:]
    private var previousSnapshot: Snapshot?
    /// クエリごとの「最後に取得へ成功したホスト+検索式」(`baselineKey`)。
    /// 検索式変更・ホスト変更・取得失敗の判定に使う。
    private var lastFetchedQueries: [UUID: String] = [:]
    /// `previousSnapshot` の各クエリのitemsがどのベースラインの取得結果か。
    /// 取得失敗中に空になったスナップショットを基準に、元のホストへ戻した際に全アイテムを
    /// 再通知しないよう、差分イベントは「同じベースライン同士」の比較に限定する
    private var snapshotBaselines: [UUID: String] = [:]
    /// レート制限による取得延期(ホスト単位。他ホストはスキップしない)
    private var deferUntil: [UUID: Date] = [:]
    /// ホスト別の最終取得試行時刻(成功・失敗を問わず)。ホスト別間隔のスケジューリングに使う
    private var lastFetchedAt: [UUID: Date] = [:]
    /// ホスト別の直近エラー(取得成功で解消)。期限待ちでスキップ中のtickでも
    /// 障害表示(hostIssues・クエリのエラー行)を維持するために持ち越す
    private var lastError: [UUID: TickError] = [:]
    /// nextTickDelay()が計画した「次のtickで取得するホスト」。
    /// nil = 全ホスト対象(初回・強制更新・計画なしの直接呼び出し)
    private var plannedFetch: Set<UUID>?
    /// 直近のtickに渡されたホスト一覧(nextTickDelayの期限計算に使う)
    private var knownHosts: [GitHubHost] = []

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

    public func tick(configs: [QueryConfig], hosts: [GitHubHost] = [.dotCom]) async -> TickOutcome {
        let hostByID = Dictionary(hosts.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })

        // 一覧から削除されたホストの持ち越し状態は破棄する(レート制限延期・スケジュール・
        // クライアントを残さないため、期限計算も削除済みホストに引きずられなくなる)
        deferUntil = deferUntil.filter { hostByID[$0.key] != nil }
        lastFetchedAt = lastFetchedAt.filter { hostByID[$0.key] != nil }
        lastError = lastError.filter { hostByID[$0.key] != nil }
        knownHosts = Array(hostByID.values)
        let currentClientKeys = Set(hostByID.values.map(Self.clientKey))
        clients = clients.filter { currentClientKeys.contains($0.key) }

        // ホスト別にグループ化する(定義順は維持する)。一覧にないホストのクエリは、applyでエラーを表示する
        var configsByHost: [UUID: [QueryConfig]] = [:]
        for config in configs {
            let hostID = config.hostID ?? GitHubHost.dotCom.id
            guard hostByID[hostID] != nil else { continue }
            configsByHost[hostID, default: []].append(config)
        }

        // 取得対象の選定。レート制限延期中のホストはAPIを呼ばない。
        // それ以外は「計画対象(nextTickDelayが立てた予定)・期限到来・未取得」のホストのみ取得し、
        // 期限前のホストはスキップして前回値を保持する。
        // 計画がない場合(初回・invalidateSchedule後・直接呼び出し)は、従来通り全ホストを取得する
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

        // ホスト単位で並列取得
        var fetches: [UUID: HostFetch] = [:]
        let results = await withTaskGroup(of: (UUID, Result<HostFetch, TickError>).self) { group in
            for host in fetchTargets {
                let client = client(for: host)
                let hostConfigs = configsByHost[host.id] ?? []
                let refreshToken = refreshToken
                group.addTask {
                    let result = await Self.fetchHost(
                        client: client,
                        hostname: host.hostname,
                        configs: hostConfigs,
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

        // 全ホストが失敗状態(今回失敗、または失敗のまま期限・レート制限を待機中)の場合のみ
        // tick全体の失敗にする(前回スナップショットを保持)。健全なホストがスキップ中の場合は、
        // 部分障害としてhostIssuesで可視化しつつ .updated を返す
        if fetches.isEmpty, !hostByID.isEmpty,
           hostByID.keys.allSatisfy({ lastError[$0] != nil }) {
            return .failed(Self.worstError(hostByID.keys.compactMap { lastError[$0] }))
        }

        let (snapshot, events) = apply(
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

    /// 次のtickで全ホストを取得する(クエリ定義・ホスト設定変更の即時反映用)。
    public func invalidateSchedule() {
        plannedFetch = nil
    }

    private func interval(of host: GitHubHost) -> TimeInterval {
        host.pollInterval
    }

    private func nextAttempt(of host: GitHubHost) -> Date {
        let due = (lastFetchedAt[host.id] ?? .distantPast).addingTimeInterval(interval(of: host))
        if let deferred = deferUntil[host.id] {
            return max(due, deferred)
        }
        return due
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

    /// 1ホスト分の取得。401の場合は、該当ホストのトークンをリフレッシュして1回だけリトライする。
    private static func fetchHost(
        client: any GitHubFetching,
        hostname: String,
        configs: [QueryConfig],
        refreshToken: @Sendable (String) async throws -> Void
    ) async -> Result<HostFetch, TickError> {
        func fetch() async throws -> HostFetch {
            HostFetch(queries: try await client.fetchQueries(configs))
        }
        do {
            return .success(try await fetch())
        } catch GitHubClientError.unauthorized {
            do {
                try await refreshToken(hostname)
                return .success(try await fetch())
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
        // トークン取得失敗(gh未ログイン等)も認証エラーとして扱う(クライアントのtokenクロージャからスローされる)
        case is TokenError:
            .auth
        case let GitHubClientError.rateLimited(resetAt):
            .rateLimited(until: resetAt)
        default:
            .network
        }
    }

    /// 全ホスト失敗の代表エラーを選ぶ。呼び出し側はauthを受けるとポーリングを恒久停止するため、
    /// authは全ホストがauthの場合のみ返す(一部ホストのauth失敗は恒常的でも、
    /// 残りのホストの失敗は一時的なことが多く、次のtickで回復し得る)。
    /// 最も早いresetの時点でいずれかのホストが再開できるため、rateLimitedはそのresetを返す。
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

    /// 「既知クエリ」判定のキー。ホストを含めることで、ホストの付け替えも
    /// 検索式変更と同じ扱い(1tickのイベント抑制+前回値補完の停止)になる
    private static func baselineKey(_ config: QueryConfig) -> String {
        "\((config.hostID ?? GitHubHost.dotCom.id).uuidString):\(config.searchQuery)"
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
        configs: [QueryConfig],
        hostByID: [UUID: GitHubHost],
        configsByHost: [UUID: [QueryConfig]],
        fetches: [UUID: HostFetch],
        hostErrors: [UUID: TickError]
    ) -> (Snapshot, [Event]) {
        // クエリ単位の取得結果(取得に成功したホストの分のみ)をconfigに対応付ける
        var resultByConfigID: [UUID: QueryFetchResult] = [:]
        for (hostID, hostConfigs) in configsByHost {
            guard let fetch = fetches[hostID] else { continue }
            // 件数不一致(GitHubFetching実装の契約違反)の場合は、誤帰属を避けるため前回値での補完に回す
            guard fetch.queries.count == hostConfigs.count else { continue }
            for (config, result) in zip(hostConfigs, fetch.queries) {
                resultByConfigID[config.id] = result
            }
        }

        let previousQueries = Dictionary(
            (previousSnapshot?.queries ?? []).map { ($0.id, $0) },
            uniquingKeysWith: { first, _ in first }
        )
        // ループ内の更新に影響されないよう、「既知」判定と差分の基準にはこのtick開始時点の値のコピーを使う
        let knownQueries = lastFetchedQueries
        let baselinesAtStart = snapshotBaselines

        var queries: [QuerySnapshot] = []
        for config in configs {
            let hostID = config.hostID ?? GitHubHost.dotCom.id
            guard let host = hostByID[hostID] else {
                queries.append(QuerySnapshot(id: config.id, items: [], errorMessage: "ホストが見つかりません"))
                snapshotBaselines.removeValue(forKey: config.id)
                continue
            }
            // 前tickまでに同じホスト+検索式で取得に成功しているクエリのみが「既知」
            let isKnown = knownQueries[config.id] == Self.baselineKey(config)
            let previousItems = previousQueries[config.id]?.items ?? []

            if let result = resultByConfigID[config.id] {
                let items: [WorkItem]
                if let fetched = result.items {
                    items = fetched
                    lastFetchedQueries[config.id] = Self.baselineKey(config)
                    snapshotBaselines[config.id] = Self.baselineKey(config)
                } else if isKnown {
                    // 取得失敗は前回値で補完(ホスト・検索式が変わっていない場合のみ。基準もそのまま)
                    items = previousItems
                } else {
                    items = []
                    snapshotBaselines.removeValue(forKey: config.id)
                }
                queries.append(QuerySnapshot(id: config.id, items: items, errorMessage: result.errorMessage))
            } else {
                // ホスト単位の失敗・期限待ちスキップ。前回値で補完し、失敗中はホスト名入りのエラーを表示する
                // (スキップ中も直近エラーが残っていれば表示を維持する。健全なスキップはエラーなし)
                let message = hostErrors[hostID].map { Self.hostErrorMessage($0, hostname: host.hostname) }
                if !isKnown {
                    snapshotBaselines.removeValue(forKey: config.id)
                }
                queries.append(QuerySnapshot(
                    id: config.id,
                    items: isKnown ? previousItems : [],
                    errorMessage: message
                ))
            }
        }

        // 定義から削除されたクエリの基準は破棄する
        let configIDs = Set(configs.map(\.id))
        snapshotBaselines = snapshotBaselines.filter { configIDs.contains($0.key) }

        // 失敗中のホストをUI向けに可視化する(該当ホストの表示が前回値であることを示す)。
        // 期限待ちでスキップ中のホストも、直近エラーが未解消の場合は含める。
        // 表示側がhostnameと自由に合成できるよう、messageはホスト名を含まない短形にする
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

        let snapshot = Snapshot(queries: queries, hostIssues: hostIssues)

        // 前回スナップショットのitemsが現在のホスト+検索式の取得結果でないクエリは
        // 差分の対象から外すため、「新しくマッチした」の基準は変更後に初めて成功した取得結果になる。
        // ホスト・検索式の変更だけでなく、取得失敗中に空になった状態からの復帰もここで除外される
        var effectiveOld = previousSnapshot
        if effectiveOld != nil {
            let configByID = Dictionary(configs.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
            effectiveOld!.queries.removeAll { query in
                guard let config = configByID[query.id] else { return true }
                return baselinesAtStart[query.id] != Self.baselineKey(config)
            }
        }

        let events = SnapshotDiff.events(old: effectiveOld, new: snapshot, configs: configs)
        previousSnapshot = snapshot
        return (snapshot, events)
    }
}
