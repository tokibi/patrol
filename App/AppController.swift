import AppKit
import Core
import Foundation
import KeyboardShortcuts
import Observation

extension KeyboardShortcuts.Name {
    /// パネルのトグル。デフォルトなし(設定の録画欄で登録して初めて有効)。
    /// キーの保存はKeyboardShortcutsがUserDefaultsで管理する
    /// (識別子は旧名のまま。変えると登録済みショートカットが失われる)
    static let togglePopover = Self("togglePopover")
}

/// Coreの部品を結線し、起動処理とポーリングループを回す。
/// メニューバーアイコン(NSStatusItem)と浮遊パネルの持ち主でもある。
@MainActor
final class AppController: NSObject {
    enum DefaultsKey {
        static let pollInterval = "pollInterval"                    // Double(旧全体設定。ホスト別pollIntervalへ移行済み)
        static let graphQLURL = "graphQLURL"                        // String(旧グローバルエンドポイント。ホスト一覧へ移行済み)
        static let restBaseURL = "restBaseURL"                      // String(同上)
        static let notifyNewNotification = "notifyNewNotification"  // Bool(旧全体設定。ホスト別notifyOnNewNotificationへ移行済み)
        static let collapsedSections = "collapsedSections"          // [String](折りたたみ中のセクションid)
        static let collapsedSidebarChannels = "collapsedSidebarChannels"  // [String](旧サイドバーグループ折りたたみ。チャンネル常時展開化(Phase 17)後は未使用)
        static let collapsedNotificationHosts = "collapsedNotificationHosts"  // [String](旧通知タブのホスト折りたたみ。タブ廃止後は未使用)
        static let notificationGroupHeights = "notificationGroupHeights"  // [String: Double](旧通知タブのグループ高さ配分。タブ廃止後は未使用)
        static let notificationsPaneVisible = "notificationsPaneVisible"  // Bool(旧2ペイン開閉。rightPane*への初回移行にのみ読む)
        static let timelinePaneVisible = "timelinePaneVisible"      // Bool(同上)
        static let timelineColumnWidth = "timelineColumnWidth"      // Double(旧タイムライン列幅。移行後は未使用)
        static let popoverWidth = "popoverWidth"                    // Double。旧モデルの全体幅(workColumnWidthへの初回移行にのみ読む)
        static let sidebarWidth = "sidebarWidth"                    // Double、デフォルト200
        static let workColumnWidth = "workColumnWidth"              // Double、デフォルト390(未保存なら旧popoverWidthから逆算)
        static let notificationColumnWidth = "notificationColumnWidth"  // Double(旧通知列幅。rightPaneWidthへの初回移行にのみ読む)
        static let rightPaneVisible = "rightPaneVisible"            // Bool(未保存なら旧2ペインの開閉から移行)
        static let rightPaneTab = "rightPaneTab"                    // String(旧タブ選択。通知タブ廃止後は未使用)
        static let rightPaneWidth = "rightPaneWidth"                // Double(未保存なら旧通知列幅から移行、デフォルト390)
        // フィルタ定義は SectionConfig(sections.v1)、チャンネル定義は ChannelConfig(channels.v1)
    }

    let state = AppState()

    /// メインスレッドのハングを検知してスタックを自動採取する(docs/freeze-diagnostics.md)
    private let hangWatchdog = HangWatchdog()
    private let sectionStore = SectionConfigStore()
    private let channelStore = ChannelConfigStore()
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
    private var service: PollingService?
    private var statusItem: NSStatusItem?
    /// メニューバー画像内のチャンネルセグメントのX範囲(クリック→チャンネル解決用)。
    /// ラベル画像の更新と同時に差し替える
    private var menuBarSegmentHits: [MenuBarLabel.SegmentHit] = []
    /// 浮遊パネル。初回表示時に作って使い回す(スクロール位置などのUI状態を保つ)
    private lazy var centeredPanel = CenteredPanelController(controller: self)

    func start() {
        hangWatchdog.start()
        migrateLegacyEndpointIfNeeded()
        migrateLegacyPollIntervalIfNeeded()
        migrateLegacyNewNotificationToggleIfNeeded()
        state.hosts = hostStore.load()
        state.channels = channelStore.load()
        state.timelineEvents = timelineStore.load()
        notificationPresenter.requestAuthorization()
        installStatusItem()
        #if DEBUG
        // 開発用: 分散通知でパネルをトグルする(挙動の自動検証に使う)
        DistributedNotificationCenter.default().addObserver(
            forName: Notification.Name("com.tokibi.GHMenubar.debug.togglePopover"),
            object: nil,
            queue: .main
        ) { [weak self] _ in
            MainActor.assumeIsolated { self?.togglePanel() }
        }
        // 開発用: メインスレッドを8秒間ビジーループで塞ぎ、HangWatchdogの検知〜採取を検証する。
        // 検知閾値2秒+sample起動の約1秒を差し引いても採取窓に確実に入る長さにしている
        DistributedNotificationCenter.default().addObserver(
            forName: Notification.Name("com.tokibi.GHMenubar.debug.simulateHang"),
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

    /// メニューバーのアイコン。ラベル(バッジ)はMenuBarLabelが焼いたテンプレート
    /// 画像をボタンに設定する(NSHostingViewを重ねる方式はステータスバーの
    /// ボタン幅がautolayoutに追従せず表示されない)。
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
    /// SwiftUIの外なのでwithObservationTrackingで変更のたびに購読し直す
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
            // パネルが開いたまま別チャンネルのセグメントをクリックしたときは、
            // 閉じずに表示スコープの切り替えだけを行う(閉じると「見たい」意図に反する)
            if centeredPanel.isVisible, let clicked, clicked != previous { return }
            togglePanel()
        }
    }

    /// クリック位置をボタン→画像座標に変換し、チャンネルセグメントに解決する。
    /// 範囲外(警告アイコン・余白)はnil = チャンネル選択を変えない
    private func clickedChannelID() -> UUID? {
        guard let button = statusItem?.button,
              let event = NSApp.currentEvent,
              let imageWidth = button.image?.size.width, imageWidth > 0 else { return nil }
        let point = button.convert(event.locationInWindow, from: nil)
        // 画像はボタン内で中央寄せされる
        let x = point.x - (button.bounds.width - imageWidth) / 2
        return menuBarSegmentHits.first { $0.range.contains(x) }?.channelID
    }

    /// アイコン右クリックのコンテキストメニュー(終了)。statusItem.menuを常設すると
    /// 左クリックまでメニュー表示になるため、右クリック時にその場でpopUpする。
    private func showStatusItemMenu() {
        guard let button = statusItem?.button else { return }
        let menu = NSMenu()
        let quit = NSMenuItem(
            title: "GHMenubarを終了",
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

    /// チャンネル定義の変更を即時反映する(設定画面から呼ばれる)。
    /// メニューバーのセグメントはstateの導出なので、これだけで次のtickを待たず反映される
    func reloadChannels() {
        state.channels = channelStore.load()
    }

    /// タイムラインの履歴を全消去する(保存データと表示の両方)。
    func clearTimeline() {
        timelineStore.clear()
        state.timelineEvents = []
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
            // 毎tick読み直すことでセクション定義・ホスト一覧・チャンネル定義の変更を次のtickから反映する
            let configs = sectionStore.load()
            state.configs = configs
            let hosts = hostStore.load()
            state.hosts = hosts
            state.channels = channelStore.load()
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

    private func apply(_ outcome: TickOutcome) {
        switch outcome {
        case let .updated(snapshot, events):
            state.snapshot = snapshot
            state.lastUpdated = Date()
            state.status = .ok
            let counts = snapshot.sections.map { "\($0.items.count)" }.joined(separator: "/")
            print("polled: sections=[\(counts)] notif=\(snapshot.notifications.count) events=\(events.count)")
            // タイムラインはNotifierの前段の生イベントを記録する(macOS通知トグルと独立)。
            // 所属チャンネルは記録時点の値でスナップショットされる(state.channelsは同tickで更新済み)
            let timelineEvents = events.compactMap {
                TimelineEvent.make(from: $0, at: Date(), channels: state.channels)
            }
            if !timelineEvents.isEmpty {
                state.timelineEvents = timelineStore.append(timelineEvents)
            }
            // 新着通知のmacOS通知は「通知する」がONのホストの分だけ(state.hosts/channelsは同tickで更新済み)
            let notifyingHostIDs = Set(state.hosts.filter(\.notifyOnNewNotification).map(\.id))
            for content in Notifier.contents(
                for: events, channels: state.channels,
                newNotificationEnabledHostIDs: notifyingHostIDs
            ) {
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
