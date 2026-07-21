import AppKit
import Core
import Foundation
import KeyboardShortcuts

extension KeyboardShortcuts.Name {
    /// ポップオーバーのトグル。デフォルトなし(設定の録画欄で登録して初めて有効)。
    /// キーの保存はKeyboardShortcutsがUserDefaultsで管理する
    static let togglePopover = Self("togglePopover")
}

/// ポップオーバーの表示モード(SPEC「表示モード」)。
enum DisplayMode: String {
    /// 従来: メニューバーアイコンに吸着するMenuBarExtraのポップオーバー
    case menuBar
    /// Spotlight風: マウスのある画面の中央に浮遊パネルで表示
    case centered

    static func load() -> DisplayMode {
        UserDefaults.standard.string(forKey: AppController.DefaultsKey.displayMode)
            .flatMap(DisplayMode.init(rawValue:)) ?? .menuBar
    }

    func save() {
        UserDefaults.standard.set(rawValue, forKey: AppController.DefaultsKey.displayMode)
    }
}

/// Coreの部品を結線し、起動処理とポーリングループを回す。
@MainActor
final class AppController {
    enum DefaultsKey {
        static let pollInterval = "pollInterval"                    // Double(旧全体設定。ホスト別pollIntervalへ移行済み)
        static let graphQLURL = "graphQLURL"                        // String(旧グローバルエンドポイント。ホスト一覧へ移行済み)
        static let restBaseURL = "restBaseURL"                      // String(同上)
        static let notifyNewNotification = "notifyNewNotification"  // Bool(旧全体設定。ホスト別notifyOnNewNotificationへ移行済み)
        static let collapsedSections = "collapsedSections"          // [String](折りたたみ中のセクションid)
        static let collapsedNotificationHosts = "collapsedNotificationHosts"  // [String](通知欄で折りたたみ中のホストid)
        static let notificationGroupHeights = "notificationGroupHeights"  // [String: Double](通知欄グループの高さ配分)
        static let notificationsPaneVisible = "notificationsPaneVisible"  // Bool(旧2ペイン開閉。rightPane*への初回移行にのみ読む)
        static let timelinePaneVisible = "timelinePaneVisible"      // Bool(同上)
        static let timelineColumnWidth = "timelineColumnWidth"      // Double(旧タイムライン列幅。移行後は未使用)
        static let popoverWidth = "popoverWidth"                    // Double。旧モデルの全体幅(workColumnWidthへの初回移行にのみ読む)
        static let sidebarWidth = "sidebarWidth"                    // Double、デフォルト200
        static let displayMode = "displayMode"                      // String(DisplayMode.rawValue)、デフォルトmenuBar
        static let workColumnWidth = "workColumnWidth"              // Double、デフォルト390(未保存なら旧popoverWidthから逆算)
        static let notificationColumnWidth = "notificationColumnWidth"  // Double(旧通知列幅。rightPaneWidthへの初回移行にのみ読む)
        static let rightPaneVisible = "rightPaneVisible"            // Bool(未保存なら旧2ペインの開閉から移行)
        static let rightPaneTab = "rightPaneTab"                    // String("activity" | "notifications")
        static let rightPaneWidth = "rightPaneWidth"                // Double(未保存なら旧通知列幅から移行、デフォルト390)
        // セクションごとの通知トグルは SectionConfig(sections.v1)に移行済み
    }

    let state = AppState()

    private let sectionStore = SectionConfigStore()
    private let hostStore = HostStore()
    private let timelineStore = TimelineStore()
    private let notificationPresenter = UserNotificationPresenter()
    private let tokenProvider = TokenProvider()
    /// VPN外のGHESなど到達不能ホストがtick全体を長時間ブロックしないよう、
    /// タイムアウトをデフォルト(60秒)より短くする(全ホストの取得完了を待ってから表示を更新するため)。
    private let session: URLSession = {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.timeoutIntervalForRequest = 15
        return URLSession(configuration: configuration, delegate: RedirectRefusingDelegate(), delegateQueue: nil)
    }()
    private var pollingTask: Task<Void, Never>?
    private var sleepTask: Task<Void, Never>?
    private var rightClickMonitor: Any?
    private var leftClickMonitor: Any?
    private var service: PollingService?
    /// 中央表示モードのパネル。モードに関わらず常に持ち、表示はトリガー側で分岐する
    private lazy var centeredPanel = CenteredPanelController(controller: self)

    /// 表示モード変更の通知(MenuBarExtraコンテンツの世代更新に使う)
    static let displayModeChangedNotification = Notification.Name("displayModeChanged")

    func start() {
        migrateLegacyEndpointIfNeeded()
        migrateLegacyPollIntervalIfNeeded()
        migrateLegacyNewNotificationToggleIfNeeded()
        state.hosts = hostStore.load()
        state.timelineEvents = timelineStore.load()
        notificationPresenter.requestAuthorization()
        installStatusItemMenu()
        installCenteredModeClickIntercept()
        #if DEBUG
        // 開発用: 分散通知でポップオーバー/パネルをトグルする(挙動の自動検証に使う)
        DistributedNotificationCenter.default().addObserver(
            forName: Notification.Name("com.tokibi.GHMenubar.debug.togglePopover"),
            object: nil,
            queue: .main
        ) { [weak self] _ in
            MainActor.assumeIsolated { self?.togglePopover() }
        }
        #endif
        KeyboardShortcuts.onKeyUp(for: .togglePopover) { [weak self] in
            self?.togglePopover()
        }
        pollingTask?.cancel()
        pollingTask = Task { await run() }
    }

    /// グローバルショートカットでポップオーバーをトグルする。
    /// MenuBarExtraを開く公式APIがないため、自アプリのNSStatusBarWindowから
    /// ステータスアイテムのボタンを探してperformClickする(右クリックメニューと同系統の回避策)。
    /// クリック自体がトグルなので開閉どちらもこれ1つで足り、ボタンが見つからなければ何もしない。
    private func togglePopover() {
        if DisplayMode.load() == .centered {
            centeredPanel.toggle()
            return
        }
        clickStatusItem()
    }

    /// メニューバーモードのトグル実体: ステータスアイテムのボタンをprogrammaticにクリックする。
    private func clickStatusItem() {
        guard let window = NSApp.windows.first(where: { $0.className.contains("NSStatusBarWindow") }),
              let button = Self.statusBarButton(in: window.contentView) else { return }
        // 開く方向ではポップオーバーにキーフォーカスを移す(閉じる方向では効果がないだけで無害)
        NSApp.activate()
        button.performClick(nil)
    }

    /// 中央モード時、ステータスアイコンへの左クリックを横取りしてパネルをトグルする。
    /// down/up両方を消費してMenuBarExtraのウィンドウを開かせない(右クリックメニューと同系統)。
    /// パネル表示中にアイコンをクリックした場合、モニタはキー喪失(windowDidResignKey)より
    /// 先にイベントを受けるため、isVisible=trueのままclose()が選ばれる(閉→即再開を防ぐ)
    private func installCenteredModeClickIntercept() {
        leftClickMonitor = NSEvent.addLocalMonitorForEvents(
            matching: [.leftMouseDown, .leftMouseUp]
        ) { [weak self] event in
            let handled = MainActor.assumeIsolated { () -> Bool in
                guard DisplayMode.load() == .centered,
                      let window = event.window,
                      window.className.contains("NSStatusBarWindow") else { return false }
                if event.type == .leftMouseDown {
                    self?.centeredPanel.toggle()
                }
                return true
            }
            return handled ? nil : event
        }
    }

    /// 表示モードの変更を反映する(設定画面から呼ばれる)。表示中のプレゼンテーションは
    /// いったん閉じ、MenuBarExtra側は世代通知で@Stateを作り直す(SPEC「表示モード」)
    func displayModeChanged() {
        switch DisplayMode.load() {
        case .menuBar:
            centeredPanel.tearDown()
        case .centered:
            closeMenuBarPopoverIfOpen()
        }
        NotificationCenter.default.post(name: Self.displayModeChangedNotification, object: nil)
    }

    private func closeMenuBarPopoverIfOpen() {
        guard NSApp.windows.contains(where: {
            $0.className.contains("MenuBarExtraWindow") && $0.isVisible
        }) else { return }
        clickStatusItem()
    }

    private static func statusBarButton(in view: NSView?) -> NSStatusBarButton? {
        guard let view else { return nil }
        if let button = view as? NSStatusBarButton { return button }
        for subview in view.subviews {
            if let button = statusBarButton(in: subview) { return button }
        }
        return nil
    }

    /// メニューバーアイコンの右クリックでコンテキストメニュー(終了)を出す。
    /// MenuBarExtraは右クリックを公開していないため、自アプリのステータスバーウィンドウへの
    /// 右クリックイベントをローカルモニタで捕まえる(失敗しても左クリック動作には影響しない)。
    private func installStatusItemMenu() {
        rightClickMonitor = NSEvent.addLocalMonitorForEvents(matching: [.rightMouseDown]) { event in
            let handled = MainActor.assumeIsolated { () -> Bool in
                guard let window = event.window,
                      window.className.contains("NSStatusBarWindow"),
                      let contentView = window.contentView else {
                    return false
                }
                let menu = NSMenu()
                let quit = NSMenuItem(
                    title: "GHMenubarを終了",
                    action: #selector(NSApplication.terminate(_:)),
                    keyEquivalent: "q"
                )
                quit.target = NSApp
                menu.addItem(quit)
                // メニューのトップ(=positioning点)がアイコンの下端より少し下に来るようにする
                let below = contentView.isFlipped
                    ? NSPoint(x: 0, y: contentView.bounds.maxY + 6)
                    : NSPoint(x: 0, y: contentView.bounds.minY - 6)
                menu.popUp(positioning: nil, at: below, in: contentView)
                return true
            }
            return handled ? nil : event
        }
    }

    /// 待機中のsleepを中断して次のtickを即座に実行する(セクション定義・ホスト設定の変更を即反映)。
    /// ホスト別スケジュールを無効化してから起こすことで、期限前のホストも取得し直す
    func refreshNow() {
        let service = service
        let sleep = sleepTask
        Task {
            await service?.invalidateSchedule()
            sleep?.cancel()
        }
    }

    /// タイムラインの履歴を全消去する(保存データと表示の両方)。
    func clearTimeline() {
        timelineStore.clear()
        state.timelineEvents = []
    }

    /// 通知1件を既読にする。帰属ホストのクライアントに送り、成功したらローカルからも即時除去する。
    func markNotificationRead(_ id: String) {
        guard let service,
              let item = state.snapshot?.notifications.first(where: { $0.id == id }),
              let host = hostStore.load().first(where: { $0.id == item.hostID }) else { return }
        let client = makeClient(for: host)
        Task {
            do {
                try await client.markNotificationRead(threadID: item.threadID)
                await service.markNotificationsRead([id])
                state.snapshot?.notifications.removeAll { $0.id == id }
            } catch {
                print("mark read failed: \(error)")
            }
        }
    }

    /// 全通知を既読にする(通知を持つホストごとにAPIを呼ぶ)。
    /// ホストごとに独立して実行し、成功したホストの分だけローカルからも除去する
    /// (到達不能なホストが他ホストの既読化を巻き込まない。失敗ホストの通知は残る)。
    func markAllNotificationsRead() {
        guard let service,
              let items = state.snapshot?.notifications, !items.isEmpty else { return }
        let hostsByID = Dictionary(hostStore.load().map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        let targetHosts = Set(items.map(\.hostID)).compactMap { hostsByID[$0] }
        let clients = targetHosts.map { host in (host, makeClient(for: host)) }
        Task {
            let succeededHostIDs = await withTaskGroup(of: UUID?.self) { group in
                for (host, client) in clients {
                    group.addTask {
                        do {
                            try await client.markAllNotificationsRead()
                            return host.id
                        } catch {
                            print("mark all read failed for \(host.hostname): \(error)")
                            return nil
                        }
                    }
                }
                var ids = Set<UUID>()
                for await id in group {
                    if let id { ids.insert(id) }
                }
                return ids
            }
            let readIDs = Set(items.filter { succeededHostIDs.contains($0.hostID) }.map(\.id))
            guard !readIDs.isEmpty else { return }
            await service.markNotificationsRead(readIDs)
            state.snapshot?.notifications.removeAll { readIDs.contains($0.id) }
        }
    }

    // MARK: - Private

    private func run() async {
        // gh CLI自体がなければ全ホストで取得不能なのでここで止める。
        // ホスト個別の未ログインはtick側でセクション単位のエラーとして表面化する。
        do {
            _ = try await tokenProvider.token()
        } catch TokenError.ghNotInstalled {
            state.status = .authError(message: Self.authMessage(for: TokenError.ghNotInstalled))
            return
        } catch {
            // github.com未ログイン等。GHESのみ使う構成もあるため起動は続ける
        }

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
            // 毎tick読み直すことでセクション定義・ホスト一覧の変更を次のtickから反映する
            let configs = sectionStore.load()
            state.configs = configs
            let hosts = hostStore.load()
            state.hosts = hosts
            let outcome = await service.tick(configs: configs, hosts: hosts)
            apply(outcome)
            if case .failed(.auth) = outcome {
                return
            }
            let interval = await service.nextTickDelay()
            // refreshNow()で中断できるよう、sleepを独立したTaskにする
            let sleep = Task { _ = try? await Task.sleep(for: .seconds(interval)) }
            sleepTask = sleep
            await sleep.value
        }
    }

    /// 既読化API用のホスト別クライアント(軽量structなので都度生成でよい)。
    private func makeClient(for host: GitHubHost) -> GitHubClient {
        GitHubClient(
            endpoint: host.endpoint,
            session: session,
            token: { [tokenProvider] in try await tokenProvider.token(hostname: host.hostname) }
        )
    }

    private func apply(_ outcome: TickOutcome) {
        switch outcome {
        case let .updated(snapshot, events):
            state.snapshot = snapshot
            state.lastUpdated = Date()
            state.status = .ok
            let counts = snapshot.sections.map { "\($0.items.count)" }.joined(separator: "/")
            print("polled: sections=[\(counts)] notif=\(snapshot.notifications.count) events=\(events.count)")
            // タイムラインはNotifierの前段の生イベントを記録する(macOS通知トグルと独立)
            let timelineEvents = events.compactMap { TimelineEvent.make(from: $0, at: Date()) }
            if !timelineEvents.isEmpty {
                state.timelineEvents = timelineStore.append(timelineEvents)
            }
            // 新着通知のmacOS通知は「通知する」がONのホストの分だけ(state.hostsは同tickで更新済み)
            let notifyingHostIDs = Set(state.hosts.filter(\.notifyOnNewNotification).map(\.id))
            for content in Notifier.contents(for: events, newNotificationEnabledHostIDs: notifyingHostIDs) {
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

    /// 旧全体「新着通知を通知」トグルからホスト別トグルへの一度きりの移行。
    private func migrateLegacyNewNotificationToggleIfNeeded() {
        let defaults = UserDefaults.standard
        guard let value = defaults.object(forKey: DefaultsKey.notifyNewNotification) as? Bool else { return }
        defaults.removeObject(forKey: DefaultsKey.notifyNewNotification)
        var hosts = hostStore.load()
        for index in hosts.indices {
            hosts[index].notifyOnNewNotification = value
        }
        hostStore.save(hosts)
        print("migrated legacy new-notification toggle to hosts: \(value)")
    }

    /// 旧グローバルエンドポイント設定(URL 2つ)からホスト一覧への一度きりの移行。
    /// dotCom以外を指していた場合はホストを作り、旧設定は全セクション共通だったため
    /// hostID未設定の全セクションをそのホストに付け替える。移行後は旧キーを削除する。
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

        var sections = sectionStore.load()
        for index in sections.indices where sections[index].hostID == nil {
            sections[index].hostID = host.id
        }
        sectionStore.save(sections)
        print("migrated legacy endpoint to host: \(legacyHostname)")
    }

    // MARK: - Messages

    static let reloginMessage = "GitHubの認証が切れています。ターミナルで gh auth login を実行して、アプリを再起動してください。"

    private static func authMessage(for error: any Error) -> String {
        switch error {
        case TokenError.ghNotInstalled:
            return "gh CLIが見つかりません。brew install gh でインストールし、gh auth login 後にアプリを再起動してください。"
        case let TokenError.notLoggedIn(detail):
            let hint = detail.isEmpty ? "" : "(\(detail))"
            return "ghにログインしていません\(hint)。gh auth login 後にアプリを再起動してください。"
        default:
            return "トークン取得に失敗しました: \(error.localizedDescription)"
        }
    }
}

/// リダイレクトに追従しない。URLSessionはデフォルトでAuthorizationヘッダーごと
/// リダイレクト先(クロスオリジン含む)へ引き継ぐため、ホストがトークンを外部へ
/// 流出させる経路になる。GitHubのAPIエンドポイントは通常リダイレクトを返さないので、
/// 追従自体を止める(3xxはそのままエラーとして表面化する)。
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
