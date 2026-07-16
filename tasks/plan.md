# Implementation Plan: gh-menubar

Spec: `SPEC.md` / タスク詳細: `tasks/todo.md`

## Overview

ロジックをローカルSwift Package `Core` に集約して `swift test` で検証し、アプリターゲットは `MenuBarExtra` でCoreの `@Observable` 状態を表示するだけの薄いUI層とする。データ取得はGraphQL(PR/issue)+ REST(通知)のハイブリッドで毎tick 2リクエスト。前回スナップショットとの差分からイベントを検出し、ユーザー設定に従ってmacOS通知に流す。

## Architecture Decisions

- **Core(ローカルSwift Package)+ 薄いAppターゲット**: `swift test` でXcodeなしにテストでき、UIとロジックの境界がパッケージ境界として強制される。App層はテスト対象外(手動確認)にできる
- **GraphQL + REST のハイブリッド**: PR/issueはGraphQLのエイリアスで3検索を1クエリに束ね、CI結果・レビュー状態まで1リクエストで取る。通知はGraphQL未対応のためREST。却下した代替案: RESTのみ(Search APIはCI/レビュー状態を返さず、PRごとの追加リクエストでレート制限に当たる)、gh CLIサブプロセスでのデータ取得(起動オーバーヘッドと出力形式依存が常駐ポーリングに不向き。トークン取得のみに限定)
- **通知APIは条件付きリクエスト**: `If-Modified-Since` で304ならレート制限を消費しない。`X-Poll-Interval` を尊重(ユーザー設定との大きい方)
- **認証は `gh auth token`**: Keychainや独自OAuthを持たず、既存のgh CLI認証に相乗り。トークンはメモリ保持のみ
- **依存はすべてinit注入**(エンドポイント / トークン取得 / 時刻 / プロセス実行 / URLSession): テスト容易性とGHES対応の布石
- **XcodeGen**: xcodeprojを生成物にしてgit管理外に保つ
- **Swift 6.3 / strict concurrency**: 状態保持コンポーネントは `actor`、境界を跨ぐ型は `Sendable`、UI状態は `@MainActor`

## 主要コントラクト

実装時はこのシグネチャを正とする(逸脱はAsk first)。

```swift
// Models.swift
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
    // let: id, title, url, repository, number, updatedAt
public struct NotificationItem: Equatable, Identifiable, Sendable
    // let: id, title, repository, reason, updatedAt, webURL: URL?
public struct Snapshot: Equatable, Sendable
    // var: reviewRequested: [PullRequest], myPRs: [PullRequest],
    //      assignedIssues: [Issue], notifications: [NotificationItem]

// Auth/
public protocol CommandRunning: Sendable {
    func run(_ executable: String, _ arguments: [String]) async throws -> String  // stdout
}
public enum CommandError: Error, Equatable { case executableNotFound }
public struct CommandFailure: Error, Equatable { public let exitCode: Int32; public let stderr: String }
public enum TokenError: Error, Equatable { case ghNotInstalled; case notLoggedIn(String) }
public actor TokenProvider {
    public init(runner: any CommandRunning = ProcessCommandRunner())
    public func token(forceRefresh: Bool = false) async throws -> String
}

// GitHubClient/
public struct GitHubEndpoint: Sendable {
    public let graphQLURL: URL; public let restBaseURL: URL
    public static let dotCom: GitHubEndpoint
}
public enum GitHubClientError: Error, Equatable {
    case unauthorized                    // 401
    case rateLimited(resetAt: Date?)     // 403/429, X-RateLimit-Reset から
    case http(status: Int)
    case graphQL([String])               // data null + errors のとき
}
public struct ItemsResult: Equatable, Sendable {
    // nil = そのセクションの取得失敗(GraphQL部分エラー)。呼び出し側が前回値で補完
    public let reviewRequested: [PullRequest]?
    public let myPRs: [PullRequest]?
    public let assignedIssues: [Issue]?
}
public enum NotificationsResult: Equatable, Sendable {
    case notModified(pollInterval: Int?)
    case updated(items: [NotificationItem], lastModified: String?, pollInterval: Int?)
}
public struct GitHubClient: Sendable {
    public init(endpoint: GitHubEndpoint = .dotCom, session: URLSession = .shared,
                token: @escaping @Sendable () async throws -> String)
    public func viewerLogin() async throws -> String
    public func fetchItems() async throws -> ItemsResult
    public func fetchNotifications(ifModifiedSince: String?) async throws -> NotificationsResult
}

// Polling/
public enum Event: Equatable, Sendable {
    case newReviewRequest(PullRequest)
    case ciFailed(PullRequest); case ciRecovered(PullRequest)
    case reviewApproved(PullRequest); case changesRequested(PullRequest)
    case newNotification(NotificationItem)
}
public enum SnapshotDiff {
    public static func events(old: Snapshot?, new: Snapshot) -> [Event]  // old == nil → []
}
public protocol GitHubFetching: Sendable {  // GitHubClient が適合。テストでモック
    func viewerLogin() async throws -> String
    func fetchItems() async throws -> ItemsResult
    func fetchNotifications(ifModifiedSince: String?) async throws -> NotificationsResult
}
public enum TickError: Error, Equatable { case network; case auth; case rateLimited(until: Date?) }
public enum TickOutcome: Equatable, Sendable { case updated(Snapshot, [Event]); case failed(TickError) }
public actor PollingService {
    public init(client: any GitHubFetching,
                refreshToken: @escaping @Sendable () async throws -> Void = {},
                now: @escaping @Sendable () -> Date = { Date() })
    public func tick() async -> TickOutcome
    public func effectiveInterval(userInterval: TimeInterval) -> TimeInterval  // max(user, X-Poll-Interval)
}

// Notifier.swift
public struct NotificationContent: Equatable, Sendable { public let title: String; public let body: String; public let url: URL? }
public struct NotificationPrefs: Equatable, Sendable {
    public var reviewRequested: Bool   // デフォルト全て true
    public var ciFailure: Bool         // ciFailed / ciRecovered を制御
    public var reviewDecision: Bool    // reviewApproved / changesRequested を制御
    public var newNotification: Bool
}
public enum Notifier {
    public static func contents(for events: [Event], prefs: NotificationPrefs) -> [NotificationContent]
}

// AppState.swift
public enum AppStatus: Equatable, Sendable {
    case settingUp; case ok; case networkError
    case authError(message: String); case rateLimited(until: Date?)
}
@Observable @MainActor public final class AppState {
    public var snapshot: Snapshot?
    public var lastUpdated: Date?
    public var status: AppStatus            // 初期値 .settingUp
    public var reviewRequestedCount: Int    // レビュー依頼数(メニューバー表示用)
    public var unreadNotificationCount: Int // 未読通知数(メニューバー表示用)
    public var hasCIFailure: Bool           // myPRs に isCIFailing がいるか
}
// 注: 当初あった badgeCount(合算)は2026-07-16のマルチカラム化でセクション別件数に置き換え
```

## データフロー

### 起動時(1回)

1. `TokenProvider` が `gh auth token` を実行(失敗時はポップオーバーにセットアップ案内)
2. `viewerLogin()`(GraphQL `viewer { login }`)で疎通確認
3. ポーリングループ開始

### ポーリング(毎tick)

**1本目: GraphQL**(このクエリをそのまま使う):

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

注意: CI状態はPR直下ではなく `commits(last: 1) → commit → statusCheckRollup.state`。null → `.none`。各セクション最大30件、ページネーションなし。

**2本目: REST `GET /notifications`**(未読のみ)。`If-Modified-Since` 条件付きリクエストで304ならレート制限を消費しない。webURL導出: `subject.url`(API URL)の末尾数値 + `subject.type` から `{html_url}/pull/N` / `{html_url}/issues/N` を組み立て、nullや未知typeはリポジトリトップにフォールバック。

### 差分イベントの発火ルール(SnapshotDiff)

- `newReviewRequest`: newのreviewRequestedにあってoldにないid
- `ciFailed`: myPRsの同一idで「非失敗 → 失敗(`isCIFailing`)」。pending→failureも発火(CI失敗に気づくことが目的)
- `ciRecovered`: 「失敗 → success」のみ。pending→successは発火しない
- `reviewApproved` / `changesRequested`: myPRsの同一idで `reviewDecision` が変化し、新値がその値のとき
- `newNotification`: newのnotificationsにあってoldにないid
- 初回(old == nil)はイベントなし。oldに存在しない新規PRはCI/レビューイベントを発火しない

### エラー処理(PollingService.tick)

| エラー | 挙動 |
|---|---|
| 401 | `refreshToken()` を呼んで1回だけリトライ。再失敗で `.failed(.auth)` |
| 403/429 | `X-RateLimit-Reset` を `deferUntil` に記録。以降のtickは `now() < deferUntil` の間APIを呼ばず即 `.failed(.rateLimited)` |
| GraphQL部分エラー | nilセクションを前回値で補完してSnapshot構築 |
| その他(ネットワーク等) | `.failed(.network)`。前回スナップショットは保持(復帰後は失敗前と比較して差分検出) |

## Task List

### Phase 1: Core基盤(データ取得まで)

- [x] Task 1: Coreパッケージscaffoldとドメインモデル
- [x] Task 2: TokenProvider(gh auth token)
- [x] Task 3: GitHubClient — GraphQLでPR/issue取得
- [x] Task 4: GitHubClient — RESTで通知取得(条件付きリクエスト)

### Checkpoint 1: データ取得基盤

- [ ] `cd Core && swift test` 全件パス
- [ ] (任意)実トークンでGraphQLクエリを投げてスキーマ想定(statusCheckRollupの位置等)を実データ確認

### Phase 2: 監視ロジック(アプリの核)

- [x] Task 5: SnapshotDiff — 差分イベント検出
- [x] Task 6: PollingService — tick実行とエラー処理
- [x] Task 7: Notifier — イベント→通知内容の変換
- [x] Task 8: AppState — @Observableなアプリ状態

### Checkpoint 2: Core完成

- [ ] `cd Core && swift test` 全件パス
- [ ] SPEC.mdのエラー処理要件(ネットワーク/認証/レート制限/部分エラー)に対応するテストが存在する
- [ ] 人間レビュー: App層に進む前に確認。**Xcode本体のインストールが完了していること**

### Phase 3: App層(要Xcode)

- [x] Task 9: アプリターゲットscaffold(XcodeGen + MenuBarExtra)
- [x] Task 10: AppController — 起動とポーリングループの結線
- [x] Task 11: PopoverView — 4セクションUI
- [x] Task 12: macOS通知と設定画面

### Checkpoint 3: 完成

- [ ] SPEC.mdのSuccess Criteriaを全て手動確認
- [ ] 人間レビュー

### Phase 4: ポップオーバー一覧性改善(2026-07-16追加)

SPEC.mdの「一覧性」「メニューバー表示」要件に対応する。

- [x] Task 13: AppState — セクション別件数への置き換え(badgeCount廃止)
- [ ] Task 14: 3列ポップオーバーとメニューバーのセクション別表示

### Checkpoint 4: 一覧性改善

- [ ] `cd Core && swift test` 全件パス
- [ ] ポップオーバーが3列表示され、スクロールなしで全セクションの件数・状態が見える(ユーザー確認)
- [ ] メニューバーにレビュー依頼数・通知数・CI警告が表示される(ユーザー確認)

## Risks and Mitigations

| Risk | Impact | Mitigation |
|---|---|---|
| Xcode本体が未インストール(Phase 3がビルド不能) | High | Phase 1〜2はCLTのみで進む。Phase 2の間にXcodeをインストールし `xcode-select -s` を切り替える。Checkpoint 2でゲート |
| GraphQLスキーマの想定違い(statusCheckRollupの位置、search nodesの型) | Med | クエリをplanに固定し、Checkpoint 1で実データ確認。デコードは全フィールドoptionalの共用Nodeで壊れにくくする |
| Swift 6 strict concurrencyのコンパイルエラー | Low | 設計段階から actor / Sendable / @MainActor 前提。問題が出た箇所はテストで挙動を固定してから直す |
| レート制限(Search API 30req/分) | Low | GraphQL 1本に束ねて毎分1クエリ。通知は条件付きリクエストで304はカウント外 |
| MenuBarExtra(.window)の細かい挙動(SettingsLink等) | Low | App層は手動確認タスクで検証。代替(NSStatusItem直叩き)は最後の手段 |

## Open Questions

なし。
