import AppKit
import Core
import Foundation
import KeyboardShortcuts
import Observation

extension KeyboardShortcuts.Name {
    /// パネルのトグル。デフォルトのショートカットはなく、設定の録画欄で登録して初めて有効になる。
    /// キーの保存はKeyboardShortcutsがUserDefaultsで管理する
    /// (変更すると登録済みショートカットが失われるため、識別子は旧名のままにしている)
    static let togglePopover = Self("togglePopover")
}

/// Coreの部品を結線し、起動処理とポーリングループを実行する。
/// また、メニューバーアイコン(NSStatusItem)と浮遊パネルを所有する。
@MainActor
final class AppController: NSObject {
    enum DefaultsKey {
        static let pollInterval = "pollInterval"                    // Double(旧全体設定。ホスト別pollIntervalへ移行済み)
        static let graphQLURL = "graphQLURL"                        // String(旧グローバルエンドポイント。ホスト一覧へ移行済み)
        static let restBaseURL = "restBaseURL"                      // String(同上)
        static let notifyNewNotification = "notifyNewNotification"  // Bool(旧全体設定。通知系統の廃止(Phase 18)後は削除のみ)
        static let collapsedSidebarChannels = "collapsedSidebarChannels"  // [String](折りたたみ中のサイドバーグループ。チャンネルのuuidString)
        static let collapsedNotificationHosts = "collapsedNotificationHosts"  // [String](旧通知タブのホスト折りたたみ。タブ廃止後は未使用)
        static let notificationGroupHeights = "notificationGroupHeights"  // [String: Double](旧通知タブのグループ高さ配分。タブ廃止後は未使用)
        static let notificationsPaneVisible = "notificationsPaneVisible"  // Bool(旧2ペイン開閉。activityVisibleへの初回移行にのみ読み込む)
        static let timelinePaneVisible = "timelinePaneVisible"      // Bool(同上)
        static let timelineColumnWidth = "timelineColumnWidth"      // Double(旧タイムライン列幅。移行後は未使用)
        static let popoverWidth = "popoverWidth"                    // Double。旧モデルの全体幅(feedWidthへの初回移行にのみ読み込む)
        static let sidebarWidth = "sidebarWidth"                    // Double、デフォルト200
        static let feedWidth = "workColumnWidth"                    // Double、デフォルト390(未保存なら旧popoverWidthから逆算。キーは旧名のまま)
        static let notificationColumnWidth = "notificationColumnWidth"  // Double(旧通知列幅。activityWidthへの初回移行にのみ読み込む)
        static let activityVisible = "rightPaneVisible"             // Bool(未保存なら旧2ペインの開閉から移行。キーは旧名のまま)
        static let rightPaneTab = "rightPaneTab"                    // String(旧タブ選択。通知タブ廃止後は未使用)
        static let activityWidth = "rightPaneWidth"                 // Double(未保存なら旧通知列幅から移行、デフォルト390。キーは旧名のまま)
        // クエリ定義は QueryConfig(sections.v1。キーは旧名のまま)、チャンネル定義は ChannelConfig(channels.v1)
    }

    let state = AppState()

    /// メインスレッドのハングを検知してスタックを自動採取する(docs/freeze-diagnostics.md)
    private let hangWatchdog = HangWatchdog()
    private let queryStore = QueryConfigStore()
    private let channelStore = ChannelConfigStore()
    private let hostStore = HostStore()
    private let timelineStore = TimelineStore()
    private let snapshotStore = SnapshotStore()
    private let notificationPresenter = UserNotificationPresenter()
    private let tokenProvider = TokenProvider()
    /// 表示の更新は全ホストの取得完了を待ってから行うため、VPN外のGHESなど到達不能なホストが
    /// tick全体を長時間ブロックしないよう、タイムアウトをデフォルト(60秒)より短くする。
    private let session: URLSession = {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.timeoutIntervalForRequest = 15
        return URLSession(configuration: configuration, delegate: RedirectRefusingDelegate(), delegateQueue: nil)
    }()
    private var pollingTask: Task<Void, Never>?
    private var sleepTask: Task<Void, Never>?
    private var service: PollingService?
    private var statusItem: NSStatusItem?
    /// メニューバー画像内のチャンネルセグメントのX範囲(クリック→チャンネル解決用)。
    /// ラベル画像の更新と同時に差し替える
    private var menuBarSegmentHits: [MenuBarLabel.SegmentHit] = []
    /// 浮遊パネル。スクロール位置などのUI状態を維持するため、初回表示時に生成して再利用する
    private lazy var centeredPanel = CenteredPanelController(controller: self)

    func start() {
        hangWatchdog.start()
        migrateLegacyEndpointIfNeeded()
        migrateLegacyPollIntervalIfNeeded()
        migrateLegacyNewNotificationToggleIfNeeded()
        state.hosts = hostStore.load()
        state.channels = channelStore.load()
        state.timelineEvents = timelineStore.load()
        // 初回tickの完了まで画面が空のままにならないよう、前回tickの取得結果を即座に表示する。
        // ダウンタイム中の変化を再起動時に一斉通知しないため、差分検出には渡さない
        // (初回tickではPollingService内のprevious==nilのため、イベントは発火しない)
        state.snapshot = snapshotStore.load()
        notificationPresenter.requestAuthorization()
        installStatusItem()
        #if DEBUG
        // 開発用: 分散通知でパネルをトグルする(挙動の自動検証に使う)
        DistributedNotificationCenter.default().addObserver(
            forName: Notification.Name("com.tokibi.Patrol.debug.togglePopover"),
            object: nil,
            queue: .main
        ) { [weak self] _ in
            MainActor.assumeIsolated { self?.togglePanel() }
        }
        // 開発用: パネル内容をPNGへ保存する(画面収録権限なしの見た目検証に使う)。
        // objectで保存先パスを指定できる(省略時は/tmp/patrol-panel.png)
        DistributedNotificationCenter.default().addObserver(
            forName: Notification.Name("com.tokibi.Patrol.debug.snapshotPanel"),
            object: nil,
            queue: .main
        ) { [weak self] note in
            let path = (note.object as? String) ?? "/tmp/patrol-panel.png"
            MainActor.assumeIsolated {
                self?.centeredPanel.snapshotPanel(to: path)
            }
        }
        // 開発用: メインスレッドを8秒間ビジーループでブロックし、HangWatchdogの検知〜採取を検証する。
        // 検知閾値2秒+sample起動の約1秒を差し引いても採取窓に確実に入る長さにしている
        DistributedNotificationCenter.default().addObserver(
            forName: Notification.Name("com.tokibi.Patrol.debug.simulateHang"),
            object: nil,
            queue: .main
        ) { _ in
            let deadline = Date().addingTimeInterval(8)
            while Date() < deadline {}
        }
        #endif
        KeyboardShortcuts.onKeyUp(for: .togglePopover) { [weak self] in
            self?.togglePanel()
        }
        pollingTask?.cancel()
        pollingTask = Task { await run() }
    }

    /// パネルのトグル(アイコン左クリック・グローバルショートカット共通)。
    func togglePanel() {
        centeredPanel.toggle()
    }

    // MARK: - Status item

    /// メニューバーのアイコン。NSHostingViewを重ねる方式ではステータスバーのボタン幅が
    /// autolayoutに追従せず表示されないため、ラベル(バッジ)はMenuBarLabelが描画した
    /// テンプレート画像としてボタンに設定する。
    private func installStatusItem() {
        let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        if let button = item.button {
            button.target = self
            button.action = #selector(statusItemClicked)
            button.sendAction(on: [.leftMouseUp, .rightMouseUp])
        }
        statusItem = item
        updateStatusItemLabel()
    }

    /// ラベル画像を@Observableの変更に追従して更新する。
    /// SwiftUIの外のため、withObservationTrackingで変更のたびに購読し直す
    private func updateStatusItemLabel() {
        guard let button = statusItem?.button else { return }
        withObservationTracking {
            let rendered = MenuBarLabel.render(state: state)
            button.image = rendered.image
            menuBarSegmentHits = rendered.hits
        } onChange: { [weak self] in
            Task { @MainActor in self?.updateStatusItemLabel() }
        }
    }

    @objc private func statusItemClicked() {
        if NSApp.currentEvent?.type == .rightMouseUp {
            showStatusItemMenu()
        } else {
            let previous = state.effectiveSelectedChannelID
            let clicked = clickedChannelID()
            if let clicked {
                state.setSelectedChannel(clicked)
            }
            // パネルが開いた状態で別チャンネルのセグメントをクリックした場合は、閉じると
            // 「見たい」意図に反するため、閉じずに表示スコープの切り替えのみを行う
            if centeredPanel.isVisible, let clicked, clicked != previous { return }
            togglePanel()
        }
    }

    /// クリック位置をボタン→画像座標に変換し、チャンネルセグメントに解決する。
    /// 範囲外(警告アイコン・余白)はnil = チャンネル選択を変更しない
    private func clickedChannelID() -> UUID? {
        guard let button = statusItem?.button,
              let event = NSApp.currentEvent,
              let imageWidth = button.image?.size.width, imageWidth > 0 else { return nil }
        let point = button.convert(event.locationInWindow, from: nil)
        // 画像はボタン内で中央寄せされる
        let x = point.x - (button.bounds.width - imageWidth) / 2
        return menuBarSegmentHits.first { $0.range.contains(x) }?.channelID
    }

    /// アイコン右クリックのコンテキストメニュー(手動同期・終了)。statusItem.menuを常設すると
    /// 左クリックまでメニュー表示になるため、右クリック時にその場でpopUpする。
    private func showStatusItemMenu() {
        guard let button = statusItem?.button else { return }
        let menu = NSMenu()
        let refresh = NSMenuItem(
            title: "今すぐ同期",
            action: #selector(refreshFromStatusItemMenu),
            keyEquivalent: ""
        )
        refresh.target = self
        refresh.image = NSImage(systemSymbolName: "arrow.clockwise", accessibilityDescription: "今すぐ同期")
        menu.addItem(refresh)
        menu.addItem(.separator())
        let quit = NSMenuItem(
            title: "Patrolを終了",
            action: #selector(NSApplication.terminate(_:)),
            keyEquivalent: "q"
        )
        quit.target = NSApp
        menu.addItem(quit)
        // メニューのトップ(=positioning点)がアイコンの下端より少し下に来るようにする
        let below = button.isFlipped
            ? NSPoint(x: 0, y: button.bounds.maxY + 6)
            : NSPoint(x: 0, y: button.bounds.minY - 6)
        menu.popUp(positioning: nil, at: below, in: button)
    }

    @objc private func refreshFromStatusItemMenu() {
        refreshNow()
    }

    /// クエリ定義・ホスト設定の変更を即時反映するため、待機中のsleepを中断して次のtickを即座に実行する。
    /// ホスト別スケジュールを無効化してから起こすことで、期限前のホストも取得し直す
    func refreshNow() {
        let service = service
        let sleep = sleepTask
        Task {
            await service?.invalidateSchedule()
            sleep?.cancel()
        }
    }

    /// チャンネル定義の変更を即時反映する(設定画面から呼ばれる)。
    /// メニューバーのセグメントはstateから導出されるため、これのみで次のtickを待たずに反映される
    func reloadChannels() {
        state.channels = channelStore.load()
    }

    /// ファイル選択・確認アラートなどのモーダルを、浮遊パネルを閉じずに実行する(設定画面から呼ばれる)
    func runModalKeepingPanel<T>(_ body: () -> T) -> T {
        centeredPanel.runModal(body)
    }

    /// 現在のチャンネルとクエリの設定を、YAMLテキストに変換する(設定ファイルの書き出し)
    func exportSettingsFile() throws(SettingsFileError) -> String {
        try SettingsFile.export(
            channels: channelStore.load(),
            queries: queryStore.load(),
            hosts: hostStore.load()
        )
    }

    /// YAMLテキストを検証し、読み込み結果に変換する。確認ダイアログの前段階のため、この時点では何も保存しない
    func decodeSettingsFile(_ text: String) throws(SettingsFileError) -> ImportedSettings {
        try SettingsFile.decode(text, hosts: hostStore.load())
    }

    /// 読み込んだチャンネルとクエリで現在の設定を置き換え、未登録のホストを追加する。
    /// 変更は画面とポーリングに即時反映する
    func applyImportedSettings(_ imported: ImportedSettings) {
        hostStore.save(imported.hosts)
        channelStore.save(imported.channels)
        queryStore.save(imported.queries)
        state.hosts = hostStore.load()
        state.channels = channelStore.load()
        state.configs = queryStore.load()
        refreshNow()
    }

    /// 指定チャンネルの未読アクティビティを一括アーカイブする。
    /// 他チャンネルと、すでにアーカイブ済みのイベントには影響しない
    func archiveTimeline(inChannel channelID: UUID?) {
        let ids = Set(
            state.timelineEvents(inChannel: channelID, archived: false).map(\.id)
        )
        state.timelineEvents = timelineStore.archive(ids: ids)
    }

    // MARK: - Private

    private func run() async {
        // ホスト個別の未ログイン・gh未インストールは1回目のtickで .failed(.auth) として表面化し、
        // 以降のtickで自動リトライされるため、gh CLIやghログインの事前チェックは行わない
        // (再起動しなくても、gh auth login を済ませた次のtickで自然に復旧する)
        let session = session
        let tokenProvider = tokenProvider
        let service = PollingService(
            clientFor: { host in
                GitHubClient(
                    endpoint: host.endpoint,
                    session: session,
                    token: { try await tokenProvider.token(hostname: host.hostname) }
                )
            },
            refreshToken: { hostname in _ = try await tokenProvider.token(hostname: hostname, forceRefresh: true) }
        )
        self.service = service

        while !Task.isCancelled {
            // 毎tick読み込み直すことで、クエリ定義・ホスト一覧・チャンネル定義の変更を次のtickから反映する
            let configs = queryStore.load()
            state.configs = configs
            let hosts = hostStore.load()
            state.hosts = hosts
            state.channels = channelStore.load()
            let outcome = await service.tick(configs: configs, hosts: hosts)
            apply(outcome)
            let interval = await service.nextTickDelay()
            // refreshNow()で中断できるよう、sleepを独立したTaskにする
            let sleep = Task { _ = try? await Task.sleep(for: .seconds(interval)) }
            sleepTask = sleep
            await sleep.value
        }
    }

    private func apply(_ outcome: TickOutcome) {
        switch outcome {
        case let .updated(snapshot, events):
            state.snapshot = snapshot
            state.lastUpdated = Date()
            state.status = .ok
            // 次回起動時の即時表示用。SnapshotDiffには渡さない(コメント: state.snapshot初期化箇所)
            snapshotStore.save(snapshot)
            let counts = snapshot.queries.map { "\($0.items.count)" }.joined(separator: "/")
            print("polled: queries=[\(counts)] events=\(events.count)")
            // タイムラインはNotifierの前段の生イベントを記録する(macOS通知トグルと独立)。
            // 同時検知の重複を表示時に畳む際の判定キーになるため、検知時刻はtickで1つに揃える
            let now = Date()
            let timelineEvents = events.map { TimelineEvent.make(from: $0, at: now) }
            if !timelineEvents.isEmpty {
                state.timelineEvents = timelineStore.append(timelineEvents)
            }
            for content in Notifier.contents(for: events, channels: state.channels) {
                print("notification: [\(content.title)] \(content.body)")
                notificationPresenter.present(content)
            }
        case let .failed(error):
            switch error {
            case .network:
                state.status = .networkError
            case .auth:
                state.status = .authError(message: Self.reloginMessage)
            case let .rateLimited(until):
                state.status = .rateLimited(until: until)
            }
            print("tick failed: \(error)")
        }
    }

    // MARK: - Settings

    /// 旧全体ポーリング間隔からホスト別間隔への一度きりの移行。
    /// キーが存在すれば全ホストに書き込んで保存し、旧キーを削除する
    private func migrateLegacyPollIntervalIfNeeded() {
        let defaults = UserDefaults.standard
        guard defaults.object(forKey: DefaultsKey.pollInterval) != nil else { return }
        let value = defaults.double(forKey: DefaultsKey.pollInterval)
        defaults.removeObject(forKey: DefaultsKey.pollInterval)
        guard value > 0 else { return }
        var hosts = hostStore.load()
        for index in hosts.indices {
            hosts[index].pollInterval = value
        }
        hostStore.save(hosts)
        print("migrated legacy poll interval to hosts: \(value)")
    }

    /// 旧全体「新着通知を通知」トグルの削除(通知系統は2026-07に廃止されたため、移行先はない)。
    private func migrateLegacyNewNotificationToggleIfNeeded() {
        UserDefaults.standard.removeObject(forKey: DefaultsKey.notifyNewNotification)
    }

    /// 旧グローバルエンドポイント設定(URL 2つ)からホスト一覧への一度きりの移行。
    /// dotCom以外を指していた場合はホストを作成し、旧設定は全クエリ共通だったため
    /// hostID未設定の全クエリをそのホストに付け替える。移行後は旧キーを削除する。
    private func migrateLegacyEndpointIfNeeded() {
        let defaults = UserDefaults.standard
        let graphQLString = defaults.string(forKey: DefaultsKey.graphQLURL)
        let restString = defaults.string(forKey: DefaultsKey.restBaseURL)
        guard graphQLString != nil || restString != nil else { return }
        defer {
            defaults.removeObject(forKey: DefaultsKey.graphQLURL)
            defaults.removeObject(forKey: DefaultsKey.restBaseURL)
        }

        let legacyHostname = [graphQLString, restString]
            .compactMap { $0.flatMap(URL.init(string:))?.host() }
            .first { $0 != "api.github.com" }
        guard let legacyHostname else { return }

        var hosts = hostStore.load()
        let host = hosts.first { $0.hostname == legacyHostname }
            ?? GitHubHost(id: UUID(), hostname: legacyHostname)
        if !hosts.contains(where: { $0.id == host.id }) {
            hosts.append(host)
            hostStore.save(hosts)
        }

        var queries = queryStore.load()
        for index in queries.indices where queries[index].hostID == nil {
            queries[index].hostID = host.id
        }
        queryStore.save(queries)
        print("migrated legacy endpoint to host: \(legacyHostname)")
    }

    // MARK: - Messages

    // ポーリングは認証エラー中も実行され続け、gh auth login 後の次tickで自動復旧するため、
    // 「再起動」は指示しない(以前は事前チェックで停止していたためこの文言だった)
    static let reloginMessage = "GitHubの認証が切れているため、ターミナルで gh auth login を実行してください。"
}

/// リダイレクトに追従しない。URLSessionはデフォルトでAuthorizationヘッダーごと
/// リダイレクト先(クロスオリジン含む)へ引き継ぐため、ホストがトークンを外部へ
/// 流出させる経路になる。GitHubのAPIエンドポイントは通常リダイレクトを返さないため、
/// 追従自体を拒否する(3xxはそのままエラーとして表面化する)。
private final class RedirectRefusingDelegate: NSObject, URLSessionTaskDelegate {
    func urlSession(
        _ session: URLSession,
        task: URLSessionTask,
        willPerformHTTPRedirection response: HTTPURLResponse,
        newRequest request: URLRequest,
        completionHandler: @escaping (URLRequest?) -> Void
    ) {
        completionHandler(nil)
    }
}
