# Implementation Plan: Patrol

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
- [x] Task 14: 3列ポップオーバーとメニューバーのセクション別表示

### Checkpoint 4: 一覧性改善

- [x] `cd Core && swift test` 全件パス
- [x] 2列レイアウト・メニューバー表示のユーザー確認(2026-07-16。3列は途中で2列に変更)

### Phase 5: カスタムセクション(2026-07-16追加)

SPEC.mdの「カスタムセクション」要件に対応する。固定3セクションをユーザー定義セクション(名前+検索クエリ+通知3トグル+バッジトグル、最大10個)に置き換える。

- [x] Task 15: SectionConfig / WorkItem / SectionConfigStore(Core)
- [x] Task 16: GitHubClient — 動的セクションクエリ(Core)
- [x] Task 17: Snapshot/SnapshotDiff の一般化(Core)※17〜19はSnapshot再定義が全体に波及するため1コミットに統合
- [x] Task 18: PollingService — 動的セクションと定義変更抑制(Core)
- [x] Task 19: Notifier / AppState の一般化(Core)
- [x] Task 20: SectionQueryForm — フォーム⇄クエリ変換(Core)
- [x] Task 21: App — 動的セクションの表示(AppController / PopoverView / MenuBarLabel)
- [x] Task 22: App — 設定画面のセクションエディタ

### Phase 6: セクションアイコンとメニューバーの個別表示(2026-07-16追加)

- [x] Task 23: SectionConfig.symbolName + AppState.badgeSegments(Core)
  - `SectionConfig` に `symbolName: String`(デフォルト "tray.full")。旧保存データ(キーなし)はデコード時にデフォルト補完
  - プリセットに個別アイコン(eye / paperplane / smallcircle.filled.circle)
  - `AppState.badgeCount` を `badgeSegments: [BadgeSegment]`(symbolName+count、includeInBadgeのセクションを設定順)に置き換え
- [x] Task 24: App — アイコンピッカーとセクション別メニューバー(App)
  - エディタにSF Symbolパレット(固定16種程度)のピッカー
  - MenuBarLabel: バッジ対象セクションごとに アイコン+件数 を並べる(+ベル通知数、CI警告)
  - セクション一覧・ポップオーバーのゾーンヘッダにもアイコン表示

### Checkpoint 5: カスタムセクション完成

- [x] `cd Core && swift test` 全件パス(49テスト)
- [ ] プリセット3セクションが従来同等に動く(ユーザー確認)
- [ ] `label:need_review` セクションを実際に作り、想定通り動く(ユーザー確認)

### Phase 7: グローバルショートカット(2026-07-16追加)

SPEC.mdの「グローバルショートカット」要件に対応する。App層のみの変更でCoreは触らない。

- [ ] Task 25: KeyboardShortcuts導入と設定画面の録画欄(App)
- [ ] Task 26: ホットキーでポップオーバーをトグル(App)

### Checkpoint 6: グローバルショートカット完成

- [ ] `cd Core && swift test` 全件パス(既存テストに影響なし)
- [ ] ショートカット登録→他アプリ使用中に開閉、解除→無反応、未設定→従来動作(ユーザー確認)

### Phase 8: ペイン幅のリサイズ(2026-07-16追加)

SPEC.mdの「表示」要件(幅リサイズ)に対応する。App層のみの変更でCoreは触らない。

- [x] Task 27: ドラッグでのペイン幅・全体幅リサイズ(App)
- [x] Task 28: ペイン幅の独立モデルへの転換(App)
- [x] Task 29: 初回ドラッグ不発の修正 — acceptsFirstMouse(App)※効果なし、Task 30-31で再調査
- [ ] Task 30: ドラッグ不発の計測 — ハンドルへのログ仕込みと再現(App)
- [ ] Task 31: 計測結果に基づく修正(App)

### ドラッグ不発の診断結果(Task 30、2026-07-17実施)

計測ログの決定的事実: **不発時も `hitTest` はハンドルを返している(ウィンドウはキー・アプリはアクティブ)のに、
`mouseDown` がビューに一度も届かない**。成功時は hitTest → mouseDown → mouseDragged が揃う。

- H1(隣接NSScrollViewによる遮蔽)は**否定** — hitTestは到達している
- H3(アクティベーション)は**否定** — key=true / active=true で発生
- **H2が確定**: NSHostingViewがルートに張るジェスチャ認識器(.draggable / onTapGesture /
  dropDestination等)がウィンドウ分配の過程でmouseDownを奪っている

修正(Task 31): `NSEvent.addLocalMonitorForEvents` で左マウスイベントをウィンドウ分配**前**に
捕まえ、ハンドル領域内のmouseDownとそれに続くドラッグ列を消費して自前処理する。
認識器と構造的に競合しない(右クリックメニューで実績のある手法)。

### Checkpoint 7: リサイズ完成

- [x] 各境界・ウィンドウ左右端のドラッグで幅が変わり、再起動後も維持される(ユーザー確認 2026-07-17)
- [x] 通知ペインのトグルで他ペインの幅が変わらない(ユーザー確認 2026-07-17)
- [x] 初回ドラッグ不発の解消(ユーザー確認 2026-07-17。mainへマージ済み)

### Phase 9: セクション別APIホスト — GitHub.com/GHES併用(2026-07-17追加)

SPEC.mdで先送りにしていたGHES実対応。アプリ全体で1組だったエンドポイント設定を、
名前付きホスト一覧(設定画面で管理)+セクションごとのホスト選択に置き換える。
決定事項(ユーザー確認済み): ホストはホスト名のみ入力しURLは規約で導出 /
通知は全ホスト分を統合表示 / エラー(認証・障害・レート制限)はホスト単位で分離。

- [x] Task 32: GitHubHost + HostStore — ホスト定義とURL導出(Core)
- [x] Task 33: SectionConfig.hostID / NotificationItemのホスト帰属(Core)
- [x] Task 34: TokenProvider — ホスト別トークン(Core)
- [x] Task 35: PollingService — ホスト別セクション取得とエラー分離(Core)
- [x] Task 36: PollingService — 通知のマルチホスト統合(Core)
- [x] Task 37: AppController — ホスト別クライアント結線と既読ルーティング(App)
- [x] Task 38: 設定画面 — ホスト一覧エディタ(App)
- [x] Task 39: セクションエディタ — ホスト選択(App)
- [x] Task 40: ホスト障害の可視化 — Snapshot.hostIssues とバナー表示(Core + App)

### Checkpoint 8: マルチホスト完成

- [x] `cd Core && swift test` 全件パス(83テスト)
- [x] ホスト未追加(github.comのみ)で従来と完全に同一挙動(ユーザー確認 2026-07-17)
- [x] GHESホストを追加し、GHES向けセクションと通知の統合表示が動く(ユーザー確認 2026-07-17。github.sakura.codes 併用で運用開始)
- [x] GHES側に到達できなくてもgithub.com側のセクション・通知が動き続ける(ユーザー確認 2026-07-17。GlobalProtect切断時の実挙動で確認 → 障害可視化のTask 40-41を追加実施)

### Phase 11: 変更タイムライン(2026-07-17追加)

SPEC.mdの「変更タイムライン」要件に対応する。`SnapshotDiff` が検知済みのPR/issue系イベント
(新規マッチ / CI失敗 / CI回復 / 承認 / 要修正)を永続化し、第4ペインとして新しい順に表示する。
通知ペインとは独立トグルで同時表示できる。※Phase 10はtodo.mdのみ(出荷前レビューの修正束)

- [x] Task 49: TimelineEvent + TimelineStore — イベント履歴の永続化(Core)
- [x] Task 50: AppController — タイムライン記録の結線(App)
- [x] Task 51: PopoverView — タイムラインペインとレールトグル(App)

### Checkpoint 10: 変更タイムライン完成

- [x] `cd Core && swift test` 全件パス(120テスト)
- [x] 実イベント(例: CI失敗)がタイムラインに新しい順で並び、行クリックで該当ページが開く(ユーザー確認 2026-07-17)
- [x] 再起動後も履歴が残り、全クリアで空になる(ユーザー確認 2026-07-17)

### Phase 12: 通知まわりの整理 — ホスト別設定と通知欄グルーピング(2026-07-17追加)

SPEC.mdの通知系の変更に対応する。決定事項(ユーザー確認済み): メニューバーのベル表示は
ホスト別トグルに一本化(全体トグルなし、全ホストOFFでベルごと非表示)/ ポーリング間隔は
ホスト別に完全移行(全体設定は廃止・移行)/ 通知欄は2ホスト以上でホスト別グループ+
アコーディオン(**0件のホストも見出しを出す**)。
Phase 10で見送った `effectiveInterval` のホスト別スケジューリングの後続でもある。

- [ ] Task 52: GitHubHost.pollInterval / includeInBadge + HostStoreのdotCom設定保持(Core)
- [ ] Task 53: PollingService — ホスト別スケジューリング(Core)
- [ ] Task 54: AppState.menuBarNotificationCount + MenuBarLabelの条件表示(Core + App)
- [ ] Task 55: AppController — nextTickDelayループと旧pollInterval移行(App)
- [ ] Task 56: 設定画面 — ホスト行の間隔Picker・件数トグル、全体Picker削除(App)
- [ ] Task 57: 通知欄のホスト別グループとアコーディオン(App)

### Checkpoint 11: 通知まわりの整理完成

- [ ] `cd Core && swift test` 全件パス
- [ ] ホストの件数トグルOFFでメニューバーの件数から除外、全OFFでベル非表示(ユーザー確認)
- [ ] 2ホスト以上で通知欄がグループ表示され、折りたたみが再起動後も維持される(ユーザー確認)
- [ ] ホスト別間隔(例: github.com 1分、GHES 5分)がそれぞれ独立に効く(ユーザー確認)

## Phase 18 設計メモ: 通知系統の廃止 — コメント差分検出への置き換え(2026-07-28追加)

SPEC.md「コメント検出」に対応する。GitHub未読通知(REST)の監視を廃止し、
フィルタにマッチ中のPR/issueの「新しいコメント」をGraphQL検索レスポンス内の
差分検出で置き換える。ウォッチ中リポジトリの活動・state_change・security_alert等、
検索で表現できない通知は対象外とする(ユーザー決定: 不要)。
解説は `docs/event-pipeline.md`「コメントの検出」を正とする。

### Architecture Decisions

- **2ストリームの最新コメント**: 会話コメント(`comments(last: 1)`)と、PRのみ
  レビュー提出(`reviews(last: 1)`、state=COMMENTEDのみ)。GitHubのデータモデルでは
  まとめコメント・インラインスレッドへの返信は会話コメントに現れず、
  暗黙のCOMMENTEDレビューとして `reviews` に積まれるため、この2本の線形な窓で
  実用上のコメント活動を覆える。`reviewThreads` の走査(スレッドは作成順で
  最新の返信を小さい窓で特定できない)は意図して採らない
- **自分のコメントは`viewerDidAuthor`で抑制**: ログイン名の取得・突き合わせを
  一切せず、GraphQLのフィールドに判定を任せる(マルチホストでも正しい)
- **発火は「既知アイテムの最新コメントid変化」**: 初回マッチはnewMatchのみ。
  両ストリーム同時変化は`createdAt`の新しい方1件に集約。tick間の複数コメントも
  最新1件に集約(粒度の選択であり取りこぼしではない)
- **チャンネルに4つ目のトグル `notifyOnNewComment`(既定OFF)**: 既存保存データは
  キーなし→OFFでデコードされる。旧・ホスト単位の新着通知トグルは移行せず廃止
  (ユーザー決定: 欲しいチャンネルで明示的にオンにする)
- **TimelineEventの`.notification` kindは残置**: 何も生成しなくなるが、
  保存済み履歴のデコード・表示(チャンネル横断)は上限200件で入れ替わるまで維持する。
  kindを消すと配列全体のデコードが失敗し履歴が全消失するため
- **追加→削除の段階順**: コメント検出(91-94)を旧系統と共存させてから
  通知系統を削除(95-97)し、各タスク完了時点のコンパイル可能性を保つ(Phase 16と同じ方針)

### 主要コントラクト

```swift
// Models.swift 追加
public struct LatestComment: Equatable, Sendable {
    public let id: String        // コメント/レビューのGraphQL global id
    public let author: String
    public let excerpt: String   // bodyTextをクライアント側で~200字に切り詰め
    public let url: URL?         // コメント位置(アンカー付き)
    public let isMine: Bool      // viewerDidAuthor
    public let createdAt: Date   // 両ストリーム同時変化時の新しい方の選択に使う
}
// PullRequest: latestComment(会話) / latestCommentedReview(COMMENTEDレビュー) を追加
// Issue: latestComment を追加

// Event 追加
case newComment(section: SectionConfig, item: WorkItem, comment: LatestComment)

// SnapshotDiff: 同一基準・既知アイテムで、どちらかのストリームの最新idが変化し、
// 新しい値が非nilかつ !isMine のとき発火。両方変化はcreatedAtの新しい方1件

// ChannelConfig 追加
public var notifyOnNewComment: Bool   // デコード: キーなし→false

// Notifier: newComment → notifyOnNewComment。EmissionKey.Kindにも追加(チャンネル内重複排除)
// タイトルは「新しいコメント」、本文は "repo#num 投稿者: 抜粋"

// TimelineEvent.Kind 追加: newComment(commentAuthor/commentExcerptを再利用、url=コメント位置)

// 削除(Task 95-97):
// GitHubClient.fetchNotifications / NotificationsResult / NotificationItem /
// Snapshot.notifications / Event.newNotification / SnapshotDiffの通知検出 /
// PollingServiceの通知取得レッグ+コメント詳細の充填(enrich)+条件付きリクエスト状態 /
// Notifierの newNotificationEnabledHostIDs / GitHubHost.notifyOnNewNotification
```

### Risks and Mitigations

| Risk | Impact | Mitigation |
|---|---|---|
| 「スレッド返信が暗黙のCOMMENTEDレビューになる」が実データで崩れる | Med | Checkpoint 16に実データ確認を含める。崩れてもまとめコメント検出までは確実に動く |
| comments/reviewsのネスト追加でGraphQLコストが上がる | Low | 入れ子1段×last:1のみ(10フィルタ×30件×2ストリーム)。コスト計算上は数ポイント |
| 通知トグル既定OFFにより移行直後はコメントのmacOS通知が来ない | Low | 意図した挙動(ユーザー決定)。Checkpoint 16の手順にチャンネルでのオン設定を含める |
| 旧`.notification`行の残存表示とreason表示コードの残置 | Low | 表示専用のレガシーとして明示コメントを残す。将来のcleanup taskで削除 |
| GHESのGraphQLスキーマ差異(viewerDidAuthor等の未実装) | Med | フィールド欠落はデコードでnil→コメント検出だけ無効化され、他機能は無傷になるよう全フィールドoptionalの共用Nodeで受ける |

## Phase 17 設計メモ: チャンネルスコープ化 — 最上位ナビと表示スコープの導入(2026-07-27追加)

SPEC.md「チャンネル」「表示」「アクティビティ」の書き換えに対応する。
Phase 16 の「チャンネル=出口」を保ちつつ、サイドバーの最上位ナビゲーションと
パネル内表示のスコープ軸としてチャンネルを昇格させる。
フィルタは必ず1チャンネルに所属し(未所属を廃止)、フィード・アクティビティは
選択中チャンネルにスコープされる。概念の解説は `docs/queries-and-channels.md`、
UIの詳細は `.interface-design/system.md`。

### Architecture Decisions

- **`SectionConfig.channelID` を non-optional 化**: 旧 `UUID?` → `UUID`。
  後方互換デコードで nil / キーなしを「通知なし」チャンネル(規定)へ寄せる。
  Phase 16 の「未所属=nil」から一段進めて構造で禁止し、UIから nil 表現を消す
- **「通知なし」規定チャンネル**: `ChannelConfig.mutedChannel` を定数として追加し、
  `ChannelConfigStore.load()` の正規化で default とともに補完する。
  普通のチャンネルとして扱う(改名・設定変更・削除可能)。削除された場合は
  存在しないID参照になり、次回起動の正規化で default へ寄せ直される
- **選択中チャンネルは AppState に置く**: `selectedChannelID: UUID?` を持たせて
  UserDefaults に永続化。起動時に復元、メニューバーのチャンネル別クリックで上書き。
  存在しないIDは default にフォールバックする
- **表示スコープは記録層と独立**: Core の Notifier / SnapshotDiff / TimelineStore は
  スコープを知らない。フィルタリングはUI層の派生プロパティで行う
  (`AppState.timelineEvents(inChannel:)` / `AppState.filterConfigs(inChannel:)`)
- **TimelineEvent にチャンネルをスナップショット**: `channelID: UUID?` / `channelName: String?`
  を追加(旧データは nil = 「不明」帰属)。過去イベントを後から動かないようにする。
  旧データは選択中チャンネルにマッチしないので自然と非表示になる。上限200件のため
  数日で新方式のイベントに置き換わる
- **サイドバーはチャンネル最上位、常に展開**: Phase 16追補の `collapsedSidebarChannels` は
  廃止(選択が絞り込みの主軸になり、折りたたみは意味を失う)。チャンネル行と
  フィルタ行の役割を明確に分ける: **チャンネル行**=スコープ選択、**フィルタ行**=
  フィード列へのスクロールトリガー(表示スコープは変えない)
- **フィルタ追加は各チャンネル行ホバーの「+」**: 「フィード」見出しの+ボタンを移設。
  追加されたフィルタはそのチャンネル所属で作成される(所属を選ばせる工程を省略)
- **複数ホスト時のホスト別グループ表示は撤去**: サイドバー最上位はチャンネル。
  ホスト情報はフィルタ行の補助情報(既存のホスト障害グレー警告アイコン)に閉じる

### 主要コントラクト

```swift
// Channels.swift 追加
extension ChannelConfig {
    /// 「通知なし」規定チャンネル。id固定(UUID直書き)。
    /// 通知OFF・メニューバー表示OFF。改名・設定変更・削除可能。
    public static let mutedChannel: ChannelConfig
}

// ChannelConfigStore.load() の正規化(追加)
// - defaultChannel が無ければ先頭に補完(既存)
// - mutedChannel が無ければ末尾に補完(新規)
// - 表示オン1つ以上を保証(既存。mutedChannel は表示オフのまま)

// Sections.swift 変更
public var channelID: UUID   // 旧: UUID?
// Codable: キーなし・null は mutedChannel.id へ寄せる(後方互換)
// presets: レビュー依頼=default、他2つ=mutedChannel

// Timeline.swift 変更
public struct TimelineEvent {
    public var channelID: UUID?      // 追加。記録時点のスナップショット
    public var channelName: String?  // 追加。改名・削除に耐える
    // 旧データはこの2つが nil でデコード可能(後方互換)
}

// AppState.swift 変更
@Observable @MainActor public final class AppState {
    public var selectedChannelID: UUID?  // 追加。永続化キー "selectedChannelID"
    public func setSelectedChannel(_ id: UUID?)  // fallback: 存在しないIDは default に寄せる
    public func filterConfigs(inChannel: UUID) -> [SectionConfig]
    public func timelineEvents(inChannel: UUID?) -> [TimelineEvent]
    // 選択がnil = default チャンネルにフォールバック
}
```

### App層

- **PopoverView サイドバー再構築**:
  - 見出しは「フィルタ」に改名(現行「フィード」から。中央ペインの「フィード」と役割分離)
  - チャンネルは常に展開表示。行構造: シェブロン(装飾)+ アイコン + 名前 + Spacer +
    ホバー時「+」。行全体クリックでそのチャンネルを選択(`selectedChannelID` 更新)
  - 配下のフィルタ行は `.padding(.leading, 37)` で入れ子表現(既存の値を継承)
  - フィルタ行のクリックは既存 `jumpToSection` を維持(フィード列の該当グループへスクロール)
  - チャンネル選択のビジュアル: 選択中チャンネル行のみアクセント色系ハイライト
  - 選択中チャンネルの配下フィルタ行だけを表示するのではなく、**全チャンネルの全フィルタが
    見え続ける**(サイドバーは常に俯瞰。パネル本体だけがスコープされる)
- **フィード列**: `state.snapshot.sections` を `filterConfigs(inChannel: selectedChannelID)` で絞る
- **アクティビティ列**: `state.timeline.events` を `timelineEvents(inChannel: selectedChannelID)` で絞る
- **AppController + NSStatusItem**: メニューバーはNSStatusItem 1個+焼き込み画像のため
  (NSHostingViewは幅が追従しない、既存の調査済み制約)、チャンネル別のクリックは
  **X座標のヒットテスト**で実現する。`MenuBarLabel.render` が画像と一緒に各セグメントの
  X範囲(チャンネルid付き)を返し、クリック時に `NSApp.currentEvent` の位置をボタン座標へ
  変換して該当チャンネルを解決 → `state.setSelectedChannel(channel.id)` → パネルを開く。
  範囲外(警告アイコン・余白)のクリックは従来通り選択を変えずトグルのみ
- **移行**: 起動時に `ChannelConfigStore.load()` が mutedChannel を補完し、
  `SectionConfigStore.load()` の後方互換デコードで nil channelID が
  mutedChannel.id に寄せられる。ユーザーの明示操作なしで既存データが移行される

### Risks and Mitigations

| Risk | Impact | Mitigation |
|---|---|---|
| 既存の未所属フィルタが mutedChannel 経由でメニューバー・通知の対象に不意に入る | Med | mutedChannel は表示OFF・通知OFFで初期化されるため、フィルタは所属替えされてもメニューバー・macOS通知の挙動は現状維持。見た目の変化はサイドバー上のグループ帰属のみ |
| TimelineEvent の旧データ(channelID nil)が表示から消える | Low | 上限200件のため数日で新方式に置き換わる。緊急に見たければ default 選択でも見えない=既知の副作用。追加の「すべて」ビューは今回スコープ外 |
| サイドバー描画の livelock 再発(過去のフリーズ調査、docs/freeze-diagnostics.md) | Med | VStack + NSPanel の現行構造(Phase 16追補後)を維持。LazyVStack化しない。行数は上限10フィルタ+チャンネル数の小さな全体 |
| selectedChannelID が削除済みチャンネルを指すケース | Low | `AppState.setSelectedChannel` で存在チェックし、無ければ default に寄せる。永続化から復元するときも同様 |
| Phase 16追補で入った `collapsedSidebarChannels` の UserDefaults データが残る | Low | 読み捨てられるのみ(害はない)。将来的にcleanup taskで削除 |



SPEC.md「チャンネル」に対応する。フィルタごとの通知3トグル+バッジトグルを撤廃し、
出口(メニューバー表示・macOS通知)を**チャンネル**に集約する。フィルタは0または1チャンネルに
所属し、マッチしたアイテム・差分イベントは所属チャンネルへルーティングされる。
概念の解説は `docs/queries-and-channels.md` を正とする。

### Architecture Decisions

- **旧トグルは削除し、移行しない**(ユーザー確認済み): 利用者は作者のみで設定は作り直す。
  旧JSONの余分なキーはデコードで無視されるだけなので、保存キー `sections.v1` のまま
  フィールド構成を置き換えられる。`channelID` はキーなし→nil(未所属)
- **段階的な置き換え順**: `channelID` 追加(旧トグルと共存)→ Notifier/AppStateのチャンネル化 →
  旧トグル削除、の順で各タスク完了時点のコンパイル可能性を保つ(Phase 5でSnapshot再定義が
  3タスク1コミットに統合された反省から、今回は共存期間を作る)
- **ルーティングは参照解決のみ**: Eventは発生元 `SectionConfig` を内包済みで、
  `section.channelID` からチャンネルを引くだけ。SnapshotDiff / PollingService / TimelineEventは
  無変更(アクティビティはチャンネルと独立に生イベントを記録する)
- **重複排除はNotifier内で完結**: 同一チャンネル×同一アイテム×同一イベント種別を同一tick内で
  1件に間引く。tickをまたぐ重複は間引かない(発火済みアイテムの記憶が必要になり、
  差分検出の純粋性が崩れる)
- **newMatchの通知タイトルはチャンネル名**(「\(channel.name)に追加」): 複数フィルタ由来の
  重複を1件にまとめるため、どのフィルタ名を使うか決められない
- **不変条件はstore正規化+UIガードの二重**: `ChannelConfigStore.load()` がデフォルトチャンネルの
  補完と「表示オン1つ以上」を保証し、UIはデフォルトチャンネルの削除ボタン非表示・
  最後の表示オンチャンネルの表示トグル無効化で操作自体を塞ぐ

### 主要コントラクト

```swift
// Channels.swift(新規)
public struct ChannelConfig: Equatable, Identifiable, Sendable, Codable {
    public var id: UUID
    public var name: String
    public var symbolName: String        // デフォルト "tray.full"
    public var showsInMenuBar: Bool      // メニューバーにセグメント(アイコン+件数)を出す
    public var notifyOnNewMatch: Bool
    public var notifyOnCIChange: Bool
    public var notifyOnReviewDecision: Bool
    /// id固定(UUID直書き)。名前「デフォルト」、表示オン、新規マッチ通知のみオン
    public static let defaultChannel: ChannelConfig
}
@MainActor public final class ChannelConfigStore {
    // UserDefaults "channels.v1"。並び順 = メニューバーのセグメント順
    public init(defaults: UserDefaults = .standard)
    public func load() -> [ChannelConfig]
    // load()の正規化: デフォルトチャンネルが無ければ先頭に補完 /
    //                 表示オンが1つも無ければデフォルトチャンネルをオンに直す
    public func save(_ channels: [ChannelConfig])
}

// SectionConfig 変更
public var channelID: UUID?   // nil = 未所属。旧保存データはキーなし→nil
// 撤廃: notifyOnNewMatch / notifyOnCIChange / notifyOnReviewDecision / includeInBadge
// presets: 「レビュー依頼」のみ channelID = ChannelConfig.defaultChannel.id、他2つは未所属

// Notifier 変更
public static func contents(
    for events: [Event],
    channels: [ChannelConfig],
    newNotificationEnabledHostIDs: Set<UUID>
) -> [NotificationContent]
// PR/issue系: section.channelID → チャンネル解決。未所属・一覧に無いIDは出さない
// トグル対応: newMatch → notifyOnNewMatch / ciFailed・ciRecovered → notifyOnCIChange /
//             reviewApproved・changesRequested → notifyOnReviewDecision
// 重複排除: (channel.id, イベント種別, アイテムid) が同じものは最初の1件だけ
// newNotificationは従来通りホストトグルで制御(チャンネルの対象外)

// AppState 変更
public var channels: [ChannelConfig] = []   // AppControllerが起動時・毎tick・設定変更時に更新
public var badgeSegments: [BadgeSegment] {
    // showsInMenuBarのチャンネルを並び順に。
    // count = 所属フィルタのitemsのユニークなWorkItem.id数(複数フィルタの同一アイテムは1件)
}
public var hasCIFailure: Bool {
    // notifyOnCIChangeがオンのチャンネルに所属するフィルタ内にisCIFailingなPR
}
```

### App層

- AppController: `ChannelConfigStore` を起動時・毎tickに読み直して `state.channels` を更新し、
  `Notifier.contents(for:channels:newNotificationEnabledHostIDs:)` に渡す。チャンネル編集の保存時は
  `state.channels` を即時更新する(取得内容は変わらないため `refreshNow()` は不要)
- 設定画面: 一般設定に「チャンネル」グループを新設(表示モードとAPIホストの間)。
  一覧行 = アイコン+名前(+表示オフなら「通知のみ」注記)+編集・削除ボタン、並び替え、追加。
  編集ダイアログ = 名前 / アイコンパレット(SectionEditorと共用)/ メニューバー表示トグル / 通知3トグル
- SectionEditorView: 通知3トグル+バッジトグルの行を撤去し、チャンネルPicker
  (「なし」+チャンネル一覧)を追加

### Risks and Mitigations

| Risk | Impact | Mitigation |
|---|---|---|
| 更新直後は既存フィルタが全て未所属になり、メニューバーが「デフォルト 0」だけになる | Low | 意図した挙動(移行なしはユーザー決定)。Checkpoint 14の手順に所属の設定し直しを含める |
| 旧フィールド削除でCoreテストの追随箇所が多い(TestData・Notifier・AppState) | Med | Task 75-76でチャンネル版に書き換えてから Task 77で削除する段階順にして、一括改修を避ける |

### 追補: フィルタのアイコン廃止(2026-07-23、Task 81)

アイコンの役割(メニューバーのセグメント)がチャンネルへ移り、フィルタのアイコンは
サイドバーとフィード見出しの装飾だけになったため撤廃する(ユーザー要望)。
`SectionConfig.symbolName` / `TimelineEvent.sectionSymbolName`(UI未使用)を削除し、
サイドバー行・フィード見出しはフィルタ名+件数で表示する。
`defaultSymbolName` 定数は唯一の利用者である `ChannelConfig` へ移す。
旧保存データの余分なキーはデコードで無視されるため移行なし。

### 追補: サイドバーのチャンネルグループ化(2026-07-23、Task 82)

決定事項(ユーザー確認済み): ホスト別グループはチャンネルグループに**置き換え**
(ホスト障害の注記はサイドバー上部の1行へ移設)/ 未所属フィルタは末尾の「未所属」グループ /
フィルタ行のドラッグがグループをまたいだら**所属チャンネルも付け替える**。

- チャンネル見出し = シェブロン+アイコン+名前+ユニーク件数。クリックで折りたたみ
  (`collapsedSidebarChannels` に永続化。キーはチャンネルid、未所属は "unaffiliated")
- 空のチャンネルも見出しを出す(ドロップで所属させる先になる)。見出しへのドロップ=グループ末尾
- ドロップ時は保存順を表示(チャンネルグループ)の平坦化順に書き直す。フィード列の並びも
  これに追従する(orderedConfigsがhostGroupsからchannelGroupsに変わる)
- 削除済みチャンネルを参照するフィルタは未所属として扱い、ドロップでの所属替え時にnilへ正規化する

## Phase 15 設計メモ: 通知のアクティビティ統合(2026-07-21追加)

SPEC.md「アクティビティ」の変更に対応する。新しく未読になった通知(メンション・レビュアー登録・
アサイン・コメント等)をアクティビティにも履歴として記録する。役割分担: 通知タブ=未読の受信箱
(既読化で消える)、アクティビティ=消えない履歴。

決定事項(ユーザー確認済み): 全reasonを記録(主要4種は専用ラベル、他は「通知」)/
コメントの投稿者+本文抜粋を1行で残す / 記録OFFの設定は設けない。

### Architecture Decisions

- **既存の `.newNotification` イベントを記録源にする**: `SnapshotDiff` が「新しく未読になった
  スレッド」単位で既に発火しており(macOS通知で使用中)、抑制ルール(初回tick・ホスト復帰)も
  そのまま効く。`TimelineEvent.make` の「newNotificationはnil」を変換に置き換えるだけで、
  PollingService/SnapshotDiff/AppControllerは無変更
- **粒度はスレッド遷移単位**(通知APIの制約): 未読のまま複数コメントが付いても1件。
  既読化後の新コメントで再検知される
- **コメント詳細は記録時点のコピー**: `enrich`(抜粋の充填)は差分検出の前に走るため、
  イベント内の `NotificationItem` には投稿者・抜粋・アンカーURLが既に載っている
- **重複は許容**: 通知タブとの重複、レビュー依頼フィルタの「追加」との同時記録は別ソースの
  事実として両方残す。うるさければ後続で抑制を検討
- **reasonは文字列のまま保持**: Kindは `.notification` の1caseに集約し、ラベル・アイコンの
  出し分け(表示関心)はApp層でreasonから行う。通知行と同じ `reasonSymbol` の図像を灰で使う

### 主要コントラクト(TimelineEvent の変更)

```swift
public enum Kind: String { case newMatch, ciFailed, ciRecovered,
    reviewApproved, changesRequested, notification /* 新設 */ }
public let sectionName: String?        // String→String?(通知はフィルタに属さない)
public let sectionSymbolName: String?  // 同上
public let number: Int?                // Int→Int?(通知は番号を持たない)
public let reason: String?             // 通知由来のみ。mention / review_requested 等
public let commentAuthor: String?      // 記録時点で取得済みだった抜粋(通知由来のみ)
public let commentExcerpt: String?
// make(from: .newNotification): url = commentWebURL ?? webURL。両方nilなら記録しない
// 旧保存データ(新フィールドなし)はdecodeIfPresentでそのまま読める。保存キーはtimeline.v1のまま
```

## Phase 14 設計メモ: ペイン切り替えのサイドバー統合(2026-07-21追加)

SPEC.md「表示」の変更に対応する。右端のアイコンレール(ベル・時計)を撤去し、タイムライン・通知ペインの開閉トグルを左サイドバー下部のラベル付き行に移す。App層のみ(Core変更なし)。

### Design Decisions

- **配置は下部ナビゾーン**: サイドバーは既に「上=見る対象(セクション一覧)/ 下=アプリ操作(設定ナビ)」の2層構造を持つ。ペインの開閉は後者の意味領域なので、設定ナビの上に区切り線で分けたペイン切り替えゾーンを作る。却下した代替案: ヘッダーへのアイコン追加(+ボタンと混ざる)/ グループ見出し付き(項目2つに見出し1行は縦スペースに見合わない。ゾーン分離はDividerで足りる)/ 最下部アイコン横並び(ラベルがなく初見で意味が伝わらない)
- **セクション行との区別**は3点で担保する: (1) スクロール領域の外の固定ゾーン(Divider区切り) (2) 件数表示なし(通知の未読バッジのみ) (3) ホバー時のアクションボタン(⚙/👁)なし。「クリック=ジャンプ」と「クリック=開閉」という動詞の違いを見た目の違いに対応させる
- **ON状態の表現**: `SidebarNavRow` の選択状態と同じ `Color.primary.opacity(0.09)` の持続背景(ホバーは0.06)。「色=要アクション」の規約により、アクセント色やfillアイコンは使わない
- **行の並びはペインの左右順**: タイムライン(時計)→ 通知(ベル)。レールの縦順(ベルが上)ではなく、ペインが画面に並ぶ順と一致させる
- **未読バッジ**はレールの意味論を維持: ペインを閉じているときだけ表示(開いていれば内容が見えており重複警告になる)。赤カプセル+capped countを行末(Spacerの後)に置く

### 主要コントラクト

```swift
// App/PopoverView.swift
/// サイドバー下部のペイン開閉トグル行。SidebarNavRowと同じ行アナトミー
/// (12ptアイコン18pt幅 + 14ptラベル + Spacer、padding h8/v6、角丸6)。
/// isOn時は持続背景0.09。badgeCount > 0 かつ !isOn のとき行末に赤バッジ。
private struct SidebarPaneToggleRow: View {
    let title: String        // "タイムライン" / "通知"
    let symbol: String       // "clock.arrow.circlepath" / "bell"
    let isOn: Bool
    var badgeCount: Int = 0  // 通知行のみ使用。タイムラインには付けない(履歴件数は行動を促す情報ではない)
    let action: () -> Void   // 現行レールと同一: withAnimation(.easeOut(0.15))でトグル + UserDefaults保存
}

// sidebar の下部構造(現行: Divider + 設定行):
//   Divider
//   VStack(spacing: 1) { タイムライン行 / 通知行 }.padding(6)
//   Divider
//   SidebarNavRow(設定).padding(6)
// 削除: notificationRail / NotificationRailToggle / TimelineRailToggle / railWidth(40)
// derivedPopoverWidth: 「+ 1 + Self.railWidth」とレール直前のDividerを除去
// (全体幅は41px減るだけ。各ペインの保存幅・DefaultsKeyは一切変更しない)
```

- 設定画面表示中もトグル行は操作可能(状態は保存され、メインに戻ると反映される)。セクション行が設定中も見えているのと同じ扱い
- 中央表示モードの再センタリング(幅変化への追従)は既存の `PanelRoot` の挙動のままで変更不要

### デザイン改訂: 3ペインの木構造と状態表現の統一(2026-07-21 ユーザーフィードバック反映)

初版(Task 65-66)への指摘: (1) 最上位の3ペイン(PR/issue・タイムライン・通知)が同列であることがサイドバーに表れていない — PR/issueペインに名前がない (2)「表示/非表示」の視覚言語が2系統ある — ペイン行は背景の有無、セクションは文字の濃淡。

決定事項(ユーザー確認済み):

- **サイドバーは3ペインの木構造にする**: 先頭に「PR / Issue」のペイン見出し行(旧「セクション」ヘッダーを置き換え。+ボタンは行末に維持)、セクション一覧は**インデント(+12px)**して中身であることを示す。タイムライン・通知行は下部固定のまま(セクションが多くてもペイン一覧は常に見える)。3つのペイン行は同じ行アナトミー(12ptアイコン18pt幅 + 14ptラベル)・同じインデント深度で同列性を示す
- **PR / Issueペインは常時表示のアンカーのまま**: 見出し行はクリックで開閉しない(空ウィンドウ・「最後の1枚」制約・端ドラッグの振り先変更を避ける)。同列性は位置と見た目の共通性で示す
- **表示状態は文字の濃淡に統一**: 表示中=濃(タイトルprimary・アイコンsecondary)、非表示=淡(両方tertiary)。非表示セクションの表現と同じ言語。ペイン行の持続背景は廃止
- **意味体系**: 背景=選択(設定行の選択状態)とホバー / 濃淡=表示状態 / 色(赤バッジ)=要アクション。1つの視覚チャネルに1つの意味
- **命名(2026-07-21 ユーザー確認済み)**: ペイン1=「フィード」、セクション=「フィルタ」に改称。英語化耐性を基準に含めて選定した — Feed はGitHubホームの公式名称、Filters はGitHub通知の Custom filters と同一概念で日英とも自然。「購読(Subscription)」はGitHubのsubscribed・課金の連想と、「ウォッチ(Watch)」はリポジトリWatchと衝突するため却下。**コード識別子(`SectionConfig` 等)と保存キー(`sections.v1` / `collapsedSections` 等)は据え置き**(リネームは保存データ移行とCoreテスト全面改修に見合わない)。UI文言とドキュメントの表記のみ変更し、対応はSPEC.mdに明記
- **命名の追補(2026-07-21 ユーザー確認済み)**: 「タイムライン」→「アクティビティ」に改称。理由: (1)「タイムライン」は提示形式の名前で「フィード」と時系列ストリームの系統がかぶる。「アクティビティ」は中身(起きたこと)の名前で、フィード=今見るべきもの/アクティビティ=起きたこと、と役割の違いが名前に出る (2) 英語 Activity はGitHub公式の語(リポジトリのActivityビュー)と意味が一致する。コード識別子(`TimelineEvent` / `TimelineStore` / `timelinePaneVisible` 等)と保存キー(`timeline.v1`)は同じ方針で据え置き

### デザイン改訂2: 3列レイアウト — 右ペインのタブ化(2026-07-21 ユーザー要望)

4列(サイドバー | フィード | アクティビティ | 通知)を3列に集約する。アクティビティと通知は
**1つの右ペインのタブ**で切り替え、右ペインの開閉は**フィード列ヘッダ右端のボタン**で行う。
サイドバーのトグル行(Task 65-67)は役割が開閉ボタン+タブに移るため廃止し、
サイドバーは「フィード見出し行+フィルタ一覧+設定」に戻る。

- **タブの選択は背景で示す**(背景=選択の言語。設定行と同じ0.09)。未読の赤バッジは
  「内容が見えていないときだけ」の既存ルールを拡張: ペインを閉じているとき=開閉ボタンに、
  アクティビティタブ表示中=通知タブに。通知タブ選択中は件数をグレーで表示
- **開閉ボタン**は `sidebar.right`(macOS標準の右サイドバー開閉の図像)。表示状態は濃淡

```swift
// PopoverView
enum RightPaneTab: String { case activity, notifications }
// @State rightPaneVisible / rightPaneTab / rightPaneWidth(クランプ260〜700)
// DefaultsKey: rightPaneVisible / rightPaneTab / rightPaneWidth(AppController)
// 初回移行(未保存時のみ、旧キーは残す):
//   visible = 旧notificationsPaneVisible(デフォルトtrue) || 旧timelinePaneVisible
//   tab     = 旧タイムラインだけ表示していた場合は .activity、それ以外 .notifications
//   width   = 旧notificationColumnWidth(旧デフォルト表示ペイン)、未保存なら390
// 境界ドラッグはフィード|右ペインの1本に集約(resizeRightPaneBoundary)。
// 削除: SidebarPaneToggleRow / zone() / timelineColumn / notificationColumn /
//        resizeTimelineBoundary / resizeNotificationBoundary / timelineRange・notificationRange
// 追加: RightPaneToggleButton(フィードヘッダ) / RightPaneTabButton / rightPane / activityList / notificationList
```

### Risks and Mitigations

| Risk | Impact | Mitigation |
|---|---|---|
| サイドバー最小幅(160)でラベルが窮屈 | Low | `lineLimit(1)` + 固定短ラベル(最長6文字)で収まる。手動確認項目に含める |
| レール前提の操作習慣(右端クリック)が失われる | Low | 開閉状態は引き継がれるため実害なし。SPECのSuccess Criteriaで新導線を確認 |
| 濃淡だけでは非表示ペインのクリック可能性が伝わりにくい | Low | ホバー背景と`.help`ツールチップで操作可能性を担保。非表示セクションで学習済みの表現 |
| 旧2ペインを同時表示していたユーザーは片方がタブの裏に隠れる(改訂2) | Low | タブ1クリックで到達可能。未読は赤バッジで気づける。同時表示の需要が再燃したら分割表示を再検討 |

## Phase 13 設計メモ: 表示モード — 画面中央パネル(2026-07-21追加)

SPEC.md「表示モード」を実装する。中央モードはSpotlight風の自前NSPanelで、メニューバーモード(従来のMenuBarExtraポップオーバー)と一般設定で切り替える。

### Architecture Decisions

- **自前NSPanelで表示する**: `MenuBarExtra(.window)` のウィンドウは位置を制御できず、システムのドラッグ&ドロップ配送も受けない(Phase 12後の不具合調査で実測)。パネルは `NSHostingView` で既存の `PopoverView` をそのままホストし、UI実装は共有する
- **MenuBarExtraは両モードで維持する**: アイコン(MenuBarLabel)と右クリック終了メニューの土台として残す。中央モード時はアイコンへの左クリックを**ローカルイベントモニタで横取り・消費**してMenuBarExtraのウィンドウを開かせず、代わりにパネルをトグルする(右クリックメニューと同系統の実績ある手法)
- **NSStatusItem直叩きへの全面移行はしない**: 制御は増えるがメニューバーモードの実績あるコードを捨てることになる。横取りが将来のmacOSで壊れた場合の最後の手段として温存
- **閉じる挙動はresignKeyで一元化**: パネル外クリック・他アプリへの切り替えはキー喪失として一様に検出できる(Spotlightと同じ)。ESCは `cancelOperation` で閉じる(セクション設定ダイアログが開いている間はSwiftUIの `.keyboardShortcut(.cancelAction)` が先に消費するため、自然にダイアログ優先になる)

### 主要コントラクト

```swift
// App/CenteredPanelController.swift
@MainActor
final class CenteredPanelController {
    init(controller: AppController)
    var isVisible: Bool
    func toggle()   // 表示中なら閉じ、非表示ならマウスのある画面へ表示
    func close()
}
// パネル仕様: borderless / canBecomeKey / level .floating /
// collectionBehavior [.canJoinAllSpaces, .fullScreenAuxiliary] /
// isOpaque=false + 角丸(hostingViewのlayer)+ hasShadow
// 位置: マウスのあるNSScreenのvisibleFrameに対し、横中央・上辺=上から1/4
// コンテンツ幅変化(frameDidChangeNotification)で横中央を保ち上辺は固定
// didResignKey → close / cancelOperation → close / 開くとき NSApp.activate

// AppController
enum DefaultsKey { static let displayMode = "displayMode" }  // "menuBar" | "centered"
// 左クリックモニタ: displayMode == .centered かつ NSStatusBarWindow 上の
// leftMouseDown を消費してpanel.toggle()(rightClickMonitorと同居)
// togglePopover(): centered → panel.toggle() / menuBar → 従来のperformClickハック
```

- 設定は `UserDefaults`(既存の一般設定と同じ層)。Coreは変更しない
- MenuBarExtraのコンテンツとパネルで `PopoverView` インスタンスが2つになる。ペイン幅等の@StateはUserDefaults初期化のため、モード切替時にMenuBarExtra側を `.id(切替世代)` で作り直して古い状態の再表示を防ぐ
- モード切替時に表示中のプレゼンテーション(ポップオーバー/パネル)は閉じる(SPEC通り)

### Risks and Mitigations

| Risk | Impact | Mitigation |
|---|---|---|
| 左クリック横取りしてもMenuBarExtraのウィンドウが開いてしまう(mouseUp契機等) | Med | leftMouseDown/Upの両方を消費して検証。ダメならアイコンのハイライトごと自前制御(NSStatusItem直叩き)に切り替える |
| LSUIElement配下でパネルにキーフォーカスが来ない | Med | 表示時に `NSApp.activate()`(ショートカットハックで実績あり)。それでも不安定ならpanel.makeKeyAndOrderFront + becomesKeyOnlyIfNeeded調整 |
| ESCがダイアログとパネルの両方を閉じる | Low | SwiftUIのキーボードショートカットはperformKeyEquivalent段で先に消費される想定。手動確認タスクで検証し、破れたらcancelOperation側でeditingSectionID相当の状態を見る |
| resignKeyでの閉じが行内操作(ツールチップ・ホバー)で誤発動 | Low | ツールチップ等はキー喪失を起こさない。手動確認で網羅 |

## Phase 12 設計メモ: 通知まわりの整理(2026-07-17追加)

### 主要コントラクト

```swift
// GitHubHost 追加(旧保存データはキーなし → デフォルト補完)
public var pollInterval: TimeInterval   // 30/60/300。デフォルト60
public var includeInBadge: Bool         // メニューバーの通知件数に含める。デフォルトtrue

// HostStore.load 変更: 保存済みdotComエントリの設定(pollInterval / includeInBadge)を保持する。
// id・hostnameは従来通り固定(設定だけを引き継ぐ)。未保存なら [.dotCom]

// PollingService
// tick: ホストごとに「前回取得時刻 + max(host.pollInterval, X-Poll-Interval)」の期限を管理し、
//       期限前のホストは取得をスキップして前回値で補完する(hostIssueなし・イベントなし・エラー扱いなし)。
//       全ホストがスキップのtickは前回スナップショットのまま .updated(prev, []) を返す
public func nextTickDelay() -> TimeInterval  // 次に期限が来るホストまでの秒数(下限1秒、ホスト不明時60)
                                             // レート制限中のホストは max(期限, deferUntil) で計算
public func invalidateSchedule()             // 次のtickで全ホストを取得する(refreshNow用)
// effectiveInterval(userInterval:) は廃止

// AppState
/// メニューバーの未読通知数。nil = ベルを出さない(「含める」がONのホストが1つもない)
public var menuBarNotificationCount: Int? {
    // includeInBadge ONのホストの通知だけを合算。unreadNotificationCount(レール用・全ホスト)は変更しない
}
```

### データフロー・挙動

- スキップの補完は既存の失敗補完と同じ経路(前回値+ベースライン保持)を使うが、
  `hostIssues` とエラー種別集計には入れない(スキップは異常ではない)
- `AppController.run()`: sleepは `nextTickDelay()`。`refreshNow()` は `invalidateSchedule()` を
  呼んでからsleepを中断する(セクション編集・ホスト設定変更で全ホスト即時更新)
- 旧 `pollInterval`(全体設定)の移行: 起動時に一度だけ、キーが存在すれば全ホストの
  `pollInterval` にその値を書き込んで保存し、キーを削除する(migrateLegacyEndpointと同様の方式)
- MenuBarLabel: `menuBarNotificationCount` がnilならベルセグメントを描かない
- 設定画面のホスト行: ホスト名 + 間隔Picker(30秒/1分/5分)+ 件数トグル + 削除。
  変更は即save + `state.hosts` 更新 + `refreshNow()`(次tickを待たずスケジュール再計算)
- 通知欄グループ: `state.hosts.count > 1` のときホスト順に見出し(ホスト名+件数、0件も表示)。
  折りたたみは `collapsedNotificationHosts`(DefaultsKey、hostIDのuuidString配列)に永続化。
  一覧にないhostIDの通知は「不明なホスト」見出しで末尾(0件なら出さない)

### 主要コントラクト

```swift
// Timeline.swift(新規)
public struct TimelineEvent: Equatable, Identifiable, Sendable, Codable {
    public enum Kind: String, Sendable, Codable {
        case newMatch, ciFailed, ciRecovered, reviewApproved, changesRequested
    }
    public let id: UUID
    public let occurredAt: Date           // 検知時刻(記録側が付与)
    public let kind: Kind
    public let sectionName: String        // 記録時点の値(セクションの改名・削除の影響を受けない)
    public let sectionSymbolName: String
    public let title: String              // PR/issueのタイトル
    public let repository: String         // "owner/name"
    public let number: Int
    public let url: URL

    /// Event → TimelineEvent。`.newNotification` はnil(通知ペインと重複するため対象外)
    public static func make(from event: Event, at date: Date, id: UUID = UUID()) -> TimelineEvent?
}

@MainActor
public final class TimelineStore {
    public static let maxEvents = 200
    public init(defaults: UserDefaults = .standard)   // UserDefaults "timeline.v1"
    public func load() -> [TimelineEvent]             // 新しい順。未保存・デコード不能は []
    public func append(_ events: [TimelineEvent]) -> [TimelineEvent]
        // 先頭(新しい側)に追加 → maxEventsに切り詰めて保存 → 保存後の全体を返す
    public func clear()
}

// AppState 追加
public var timelineEvents: [TimelineEvent] = []       // 新しい順。AppControllerが起動時・毎tickに更新
```

### データフロー

- 記録源は `TickOutcome.updated` の `[Event]` そのもの(Notifierの**前段**)。macOS通知のトグルとは
  独立に記録され、通知OFFのセクションのイベントもタイムラインに載る
- 抑制ルールは既存の `SnapshotDiff` / `PollingService` に従う: 初回tick・セクション定義変更直後・
  ホスト往復(Task 48)ではeventsが空になるため、タイムラインにも自動的に載らない。追加の抑制は実装しない
- App層(`AppController.apply`): `events.compactMap { TimelineEvent.make(from: $0, at: Date()) }` を
  `timelineStore.append` に渡し、戻り値を `state.timelineEvents` に反映する。`clearTimeline()` で全消去

### UI(PopoverView)

- ペイン順: サイドバー | アイテム一覧 | **タイムライン** | 通知 | レール。表示状態・幅は独立で
  DefaultsKey `timelinePaneVisible`(**デフォルト非表示**。既存ユーザーのウィンドウ幅を勝手に広げない)/
  `timelineColumnWidth`(デフォルト320、クランプ260〜700)。`derivedPopoverWidth` に加算
- 境界ドラッグは隣接転送の既存意味論を維持: 一覧|タイムライン(表示中)/ タイムライン|通知(両方表示中)/
  一覧|通知(タイムライン非表示時 = 従来と同一)
- レールに時計アイコン(`clock.arrow.circlepath`)のトグルをベルの下に追加。件数バッジは付けない
- 行: kind別グリフ+イベントラベル、アイテムのタイトル、メタ行(repo#number / セクション名 / 相対時刻)。
  行クリックでURLをブラウザで開く。彩色は既存方針に従う(CI失敗=赤、要修正=橙、承認=緑、他は灰)
- ヘッダの全クリアは既存の全既読と同じ**2段階クリック確認**パターン(4秒で自動キャンセル)

## Phase 9 設計メモ: セクション別APIホスト(2026-07-17追加)

### 主要コントラクト

```swift
// Hosts.swift(新規)
public struct GitHubHost: Equatable, Identifiable, Sendable, Codable {
    public var id: UUID
    public var hostname: String              // "github.com" / "ghes.example.com"(スキーム・パスなし)
    public var endpoint: GitHubEndpoint      // 導出: dotComは既存定数、GHESは
                                             //   graphQL = https://HOST/api/graphql
                                             //   rest    = https://HOST/api/v3
    public static let dotCom: GitHubHost     // id固定(UUID直書き)。常にホスト一覧の先頭
}
@MainActor public final class HostStore {
    // UserDefaults "hosts.v1"。load()は常にdotComを先頭に含める(未保存なら[dotCom])
    public func load() -> [GitHubHost]
    public func save(_ hosts: [GitHubHost])
}

// SectionConfig 追加
public var hostID: UUID?                     // nil = github.com(旧保存データはキーなし→nil)

// NotificationItem 変更
public let threadID: String                  // 旧id(REST thread id)。既読APIにはこちらを使う
public let hostID: UUID                      // 取得元ホスト(initデフォルト = dotCom.id)
public var id: String                        // "\(hostID):\(threadID)"(ホスト間のid衝突を排除)

// TokenProvider 変更
public func token(hostname: String = "github.com", forceRefresh: Bool = false) async throws -> String
// gh auth token --hostname <hostname>。キャッシュはhostname単位

// PollingService 変更
public init(
    clientFor: @escaping @Sendable (GitHubHost) -> any GitHubFetching,  // ホスト別クライアント生成(内部でid単位キャッシュ)
    refreshToken: @escaping @Sendable (_ hostname: String) async throws -> Void = { _ in },
    now: @escaping @Sendable () -> Date = { Date() }
)
public func tick(configs: [SectionConfig], hosts: [GitHubHost]) async -> TickOutcome
```

### tickのデータフロー(マルチホスト)

1. 各configのホストを解決(`hostID ?? dotCom.id`。一覧にないhostIDのセクションは
   「ホストが見つかりません」のerrorMessageを付けて空にする)
2. ホストごとにグループ化し、**ホスト単位で並列に** fetchSections + fetchNotifications
   (per-hostの `lastModified` を使用。401は `refreshToken(hostname)` 後に1回だけリトライ)
3. ホスト単位のエラー分離:
   - 失敗ホストのセクション: 前回値補完(クエリ既知の場合)+ ホスト名入りerrorMessage
     (例: 「認証エラー(ghes.example.com)」)
   - 失敗ホストの通知: 前回スナップショットの該当ホスト分を維持
   - レート制限はホスト単位の `deferUntil[hostID]`。該当ホストだけスキップ
4. 統合: セクションはconfigs順に再構成。通知は全ホスト分をマージし `updatedAt` 降順
5. outcome: 1ホストでも成功すれば `.updated`。**全ホスト失敗**時のみ `.failed`
   (種別の優先: auth > rateLimited > network)。ホスト1つの構成では従来と同一挙動

- `effectiveInterval`: max(ユーザー設定, 全ホストのX-Poll-Intervalの最大)
- `markNotificationsRead(ids)`: 除去に加え、該当ホストの `lastModified` のみリセット

### App層

- AppController: 毎tick `HostStore.load()` を読み直し(ホスト追加が次tickから反映)。
  クライアントは `clientFor` クロージャで生成(token取得は `tokenProvider.token(hostname:)`)。
  起動時のグローバル疎通ゲートは廃止し、gh未インストールのみ全体エラーとする。
  既読化は `item.hostID` → 該当ホストのクライアントに `markNotificationRead(threadID:)` をルーティング
- レガシー移行(起動時1回): 旧 `graphQLURL`/`restBaseURL` がdotCom以外を指していたら
  URLのホスト名からGitHubHostを生成して一覧に追加し、hostID未設定の全セクションを
  そのホストに付け替える(旧設定は全セクション共通だったため)。移行後に旧キーを削除
- 設定画面: エンドポイントTextField 2つをホスト一覧(追加/削除、github.comは削除不可)に置き換え。
  ホスト名はスキーム・スラッシュを含まない形式のみ許可
- セクションエディタ: ホストPicker(選択肢はHostStoreの一覧。デフォルト github.com)



Task 27の実装は全体幅(`popoverWidth`)を固定し、アイテム一覧が残り幅を取るモデル。
このモデルでは通知ペインの表示がアイテム一覧を圧迫する(ユーザー要望により転換)。

新モデル: **各ペインが自分の幅を持ち、全体幅は導出する**。

- 保存する幅: `sidebarWidth` / `workColumnWidth`(新規)/ `notificationColumnWidth`
  - `popoverWidth` は廃止。初回のみ旧値から `work = popover - sidebar - rail - Divider - (通知表示中 ? notif + 1 : 0)` で移行する
- 全体幅 = `sidebar + 1 + work + (通知表示中 ? 1 + notif : 0) + 1 + rail(40)`(常に導出)
  - 「全ペインが収まる」が構造的に成立するため、`reconcilePaneWidths()`(トグル時・onAppearの再クランプ)は削除する
- ドラッグの意味論:
  - サイドバー|一覧境界: 隣接2ペイン間の幅**転送**(`sidebar += dx, work -= dx`。ウィンドウ幅不変)
  - 一覧|通知境界: 同じく転送(`work += dx, notif -= dx`)
  - ウィンドウ左右端: アイテム一覧の幅のみ増減(ウィンドウ幅が変わる)
  - 通知レールのトグル: ウィンドウ幅が通知列ぶん増減し、他ペインは不変
- `WidthDragHandle` のAPIを値ベース(`value`/`onResize`)から移動量ベース(`onDrag(累積dx)`/`onCommit`)に変更。
  ドラッグ開始時の基準値ペアの捕捉と転送のクランプは呼び出し側(PopoverView)が行う
- クランプ: sidebar 160〜400 / work 300以上 / notif 260〜700。導出合計の上限1680はworkの上限で担保する。
  転送のdxは両ペインの範囲の積集合に絞る(例: サイドバー境界は `dx ∈ [160-s, min(400-s, w-300)]`)

## Phase 7 設計メモ

Coreの公開コントラクトに変更はない。App層の構成:

```swift
// AppController.swift
extension KeyboardShortcuts.Name {
    static let togglePopover = Self("togglePopover")  // 保存はKeyboardShortcutsがUserDefaultsで管理
}
// start()内: KeyboardShortcuts.onKeyUp(for: .togglePopover) { [weak self] in self?.togglePopover() }

/// MenuBarExtraを開く公式APIがないため、自アプリのNSStatusBarWindowから
/// NSStatusBarButtonを探してperformClickする(右クリックメニューと同系統の回避策)。
/// クリックはトグル動作なので開閉どちらもこれ1つで足りる。見つからなければ何もしない。
func togglePopover()
```

- 依存追加: `project.yml` の `packages:` に `KeyboardShortcuts`(https://github.com/sindresorhus/KeyboardShortcuts, from: 2.0.0)を追加し、Patrolターゲットのdependenciesに加える(SPEC.md承認済み。Coreには追加しない)
- 設定UI: `GeneralSettingsView` に `KeyboardShortcuts.Recorder("ポップオーバーの表示/非表示", name: .togglePopover)` を追加。録画・解除・競合検出はパッケージ任せ
- 開く方向では `NSApp.activate()` を先に呼び、ポップオーバーにキーフォーカスが移るようにする

## Phase 5 主要コントラクト

```swift
// Models.swift 追加
public enum WorkItem: Equatable, Identifiable, Sendable {
    case pullRequest(PullRequest)
    case issue(Issue)
    public var id: String            // 中身のid
    public var pullRequest: PullRequest?  // PR側のとき非nil
}

// Sections.swift(新規)
public struct SectionConfig: Equatable, Identifiable, Sendable, Codable {
    public var id: UUID
    public var name: String
    public var query: String                 // GitHub検索クエリ(保存形式はこれに統一)
    public var notifyOnNewMatch: Bool        // 新しくマッチしたら通知
    public var notifyOnCIChange: Bool        // CI失敗・回復で通知
    public var notifyOnReviewDecision: Bool  // 承認・要修正で通知
    public var includeInBadge: Bool          // メニューバー件数に含める
}
@MainActor public final class SectionConfigStore {
    public init(defaults: UserDefaults = .standard)
    public func load() -> [SectionConfig]    // 未保存ならプリセット3種
    public func save(_ sections: [SectionConfig])
    public static var presets: [SectionConfig]
}
public static let maxSections = 10

// SectionQueryForm.swift(新規): フォームUIの背後のモデル。クエリ文字列を生成/可能なら解析
public struct SectionQueryForm: Equatable, Sendable {
    public enum Kind: String, CaseIterable, Sendable { case pullRequest, issue }
    public enum Involvement: String, CaseIterable, Sendable {
        case reviewRequested, authored, assigned, mentioned
    }
    public var kind: Kind
    public var involvement: Involvement
    public var includeLabels: [String]
    public var excludeLabels: [String]
    public var repo: String                  // 空 = 指定なし。"owner/name" or "org:name"
    public func buildQuery() -> String       // 常に is:open を含む
    public init?(parsing query: String)      // 表現できないクエリはnil(→詳細モード)
}

// Snapshot 再定義
public struct SectionSnapshot: Equatable, Identifiable, Sendable {
    public let id: UUID                      // SectionConfig.id
    public var items: [WorkItem]
    public var errorMessage: String?         // クエリ不正等(このセクションのみエラー表示)
}
public struct Snapshot: Equatable, Sendable {
    public var sections: [SectionSnapshot]   // configs順
    public var notifications: [NotificationItem]
}

// GitHubClient
public struct SectionFetchResult: Equatable, Sendable {
    public let items: [WorkItem]?            // nil = 取得失敗(呼び出し側が前回値で補完)
    public let errorMessage: String?
}
public func fetchSections(_ configs: [SectionConfig]) async throws -> [SectionFetchResult]
// エイリアス s0..sN + GraphQL variables($q0: String!...)で1クエリに束ねる。
// nodes に __typename を含め PullRequest/Issue を判別。旧 fetchItems/ItemsResult は削除

// Event 再定義(SectionConfigを内包し、Notifierのフィルタを自明にする)
public enum Event: Equatable, Sendable {
    case newMatch(section: SectionConfig, item: WorkItem)
    case ciFailed(section: SectionConfig, pr: PullRequest)
    case ciRecovered(section: SectionConfig, pr: PullRequest)
    case reviewApproved(section: SectionConfig, pr: PullRequest)
    case changesRequested(section: SectionConfig, pr: PullRequest)
    case newNotification(NotificationItem)
}
public enum SnapshotDiff {
    // セクションはidで対応付け。oldに存在しないセクション(新規/定義変更後)はイベントなし
    public static func events(old: Snapshot?, new: Snapshot, configs: [SectionConfig]) -> [Event]
}

// PollingService
public func tick(configs: [SectionConfig]) async -> TickOutcome
// 内部: prevQueries: [UUID: String] を保持。クエリが変わったセクションは
// (1)前回値補完の対象外 (2)差分計算時にoldから除外(=そのtickは通知抑制)

// Notifier(NotificationPrefsは廃止)
public static func contents(for events: [Event], newNotificationEnabled: Bool) -> [NotificationContent]
// newMatch→section.notifyOnNewMatch / ci系→notifyOnCIChange / レビュー系→notifyOnReviewDecision
// newMatchの文言: title「\(section.name)に追加」body「o/r#12 タイトル」

// AppState
public var configs: [SectionConfig]          // AppControllerが毎tick更新
public var badgeCount: Int                   // includeInBadge ONのセクションのitems合計
public var hasCIFailure: Bool                // notifyOnCIChange ONのセクション内に失敗PR
public var unreadNotificationCount: Int      // 維持。reviewRequestedCountは廃止
```

## Risks and Mitigations

| Risk | Impact | Mitigation |
|---|---|---|
| Xcode本体が未インストール(Phase 3がビルド不能) | High | Phase 1〜2はCLTのみで進む。Phase 2の間にXcodeをインストールし `xcode-select -s` を切り替える。Checkpoint 2でゲート |
| GraphQLスキーマの想定違い(statusCheckRollupの位置、search nodesの型) | Med | クエリをplanに固定し、Checkpoint 1で実データ確認。デコードは全フィールドoptionalの共用Nodeで壊れにくくする |
| Swift 6 strict concurrencyのコンパイルエラー | Low | 設計段階から actor / Sendable / @MainActor 前提。問題が出た箇所はテストで挙動を固定してから直す |
| レート制限(Search API 30req/分) | Low | GraphQL 1本に束ねて毎分1クエリ。通知は条件付きリクエストで304はカウント外 |
| MenuBarExtra(.window)の細かい挙動(SettingsLink等) | Low | App層は手動確認タスクで検証。代替(NSStatusItem直叩き)は最後の手段 |
| NSStatusBarWindowからのボタン探索がmacOSアップデートで壊れる(Phase 7) | Low | 見つからなければ何もしない実装にし、ショートカットが効かなくなるだけでクリック操作は無傷。右クリックメニューで実績のある探索方法を踏襲 |
| GHESのGraphQLスキーマ差異(古いGHESで `latestOpinionatedReviews` 等が未実装)(Phase 9) | Med | クエリエラーはセクション単位のerrorMessageとして表示され他ホストは無傷。実GHESでの確認をCheckpoint 8に含める。必要になったらフィールドを条件分岐する後続タスクで対応 |
| ホスト数ぶんAPIリクエストが増える(GraphQL+通知が各ホスト毎tick)(Phase 9) | Low | レート制限はホスト別に独立しており実質影響なし。X-Poll-Intervalはホスト最大値を尊重 |

## Open Questions

なし。

## Phase 17: GitHub Releases配布

`vMAJOR.MINOR.PATCH` タグを配布の入力とし、タグからアプリの表示バージョンを決める。Releaseビルドはarm64とx86_64を含むUniversalアプリとして生成し、Apple Developer IDを使わないアドホック署名を検証してからzip化する。

配布物の生成はローカルとGitHub Actionsで同じスクリプトを使う。スクリプトはバージョン形式、バンドル内のバージョン、実行ファイルのアーキテクチャ、署名、zip、SHA-256チェックサムを検証する。ActionsはCoreのテストが通った後にスクリプトを実行し、既存タグを対象として自動生成したリリースノートと配布物をGitHub Releaseへ公開する。

利用者向けREADMEにはmacOS 14以上とGitHub CLIの要件、アプリの配置と認証、未公証アプリを開くためのmacOS標準手順を記載する。Developer ID署名、Notarization、App Store、自動更新は対象外とする。

### Risks and Mitigations

| Risk | Impact | Mitigation |
|---|---|---|
| 未公証アプリが通常のダブルクリックで起動できない | High | READMEにAppleが案内する「プライバシーとセキュリティ」の「このまま開く」手順と注意点を記載する |
| CIとローカルで異なる成果物が作られる | Med | 同じパッケージスクリプトを使い、バージョン、Universalバイナリ、署名、チェックサムをスクリプト内で検証する |
| タグとアプリ内バージョンがずれる | Med | `vMAJOR.MINOR.PATCH` だけを受け付け、タグから `MARKETING_VERSION` を渡す |
| Release公開権限が過剰になる | Low | workflowの権限を `contents: write` のみに限定し、追加シークレットを使わない |

## Phase 18: 公開準備(改名とソースからのビルド)

公開に合わせて、アプリ名をGHMenubar(リポジトリ名 gh-menubar)から **Patrol** に改める(2026-12-08 ユーザー確認済み)。
旧名は出力先のメニューバーを名前にしており、差分の検知と記録というコアを表していなかった。
`gh-` 接頭辞はGitHub CLI拡張の命名規則と同じで、CLI拡張と誤解される。
将来はGitHub以外のサービスも監視対象にするため、GHのようなサービス固有の語も名前に入れない。
Patrolは「定期的に見回って異変を見つける」という意味が、ポーリングと差分検知の動きに最も近い。
同名のFlutter向けUIテストフレームワークがあるため、READMEの1行目で何のアプリかを示す。

バンドルIDは `com.tokibi.Patrol` に変わり、UserDefaultsのドメインも変わる。
公開前で旧名の利用者がいないため、アプリ側の移行処理は入れない。
開発者の手元の設定だけを `defaults export` / `defaults import` で移す。
保存キーは変えない。

配布の主な方法は、利用者がリポジトリをcloneして `make install` でビルドする形にする。
App Storeでは配布しない。
`make install` は手元のアーキテクチャだけのReleaseビルドを作り、起動中のPatrolを終了してから `/Applications`(`INSTALL_DIR` で変更可)へ配置して起動する。
Releaseビルドなので、`#if DEBUG` のデバッグ用フックは含まれない。
配置先を固定するのは、自動起動(`SMAppService.mainApp`)がアプリの場所を登録するため。
手元でビルドしたアプリにはquarantine属性が付かないので、未公証アプリを開く操作は要らない。
Phase 17のGitHub Releases配布は、ビルド済みのアプリを入手する別の方法として残す。

手元の環境(Xcode 27.2)の `lipo` では、`-verify_arch` に複数のアーキテクチャを並べる書き方が「requires exactly one input file」で失敗する。
Phase 17で検証を通ったバイナリでも同じく失敗するため、ツールチェーン側の変化と判断し、アーキテクチャを1つずつ検証する形に改める。

## Phase 19 設計メモ: チャンネルとクエリのYAML書き出し・読み込み(2026-12-08追加)

目的は、チャンネルとクエリの設定をファイルに書き出し、バックアップや別のMacへの移行に利用できるようにすること。
ファイル形式と読み込みの意味は `docs/queries-and-channels.md` の「設定ファイル」を正とし、ここには判断の理由のみを記録する。

**YAMLの解析と生成はYamsに任せる。**
当初は外部依存を避けるため、Foundationのみを使い、ブロック形式のマッピング、リスト、スカラー、コメントに限定した再帰下降パーサを自前で実装した。
その後、ユーザーが依存の追加を承認した(2026-12-08)ため、自前の実装を削除し、Yams(6.3.0。libyamlを同梱し、Linuxでも動作する)に切り替えた。
自前の実装は、フロー形式、アンカー、ブロックスカラーを行番号付きのエラーとして拒否できた一方、YAMLの仕様の細部を自ら保守する必要があり、他のツールが出力したYAMLを読み込めなかった。
外部依存の追加はSPECで事前確認の対象としており、依存はCoreのローカルパッケージ(`Core/Package.swift`)に定義し、バージョンは `Core/Package.resolved` で固定する。

`YAMLDecoder`(`Codable`)ではなく、`Yams.compose` で `Node` の木を構築して走査する。
`DecodingError` は行番号を持たず、不明なキーも暗黙に無視するため、行番号付きのエラーとタイプミスの検出という要件を満たせない。
一方、`Node` は各ノードの行番号(`mark.line`)を保持しており、書き出しも `Node` から生成できる。
`Yams.Node` をテキストとドメイン型の間の唯一の中間表現とし、検証は木をドメイン型へ変換する1か所に集約する。
キー名はキーの `enum` のみで定義し、書き出しと読み込みで同じ名前を共有する。
値の型はYAMLの規則に従う(`yes` は真偽値、引用符付きの `"true"` は文字列)。
書き出し時は文字列を `represented()` に通し、別の型として読み戻される文字列を引用符で囲む。

**クエリはチャンネルの下に入れ子にする。**
クエリとチャンネルを別々のリストにしてチャンネルIDで関連付ける形式では、存在しないチャンネルを参照するクエリを記述できてしまう。
入れ子にすれば、所属先のないクエリはファイルの構造上表現できないため、「クエリは必ず1つのチャンネルに所属する」という規則が検証コードなしで保証される。

**idを書き出す。**
アクティビティ履歴、サイドバーの折りたたみ状態、選択中のチャンネルはクエリとチャンネルのidに関連付けられているため、idを書き出しておけば、同じMacに読み込み直した際に履歴が維持される。
手作業での記述や別のMacへの移行を容易にするため、idは省略でき、省略した場合は新しいUUIDを割り当てる。
新しいidのクエリには比較対象となる前回の状態がないため、差分検出はイベントを生成しない。

**読み込みは置き換えにする。**
併合すると、同じクエリが重複したり、削除したい設定が残ったりするため、読み込み後の状態をファイルから予測できなくなる。
置き換えであれば、読み込み後の状態はファイルの内容と一致する。
ただし、この操作は取り消せないため、件数と追加するホストを確認ダイアログで提示する。
ホストは例外として既存の設定を保持し、未登録のホスト名のみを追加する。ホストはidではなくホスト名で参照するため、別のMacで書き出したファイルも読み込める。
トークンはホストごとに `gh auth login` で取得する必要があるため、追加するホストを確認ダイアログに表示する。

**ダイアログの表示中もパネルを開いたままにする。**
パネルはSpotlightと同様に、キーウィンドウでなくなると閉じる。
保存パネル、開くパネル、アラートはキーウィンドウを奪うため、対策しなければ操作の途中でパネルが閉じてしまう。
そこで、`CenteredPanelController.runModal` でモーダルの入れ子の深さを数え、深さが0より大きい間は `windowDidResignKey` でパネルを閉じないようにする。
モーダルが閉じた後は、パネルへキーを戻す。
