# gh-menubar Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> この計画は意図的にスリム形式で書かれている(ユーザー指示)。各タスクの「Interfaces」のシグネチャと「テストケース」を正とし、実装本体のコードはTDDで実装時に書くこと。

**Goal:** GitHubのPR・issue・通知を監視してメニューバーに表示し、重要イベントをmacOS通知するSwiftUI常駐アプリを作る。

**Architecture:** ロジックはローカルSwift Package `Core` に集約し `swift test` で検証する。アプリターゲット(XcodeGen生成)は `MenuBarExtra` でCoreの `@Observable` 状態を表示するだけの薄いUI層。データ取得はGraphQL(PR/issue)+ REST(通知)のハイブリッドで、毎tick 2リクエスト。

**Tech Stack:** Swift 5.9 / SwiftUI / macOS 14+ / MenuBarExtra(.window) / XcodeGen / XCTest

**Spec:** `docs/superpowers/specs/2026-07-15-gh-menubar-design.md`

## Global Constraints

- 対象OS: macOS 14+(`@Observable` を使うため)。Swift 5.9、テストはXCTest
- 外部依存パッケージなし。CoreはFoundationのみに依存。ビルドツールとしてXcodeGenを使用
- Coreのテストは `cd Core && swift test` で実行する
- 各セクションの取得上限は30件(`first: 30`)。ページネーションなし
- 初回tick(前回スナップショットなし)では通知イベントを発火しない
- APIエンドポイントは注入可能にする(デフォルト github.com、GHES対応の布石)
- 認証トークンは `gh auth token` のサブプロセス実行で取得。Keychain等への保存はしない
- 書き込み系のGitHub操作(マージ、コメント等)は実装しない
- 各タスクの最後に必ずコミットする

## ファイル構成(最終形)

```
gh-menubar/
├── .gitignore
├── project.yml                          # XcodeGen定義(xcodeprojは生成物なのでgit管理外)
├── Core/
│   ├── Package.swift
│   ├── Sources/Core/
│   │   ├── Models.swift                 # PullRequest, Issue, NotificationItem, Snapshot
│   │   ├── Auth/CommandRunner.swift     # CommandRunning protocol + ProcessCommandRunner
│   │   ├── Auth/TokenProvider.swift
│   │   ├── GitHubClient/GitHubClient.swift      # endpoint, errors, GraphQL(PR/issue)
│   │   ├── GitHubClient/Notifications.swift     # REST通知 + webURL導出
│   │   ├── Polling/SnapshotDiff.swift   # Event enum + 差分検出
│   │   ├── Polling/PollingService.swift # GitHubFetching protocol + tick実行
│   │   ├── Notifier.swift               # Event → NotificationContent 変換
│   │   └── AppState.swift               # @Observable なアプリ状態
│   └── Tests/CoreTests/
│       ├── ModelsTests.swift            # TestData ヘルパーもここ
│       ├── TokenProviderTests.swift
│       ├── GitHubClientTests.swift      # StubURLProtocol もここ
│       ├── NotificationsTests.swift
│       ├── SnapshotDiffTests.swift
│       ├── PollingServiceTests.swift
│       ├── NotifierTests.swift
│       └── AppStateTests.swift
└── App/                                 # アプリターゲット(テストなし・手動確認)
    ├── GHMenubarApp.swift               # @main, MenuBarExtra, Settings scene
    ├── AppController.swift              # 起動処理・ポーリングループ・通知発火
    ├── MenuBarLabel.swift               # アイコン + バッジ
    ├── PopoverView.swift                # 4セクション表示
    ├── SettingsView.swift               # 設定画面
    └── UserNotificationPresenter.swift  # UNUserNotificationCenter アダプタ
```

## 進め方(全タスク共通のTDDサイクル)

各タスクは次の3ステップで進める。ステップ詳細は繰り返さない。

1. テストケース欄のテストを書き、`cd Core && swift test` で失敗(コンパイルエラー含む)を確認
2. Interfaces欄のシグネチャ通りに実装し、全テストが通ることを確認
3. 指定のメッセージでコミット

App層タスク(9〜12)はテストの代わりに「手動確認」欄の手順で動作確認する。

---

### Task 1: Coreパッケージのscaffoldとモデル定義

**Files:**
- Create: `.gitignore`(`.DS_Store` / `.build/` / `build/` / `DerivedData/` / `GHMenubar.xcodeproj/`)
- Create: `Core/Package.swift`(swift-tools-version 5.9、platforms `.macOS(.v14)`、targets: `Core` + `CoreTests`)
- Create: `Core/Sources/Core/Models.swift`
- Test: `Core/Tests/CoreTests/ModelsTests.swift`

**Interfaces:**

```swift
public struct PullRequest: Equatable, Identifiable, Sendable {
    public enum CIState: String, Sendable { case success = "SUCCESS", failure = "FAILURE",
        pending = "PENDING", error = "ERROR", expected = "EXPECTED", none = "NONE" }
    public enum ReviewDecision: String, Sendable { case approved = "APPROVED",
        changesRequested = "CHANGES_REQUESTED", reviewRequired = "REVIEW_REQUIRED", none = "NONE" }
    // let: id: String, title: String, url: URL, repository: String /* "owner/name" */,
    //      number: Int, updatedAt: Date, isDraft: Bool, ciState: CIState, reviewDecision: ReviewDecision
    public var isCIFailing: Bool  // ciState == .failure || .error
}
public struct Issue: Equatable, Identifiable, Sendable
    // let: id: String, title: String, url: URL, repository: String, number: Int, updatedAt: Date
public struct NotificationItem: Equatable, Identifiable, Sendable
    // let: id: String, title: String, repository: String, reason: String, updatedAt: Date, webURL: URL?
public struct Snapshot: Equatable, Sendable
    // var: reviewRequested: [PullRequest], myPRs: [PullRequest],
    //      assignedIssues: [Issue], notifications: [NotificationItem]
```

全型にpublicなmemberwise init。rawValueはGraphQLの列挙値と一致させる(デコードに使う)。

**実装メモ:**
- テストファイルに共通ヘルパー `enum TestData` を作る: `pr(id:ci:review:)` / `issue(id:)` / `notification(id:)` / `snapshot(reviewRequested:myPRs:issues:notifications:)`。全引数にデフォルト値を持たせ、以降のタスクのテストで使い回す

**テストケース:**
- `testIsCIFailing`: failure/errorでtrue、success/pendingでfalse

- [ ] TDDサイクル実施
- [ ] コミット: `feat: scaffold Core package with domain models`

### Task 2: TokenProvider(gh auth token)

**Files:**
- Create: `Core/Sources/Core/Auth/CommandRunner.swift`
- Create: `Core/Sources/Core/Auth/TokenProvider.swift`
- Test: `Core/Tests/CoreTests/TokenProviderTests.swift`

**Interfaces:**

```swift
public enum CommandError: Error, Equatable { case executableNotFound }
public struct CommandFailure: Error, Equatable { public let exitCode: Int32; public let stderr: String }
public protocol CommandRunning: Sendable {
    func run(_ executable: String, _ arguments: [String]) async throws -> String  // stdout
}
public struct ProcessCommandRunner: CommandRunning  // Process + /usr/bin/env で実行
public enum TokenError: Error, Equatable { case ghNotInstalled; case notLoggedIn(String) }
public actor TokenProvider {
    public init(runner: any CommandRunning = ProcessCommandRunner())
    public func token(forceRefresh: Bool = false) async throws -> String
}
```

**実装メモ:**
- `ProcessCommandRunner`: `/usr/bin/env <executable> <args>` で起動。exit 127 → `CommandError.executableNotFound`、非0 → `CommandFailure`。`waitUntilExit` の前にパイプを読み切ること(大出力でデッドロックするため)
- `TokenProvider`: `gh auth token` の出力をtrimしてキャッシュ。`executableNotFound` → `.ghNotInstalled`、`CommandFailure` → `.notLoggedIn(stderr)`、空出力 → `.notLoggedIn`

**テストケース**(`FakeRunner`: 結果列を返すactorモック、呼び出し回数を記録):
- トークンをtrimして返し、2回目はキャッシュ(runner呼び出し1回)
- `forceRefresh: true` で再実行
- executableNotFound → `.ghNotInstalled`
- exit非0 → `.notLoggedIn(stderr)`

- [ ] TDDサイクル実施
- [ ] コミット: `feat: add TokenProvider backed by gh CLI`

### Task 3: GitHubClient: GraphQLでPR/issue取得

**Files:**
- Create: `Core/Sources/Core/GitHubClient/GitHubClient.swift`
- Test: `Core/Tests/CoreTests/GitHubClientTests.swift`

**Interfaces:**

```swift
public struct GitHubEndpoint: Sendable {
    public let graphQLURL: URL
    public let restBaseURL: URL
    public init(graphQLURL: URL, restBaseURL: URL)
    public static let dotCom: GitHubEndpoint  // api.github.com
}
public enum GitHubClientError: Error, Equatable {
    case unauthorized                    // 401
    case rateLimited(resetAt: Date?)     // 403/429, X-RateLimit-Reset から
    case http(status: Int)
    case graphQL([String])               // data が null で errors のみのとき
}
public struct ItemsResult: Equatable, Sendable {
    // nil = そのセクションの取得失敗(GraphQL部分エラー)。呼び出し側が前回値で補完する
    public let reviewRequested: [PullRequest]?
    public let myPRs: [PullRequest]?
    public let assignedIssues: [Issue]?
}
public struct GitHubClient: Sendable {
    public init(endpoint: GitHubEndpoint = .dotCom, session: URLSession = .shared,
                token: @escaping @Sendable () async throws -> String)
    public func viewerLogin() async throws -> String
    public func fetchItems() async throws -> ItemsResult
}
```

**実装メモ:**
- GraphQLクエリ(これをそのまま使う):

```graphql
query {
  reviewRequested: search(query: "is:open is:pr review-requested:@me", type: ISSUE, first: 30) {
    nodes { ...prFields }
  }
  myPRs: search(query: "is:open is:pr author:@me", type: ISSUE, first: 30) {
    nodes { ...prFields }
  }
  assignedIssues: search(query: "is:open is:issue assignee:@me", type: ISSUE, first: 30) {
    nodes {
      ... on Issue {
        id title url number updatedAt
        repository { nameWithOwner }
      }
    }
  }
}
fragment prFields on PullRequest {
  id title url number updatedAt isDraft
  repository { nameWithOwner }
  reviewDecision
  commits(last: 1) { nodes { commit { statusCheckRollup { state } } } }
}
```

- デコード: PRとissueのフィールドを全てoptionalで持つ共用 `Node` 構造体を使い、`id == nil` のノード(インラインフラグメント不一致の `{}`)は除外。`statusCheckRollup` null → `.none`、`reviewDecision` null → `.none`。JSONDecoderは `.iso8601`
- CIの状態はPR直下ではなく `commits(last: 1) → commit → statusCheckRollup.state` にある点に注意
- ステータス処理は共通関数 `checkStatus(_ response: URLResponse) throws` に切り出す(200/304は通す。Task 4でも使う)
- ヘッダ: `Authorization: Bearer <token>`、`Content-Type: application/json`

**テストケース**(`StubURLProtocol`: `nonisolated(unsafe) static var handler` を持つURLProtocolスタブ + `makeStubbedSession()` / `makeClient()` ヘルパーを同ファイルに定義):
- `viewerLogin` がloginをデコードする
- `fetchItems` が3セクション全てをデコードする(CIState/reviewDecisionのマッピング、rollup null → `.none` を含む)
- 部分エラー: `myPRs: null` + errorsあり → `items.myPRs == nil`、他セクションは非nil
- `data: null` + errors → `GitHubClientError.graphQL(["boom"])`
- 401 → `.unauthorized`
- 403 + `X-RateLimit-Reset: 1780000000` → `.rateLimited(resetAt: Date(timeIntervalSince1970: 1_780_000_000))`

- [ ] TDDサイクル実施
- [ ] コミット: `feat: add GitHubClient with GraphQL PR/issue fetching`

### Task 4: GitHubClient: RESTで通知取得(条件付きリクエスト)

**Files:**
- Create: `Core/Sources/Core/GitHubClient/Notifications.swift`(`extension GitHubClient`)
- Test: `Core/Tests/CoreTests/NotificationsTests.swift`

**Interfaces:**

```swift
public enum NotificationsResult: Equatable, Sendable {
    case notModified(pollInterval: Int?)
    case updated(items: [NotificationItem], lastModified: String?, pollInterval: Int?)
}
extension GitHubClient {
    public func fetchNotifications(ifModifiedSince: String?) async throws -> NotificationsResult
}
```

**実装メモ:**
- `GET {restBaseURL}/notifications`。ヘッダ: `Authorization: Bearer`、`Accept: application/vnd.github+json`、引数があれば `If-Modified-Since`
- 304 → `.notModified`。200 → デコードして `.updated`(`Last-Modified` / `X-Poll-Interval` ヘッダも返す)
- デコードは `.convertFromSnakeCase` + `.iso8601`。フィールド: `id, reason, updated_at, subject{title,url,type}, repository{full_name, html_url}`
- webURL導出: `subject.url`(API URL、例 `https://api.github.com/repos/o/r/pulls/12`)の末尾数値 + `subject.type` から `{html_url}/pull/12`(PullRequest)/ `{html_url}/issues/34`(Issue)を組み立てる。`subject.url` がnullや未知のtypeは `html_url`(リポジトリトップ)にフォールバック

**テストケース:**
- 200: 3件(PullRequest / Issue / subject.url がnullのCheckSuite)をデコードし、webURLがそれぞれ `/pull/12` / `/issues/34` / リポジトリトップになる。`lastModified` と `pollInterval` がヘッダから取れる。`If-Modified-Since` が未送信であること
- 304: 引数の `ifModifiedSince` がヘッダとして送信され、`.notModified(pollInterval: 120)` が返る

- [ ] TDDサイクル実施
- [ ] コミット: `feat: add REST notifications fetching with conditional requests`

### Task 5: SnapshotDiff: 差分イベント検出

**Files:**
- Create: `Core/Sources/Core/Polling/SnapshotDiff.swift`
- Test: `Core/Tests/CoreTests/SnapshotDiffTests.swift`

**Interfaces:**

```swift
public enum Event: Equatable, Sendable {
    case newReviewRequest(PullRequest)
    case ciFailed(PullRequest)
    case ciRecovered(PullRequest)
    case reviewApproved(PullRequest)
    case changesRequested(PullRequest)
    case newNotification(NotificationItem)
}
public enum SnapshotDiff {
    public static func events(old: Snapshot?, new: Snapshot) -> [Event]  // old == nil → []
}
```

**実装メモ(発火ルール):**
- `newReviewRequest`: newのreviewRequestedにあってoldにないid
- `ciFailed`: myPRsの同一idで「非失敗 → 失敗(`isCIFailing`)」。pending→failureも発火する(スペックの「成功→失敗」はCI失敗に気づくことが意図のため)
- `ciRecovered`: 「失敗 → success」。pending→successは発火しない
- `reviewApproved` / `changesRequested`: myPRsの同一idで `reviewDecision` が変化し、新値がapproved / changesRequestedのとき
- `newNotification`: newのnotificationsにあってoldにないid
- oldに存在しない新規PRはCI/レビューイベントを発火しない(newReviewRequestのみ対象)

**テストケース**(テーブル駆動: `(name, old, new, expected)` の配列で一括検証):
- 初回(old nil)は空
- 新レビュー依頼で発火 / 既存では発火しない
- CI: success→failure ○ / pending→failure ○ / failure→success は ciRecovered / pending→success ✕
- レビュー: →approved ○ / →changesRequested ○ / approved→approved ✕
- 新規PR自体はCI/レビューイベントなし
- 新着通知で発火、既存通知は発火しない

- [ ] TDDサイクル実施
- [ ] コミット: `feat: add snapshot diff event detection`

### Task 6: PollingService: tick実行とエラー処理

**Files:**
- Create: `Core/Sources/Core/Polling/PollingService.swift`
- Test: `Core/Tests/CoreTests/PollingServiceTests.swift`

**Interfaces:**

```swift
public protocol GitHubFetching: Sendable {
    func viewerLogin() async throws -> String
    func fetchItems() async throws -> ItemsResult
    func fetchNotifications(ifModifiedSince: String?) async throws -> NotificationsResult
}
extension GitHubClient: GitHubFetching {}

public enum TickError: Error, Equatable { case network; case auth; case rateLimited(until: Date?) }
public enum TickOutcome: Equatable { case updated(Snapshot, [Event]); case failed(TickError) }

public actor PollingService {
    public init(client: any GitHubFetching,
                refreshToken: @escaping @Sendable () async throws -> Void = {},
                now: @escaping @Sendable () -> Date = { Date() })
    public func tick() async -> TickOutcome
    public func effectiveInterval(userInterval: TimeInterval) -> TimeInterval  // max(user, X-Poll-Interval)
}
```

**実装メモ(tickの挙動、スペックのエラー処理仕様):**
- 内部状態: 前回スナップショット / 通知の `lastModified` / サーバの `pollInterval` / レート制限の `deferUntil`
- 正常系: fetchItems + fetchNotifications → 通知304なら前回リストを維持 → nilセクションは前回値で補完してSnapshot構築 → `SnapshotDiff.events(old:new:)` → 前回を更新して `.updated`
- `GitHubClientError.unauthorized` → `refreshToken()` を呼んで1回だけリトライ。それも失敗なら `.failed(.auth)`
- `.rateLimited(resetAt)` → `deferUntil` に記録し `.failed(.rateLimited)`。以降のtickは `now() < deferUntil` の間、APIを呼ばずに即 `.failed(.rateLimited)`
- その他のエラー → `.failed(.network)`。前回スナップショットは保持(復帰後の差分は失敗前と比較される)

**テストケース**(`MockClient`: 結果列を差し替え可能な `GitHubFetching` モック、呼び出し回数と受信した `ifModifiedSince` を記録):
- 2tick成功: 初回はイベントなし、2回目で `newReviewRequest`。`ifModifiedSince` が `[nil, "LM1"]` と送られる
- 304で前回通知を保持し、再通知しない
- 部分エラー(`myPRs: nil`)は前回値で補完
- ネットワークエラー → `.failed(.network)`、復帰後に失敗前との差分でイベントが出る
- 401 → refreshToken(1回)+リトライで成功、fetchItemsは計2回
- 401が2連続 → `.failed(.auth)`
- レート制限: reset前のtickはAPIを呼ばない(callCount据え置き)、`now` を進めると再開
- `effectiveInterval`: サーバ120秒 vs ユーザー60秒 → 120。ユーザー300秒 → 300

- [ ] TDDサイクル実施
- [ ] コミット: `feat: add PollingService with error handling and rate-limit deferral`

### Task 7: Notifier: イベント→通知内容の変換

**Files:**
- Create: `Core/Sources/Core/Notifier.swift`
- Test: `Core/Tests/CoreTests/NotifierTests.swift`

**Interfaces:**

```swift
public struct NotificationContent: Equatable, Sendable {
    public let title: String
    public let body: String
    public let url: URL?
}
public struct NotificationPrefs: Equatable, Sendable {
    public var reviewRequested: Bool   // デフォルト全て true
    public var ciFailure: Bool         // ciFailed と ciRecovered の両方を制御
    public var reviewDecision: Bool    // reviewApproved と changesRequested を制御
    public var newNotification: Bool
}
public enum Notifier {
    public static func contents(for events: [Event], prefs: NotificationPrefs) -> [NotificationContent]
}
```

**実装メモ:**
- タイトル: レビュー依頼 / CI失敗 / CI回復 / 承認されました / 修正リクエスト / 新着通知
- body: PR系は `"o/r#12 <title>"`、通知は `"o/r <title>"`。urlはPRの `url` / 通知の `webURL`
- prefsがfalseのイベントは出力しない(compactMap)

**テストケース:**
- 3イベント → 3件、タイトル・body・urlのマッピングを検証
- `ciFailure = false, reviewDecision = false` で該当4イベントが落ち、レビュー依頼だけ残る

- [ ] TDDサイクル実施
- [ ] コミット: `feat: add Notifier event-to-content mapping with prefs`

### Task 8: AppState

**Files:**
- Create: `Core/Sources/Core/AppState.swift`
- Test: `Core/Tests/CoreTests/AppStateTests.swift`

**Interfaces:**

```swift
public enum AppStatus: Equatable, Sendable {
    case settingUp; case ok; case networkError
    case authError(message: String); case rateLimited(until: Date?)
}
@Observable @MainActor public final class AppState {
    public var snapshot: Snapshot?
    public var lastUpdated: Date?
    public var status: AppStatus  // 初期値 .settingUp
    public var badgeCount: Int    // レビュー依頼数 + 未読通知数
    public var hasCIFailure: Bool // myPRs に isCIFailing がいるか
    public init()
}
```

**テストケース**(`@MainActor` テストクラス):
- 空で badgeCount 0 / hasCIFailure false。レビュー依頼2 + 通知1 + CI失敗PR1のsnapshotで badgeCount 3 / hasCIFailure true

- [ ] TDDサイクル実施
- [ ] コミット: `feat: add observable AppState`

### Task 9: アプリターゲットのscaffold(XcodeGen + MenuBarExtra)

**Files:**
- Create: `project.yml`
- Create: `App/GHMenubarApp.swift`

**Interfaces:**
- Consumes: なし(この時点では固定表示のみ)
- Produces: ビルド可能なアプリターゲット `GHMenubar`。Task 10〜12 がAppディレクトリにファイルを足していく

**実装メモ:**
- 前提確認: `xcodebuild -version` が通ること。`which xcodegen || brew install xcodegen`
- `project.yml`(これをそのまま使う):

```yaml
name: GHMenubar
options:
  bundleIdPrefix: com.tokibi
  deploymentTarget:
    macOS: "14.0"
packages:
  Core:
    path: Core
targets:
  GHMenubar:
    type: application
    platform: macOS
    sources: [App]
    dependencies:
      - package: Core
    info:
      path: App/Info.plist
      properties:
        LSUIElement: true          # Dockに出さない
        CFBundleDisplayName: GHMenubar
    settings:
      base:
        CODE_SIGN_IDENTITY: "-"    # ad-hoc署名(自分専用)
        SWIFT_VERSION: "5.9"
```

- `GHMenubarApp.swift`: `@main struct GHMenubarApp: App`。`MenuBarExtra("GHMenubar", systemImage: "tray.full") { Text("Hello") }` + `.menuBarExtraStyle(.window)` の最小構成
- ビルド: `xcodegen generate && xcodebuild -project GHMenubar.xcodeproj -scheme GHMenubar -configuration Debug -derivedDataPath build build`

**手動確認:**
- `open build/Build/Products/Debug/GHMenubar.app` でメニューバーにアイコンが出て、クリックでポップオーバーが開く。Dockにアイコンが出ない

- [ ] project.yml とアプリ最小構成を作成し、ビルドが通ることを確認
- [ ] 手動確認
- [ ] コミット: `feat: scaffold menu bar app target with XcodeGen`

### Task 10: AppController: 起動とポーリングループの結線

**Files:**
- Create: `App/AppController.swift`
- Create: `App/MenuBarLabel.swift`
- Modify: `App/GHMenubarApp.swift`

**Interfaces:**
- Consumes: `TokenProvider` / `GitHubClient` / `PollingService` / `AppState` / `Notifier` / `NotificationPrefs`(Task 2〜8 の公開API)
- Produces: `@MainActor final class AppController`(`let state = AppState()`、`func start()`)。`MenuBarLabel(state:)` ビュー。Task 11, 12 が `controller.state` を参照する

**実装メモ:**
- `AppController.start()`: Taskを起動し、(1) `TokenProvider.token()` → 失敗したら `state.status = .authError(手順メッセージ)` で終了 (2) `client.viewerLogin()` で疎通確認 (3) ポーリングループへ
- クライアント構築: `GitHubClient(endpoint: UserDefaultsのエンドポイント設定, session: URLSession(configuration: .ephemeral), token: { try await tokenProvider.token() })`。`PollingService(client:refreshToken:)` のrefreshTokenは `tokenProvider.token(forceRefresh: true)`
- ループ: `while !Task.isCancelled { tick → applyToState → Task.sleep(effectiveInterval(userInterval: UserDefaultsのpollInterval)) }`。`.failed(.auth)` でループを抜けて `.authError` 表示
- tick結果の反映: `.updated` → snapshot/lastUpdated/status更新 + `Notifier.contents` を通知プレゼンター(Task 12まではprintでよい)へ。`.failed` → statusのみ更新(スナップショットは保持)
- `MenuBarLabel`: `state.hasCIFailure` で `exclamationmark.triangle.fill`、通常は `tray.full`。`badgeCount > 0` なら `Image + Text("\(count)")` を並べる
- UserDefaultsキー: `pollInterval`(Double、デフォルト60)、`graphQLURL` / `restBaseURL`(String、デフォルトはdotCom)。キー名はTask 12の設定画面と共有するので `enum DefaultsKey { static let ... }` をAppControllerに定義

**手動確認:**
- 起動して1分待ち、実データがpollされている(lastUpdatedの更新やprint出力で確認)
- `gh auth logout` 状態で起動するとauthErrorになる(確認後 `gh auth login` で戻す)

- [ ] 実装しビルドが通ることを確認
- [ ] 手動確認
- [ ] コミット: `feat: wire polling loop into app via AppController`

### Task 11: PopoverView: 4セクションUI

**Files:**
- Create: `App/PopoverView.swift`
- Modify: `App/GHMenubarApp.swift`(MenuBarExtraの中身を差し替え)

**Interfaces:**
- Consumes: `AppState`(snapshot / lastUpdated / status)、各モデル
- Produces: `PopoverView(state:)`

**実装メモ:**
- 幅360・高さ最大480程度の `ScrollView`。ヘッダに「最終更新: N分前」(`Date.RelativeFormatStyle`)+ status非okのとき警告文(networkError: ⚠︎ / authError: 再ログイン手順 / rateLimited: 解除時刻)
- 4セクション: レビュー依頼 / 自分のPR / アサインissue / 通知。空セクションは「なし」を薄く表示
- PR行: CI状態アイコン(success: 緑checkmark.circle / failing: 赤xmark.circle / pending: 黄clock / none: なし)+ reviewDecisionアイコン(approved: 緑 / changesRequested: 橙)+ `o/r#12 タイトル`。isDraftはタイトルを薄く
- 行クリックで `NSWorkspace.shared.open(url)`(通知行は `webURL ?? リポジトリURL`)
- フッタに「設定...」ボタン(`SettingsLink`)と「終了」ボタン(`NSApplication.shared.terminate`)

**手動確認:**
- 実アカウントで4セクションが表示され、行クリックでブラウザが開く。ネットワークを切ると警告表示に変わり、復帰で戻る

- [ ] 実装しビルドが通ることを確認
- [ ] 手動確認
- [ ] コミット: `feat: add popover UI with four sections`

### Task 12: macOS通知と設定画面

**Files:**
- Create: `App/UserNotificationPresenter.swift`
- Create: `App/SettingsView.swift`
- Modify: `App/AppController.swift`(printをUserNotificationPresenterに差し替え、NotificationPrefsをUserDefaultsから構築)
- Modify: `App/GHMenubarApp.swift`(`Settings { SettingsView() }` scene追加)

**Interfaces:**
- Consumes: `NotificationContent` / `NotificationPrefs` / `AppController.DefaultsKey`
- Produces: `UserNotificationPresenter`(`func requestAuthorization()`、`func present(_ content: NotificationContent)`)、`SettingsView`

**実装メモ:**
- `UserNotificationPresenter`: `UNUserNotificationCenter` のラッパー。起動時に `.alert, .sound` を要求。`present` は `UNMutableNotificationContent`(userInfoにURL文字列)+ 即時トリガー。`UNUserNotificationCenterDelegate` の `didReceive` でuserInfoのURLを `NSWorkspace.shared.open`
- `SettingsView`: `Form` + `@AppStorage`。(1) ポーリング間隔Picker: 30秒/1分/5分 (2) 通知トグル4つ: レビュー依頼/CI失敗/承認・要修正/新着通知(キー: `notifyReviewRequested` 等、デフォルトtrue) (3) エンドポイント2つのTextField(変更は次回起動で反映、と注記) (4) ログイン時に自動起動Toggle: `SMAppService.mainApp.register()/unregister()`
- `AppController`: `NotificationPrefs` を毎tick UserDefaultsから構築(設定変更を即反映)

**手動確認:**
- 初回起動で通知許可ダイアログが出る。自分のテストリポジトリでPRにレビュー依頼を付けて通知が届き、クリックでPRページが開く
- 設定画面で通知OFFにするとそのイベントで通知が来ない。自動起動ONで `SMAppService` のstatusがenabledになる

- [ ] 実装しビルドが通ることを確認
- [ ] 手動確認
- [ ] コミット: `feat: add macOS notifications and settings window`

---

## Self-Review チェック済み事項

- スペックの全要件(4監視対象・通知設定・gh認証・エンドポイント注入・エラー処理4種・設定4項目・自動起動)にタスクの対応がある
- スペックの「CI状態が変化した(成功→失敗、失敗→成功)」は、pending→failureも発火する形に意図を汲んで具体化した(Task 5に明記)
- viewerLoginはスペック通り起動時の疎通確認に使う(検索クエリは `@me` で完結するため表示用途はYAGNIで省いた)
