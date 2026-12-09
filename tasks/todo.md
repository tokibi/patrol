# Task List: Patrol

計画・主要コントラクト・発火ルールの詳細は `tasks/plan.md` を正とする。全タスク共通:

- TDDで進める(テスト → 失敗確認 → 実装 → 全テスト通過)。App層タスク(9〜12)はテストの代わりに手動確認
- 完了時に指定メッセージでコミットし、本ファイルのチェックを更新する

## Phase 1: Core基盤

### Task 1: Coreパッケージscaffoldとドメインモデル

**Description:** `.gitignore` とSwift Package `Core` を作り、全コンポーネントが使うドメインモデル(`PullRequest` / `Issue` / `NotificationItem` / `Snapshot`)を定義する。以降のテストで使い回す `TestData` ヘルパー(全引数デフォルト値付きのファクトリ)もテスト側に作る。

**Acceptance criteria:**
- [x] plan.mdのシグネチャ通りのモデルが `public` なmemberwise init付きで定義され、rawValueがGraphQL列挙値と一致する
- [x] `PullRequest.isCIFailing` が failure/error でtrue、success/pending でfalse
- [x] `.gitignore` が `.DS_Store` / `.build/` / `build/` / `DerivedData/` / `Patrol.xcodeproj/` を含む

**Verification:**
- [x] `cd Core && swift test` がパス(swift-tools-version 6.3、platforms `.macOS(.v14)`)

**Dependencies:** None

**Files likely touched:** `.gitignore`, `Core/Package.swift`, `Core/Sources/Core/Models.swift`, `Core/Tests/CoreTests/ModelsTests.swift`

**Estimated scope:** S(4ファイル・新規)

- [x] 完了 → コミット: `feat: scaffold Core package with domain models`

### Task 2: TokenProvider(gh auth token)

**Description:** プロセス実行を `CommandRunning` プロトコルで抽象化し、`gh auth token` の出力をtrimしてメモリキャッシュする `TokenProvider` actorを作る。ghの未インストール・未ログインをそれぞれ判別可能なエラーにする。

**Acceptance criteria:**
- [x] トークンをtrimして返し、2回目はキャッシュ(runner呼び出し1回)。`forceRefresh: true` で再実行
- [x] `executableNotFound`(exit 127)→ `.ghNotInstalled`、非0終了・空出力 → `.notLoggedIn(stderr)`
- [x] `ProcessCommandRunner` は `/usr/bin/env` 経由で起動し、`waitUntilExit` の前にパイプを読み切る(大出力デッドロック回避)

**Verification:**
- [x] `cd Core && swift test` がパス(FakeRunnerモック5ケース + 実プロセスsmoke 2ケース)

**Dependencies:** Task 1

**Files likely touched:** `Core/Sources/Core/Auth/CommandRunner.swift`, `Core/Sources/Core/Auth/TokenProvider.swift`, `Core/Tests/CoreTests/TokenProviderTests.swift`

**Estimated scope:** S(3ファイル)

- [x] 完了 → コミット: `feat: add TokenProvider backed by gh CLI`

### Task 3: GitHubClient — GraphQLでPR/issue取得

**Description:** エンドポイント注入可能な `GitHubClient` を作り、plan.mdのGraphQLクエリ(エイリアスで3検索を1本化)で `viewerLogin()` と `fetchItems()` を実装する。部分エラーはセクション単位のnilで表現し、HTTPステータス処理は共通関数に切り出す(Task 4でも使う)。

**Acceptance criteria:**
- [x] `fetchItems` が3セクションをデコードする(CIState/ReviewDecisionのマッピング、`statusCheckRollup` null → `.none` を含む)
- [x] GraphQL部分エラー(`myPRs: null` + errors)→ `myPRs == nil`・他セクション非nil。`data: null` + errors → `.graphQL(messages)`
- [x] 401 → `.unauthorized`、403 + `X-RateLimit-Reset` → `.rateLimited(resetAt:)`

**Verification:**
- [x] `cd Core && swift test` がパス(`URLProtocol` スタブでHTTP層をモック)

**Dependencies:** Task 1(モデル)

**Files likely touched:** `Core/Sources/Core/GitHubClient/GitHubClient.swift`, `Core/Tests/CoreTests/GitHubClientTests.swift`

**Estimated scope:** M(2ファイルだがデコードとエラー処理が厚い)

- [x] 完了 → コミット: `feat: add GitHubClient with GraphQL PR/issue fetching`

### Task 4: GitHubClient — RESTで通知取得(条件付きリクエスト)

**Description:** `GET /notifications` を `If-Modified-Since` 条件付きリクエストで叩く `fetchNotifications` を `GitHubClient` のextensionとして実装する。304と200を `NotificationsResult` で区別し、`Last-Modified` / `X-Poll-Interval` ヘッダを呼び出し側に返す。通知のAPI URLからブラウザ用webURLを導出する。

**Acceptance criteria:**
- [x] 200: デコードした items と `lastModified` / `pollInterval` が返る。webURLが PullRequest → `/pull/N`、Issue → `/issues/N`、`subject.url` null・未知type → リポジトリトップになる
- [x] 304: 引数の `ifModifiedSince` がヘッダとして送信され `.notModified(pollInterval:)` が返る。引数nilなら `If-Modified-Since` を送らない

**Verification:**
- [x] `cd Core && swift test` がパス

**Dependencies:** Task 3(共通ステータス処理)

**Files likely touched:** `Core/Sources/Core/GitHubClient/Notifications.swift`, `Core/Tests/CoreTests/NotificationsTests.swift`

**Estimated scope:** S(2ファイル)

- [x] 完了 → コミット: `feat: add REST notifications fetching with conditional requests`

## Checkpoint 1: データ取得基盤

- [x] `cd Core && swift test` 全件パス(19テスト)
- [x] (任意)実トークンでplan.mdのGraphQLクエリを投げ、スキーマ想定を実データ確認(2026-07-16実施: 3セクション・statusCheckRollupの位置・reviewDecision値・REST通知のLast-Modified/X-Poll-Intervalヘッダすべて想定通り)

## Phase 2: 監視ロジック

### Task 5: SnapshotDiff — 差分イベント検出

**Description:** 新旧スナップショットから通知対象イベントを検出する純粋関数を作る。アプリの核なのでテーブル駆動テスト(`(name, old, new, expected)` の配列)で最も厚くテストする。発火ルールはplan.mdの「差分イベントの発火ルール」を正とする。

**Acceptance criteria:**
- [x] 初回(old nil)は空。新レビュー依頼・新着通知はid差分で発火し、既存では発火しない
- [x] CI: success→failure ○ / pending→failure ○ / failure→success は `ciRecovered` / pending→success ✕
- [x] レビュー: →approved ○ / →changesRequested ○ / 変化なし ✕。oldにない新規PRはCI/レビューイベントを発火しない

**Verification:**
- [x] `cd Core && swift test` がパス(テーブル駆動17ケース)

**Dependencies:** Task 1

**Files likely touched:** `Core/Sources/Core/Polling/SnapshotDiff.swift`, `Core/Tests/CoreTests/SnapshotDiffTests.swift`

**Estimated scope:** S(2ファイル)

- [x] 完了 → コミット: `feat: add snapshot diff event detection`

### Task 6: PollingService — tick実行とエラー処理

**Description:** `GitHubFetching` プロトコル(モック差し替え点)を定義し、1tick分のオーケストレーション(fetch → 304/部分エラー補完 → 差分検出 → スナップショット更新)とエラー処理(401リトライ / レート制限延期 / ネットワーク断)を actor に実装する。時刻は `now` クロージャで注入する。

**Acceptance criteria:**
- [x] 正常系: 初回tickはイベントなし、2回目で差分イベント。`ifModifiedSince` に前回の `Last-Modified` を渡し、304なら前回通知を保持して再通知しない。nilセクションは前回値で補完
- [x] 401 → `refreshToken()` + 1回リトライ(成功なら `.updated`、再失敗で `.failed(.auth)`)。ネットワークエラー → `.failed(.network)` でスナップショット保持、復帰後は失敗前との差分でイベントが出る
- [x] レート制限: reset前のtickはAPIを呼ばず即 `.failed(.rateLimited)`、`now` を進めると再開。`effectiveInterval` は max(ユーザー設定, X-Poll-Interval)

**Verification:**
- [x] `cd Core && swift test` がパス(MockClientで呼び出し回数・受信ヘッダを検証、8ケース)

**Dependencies:** Task 3, 4, 5

**Files likely touched:** `Core/Sources/Core/Polling/PollingService.swift`, `Core/Tests/CoreTests/PollingServiceTests.swift`

**Estimated scope:** M(2ファイルだが状態機械が厚い)

- [x] 完了 → コミット: `feat: add PollingService with error handling and rate-limit deferral`

### Task 7: Notifier — イベント→通知内容の変換

**Description:** イベント列を `NotificationPrefs`(4トグル)でフィルタし、タイトル・本文・URLを持つ `NotificationContent` に変換する純粋関数を作る。本文はPR系 `"o/r#12 <title>"`、通知 `"o/r <title>"`。

**Acceptance criteria:**
- [x] 各イベント種別のタイトル・body・url(PRの `url` / 通知の `webURL`)のマッピングが正しい
- [x] prefsがfalseの種別は出力されない(`ciFailure` は ciFailed/ciRecovered、`reviewDecision` は approved/changesRequested の両方を制御)

**Verification:**
- [x] `cd Core && swift test` がパス

**Dependencies:** Task 5(Event型)

**Files likely touched:** `Core/Sources/Core/Notifier.swift`, `Core/Tests/CoreTests/NotifierTests.swift`

**Estimated scope:** XS〜S(2ファイル)

- [x] 完了 → コミット: `feat: add Notifier event-to-content mapping with prefs`

### Task 8: AppState — @Observableなアプリ状態

**Description:** UI層が表示する唯一の状態 `AppState`(`@Observable @MainActor`)を作る。snapshot / lastUpdated / status に加え、バッジ件数(レビュー依頼数+未読通知数)とCI失敗フラグを導出する。

**Acceptance criteria:**
- [x] 空snapshotで badgeCount 0 / hasCIFailure false
- [x] レビュー依頼2 + 通知1 + CI失敗PR1 のsnapshotで badgeCount 3 / hasCIFailure true

**Verification:**
- [x] `cd Core && swift test` がパス(`@MainActor` テストクラス)

**Dependencies:** Task 1

**Files likely touched:** `Core/Sources/Core/AppState.swift`, `Core/Tests/CoreTests/AppStateTests.swift`

**Estimated scope:** XS(2ファイル)

- [x] 完了 → コミット: `feat: add observable AppState`

## Checkpoint 2: Core完成(App層へのゲート)

- [x] `cd Core && swift test` 全件パス(35テスト)
- [x] SPEC.mdのエラー処理要件(ネットワーク/認証/レート制限/部分エラー)に対応するテストが存在する(PollingServiceTests)
- [x] **Xcode本体がインストール済みで `xcodebuild -version` が通る**(Xcode 26.6確認済み)
- [x] 人間レビュー(`/build auto` の一括承認により省略)

## Phase 3: App層(要Xcode。テストなし・手動確認)

### Task 9: アプリターゲットscaffold(XcodeGen + MenuBarExtra)

**Description:** `project.yml`(XcodeGen定義: LSUIElement、ad-hoc署名、SWIFT_VERSION 6.0、Coreパッケージ依存)と最小の `@main` App(`MenuBarExtra` + `.menuBarExtraStyle(.window)` に固定テキスト)を作り、ビルド・起動できる状態にする。

**Acceptance criteria:**
- [x] `xcodegen generate` → `xcodebuild` が成功する
- [x] 起動するとメニューバーにアイコンが出てクリックでポップオーバーが開き、Dockにアイコンが出ない(プロセス常駐とLSUIElement=1は確認済み。メニューバー表示の目視は最終確認に含める)

**Verification:**
- [x] 手動確認: `open build/Build/Products/Debug/Patrol.app`(起動・常駐を確認)

**Dependencies:** Checkpoint 2(Xcodeインストール)

**Files likely touched:** `project.yml`, `App/GHMenubarApp.swift`, `App/Info.plist`(XcodeGen生成設定)

**Estimated scope:** S(2〜3ファイル)

- [x] 完了 → コミット: `feat: scaffold menu bar app target with XcodeGen`

### Task 10: AppController — 起動とポーリングループの結線

**Description:** Coreの部品を結線する `@MainActor` な `AppController` を作る。起動時に token取得 → `viewerLogin()` 疎通確認 → ポーリングループ(tick → AppState反映 → `effectiveInterval` でsleep)。UserDefaultsキー(`pollInterval` / エンドポイント2種)を `DefaultsKey` enumに集約する。通知はこの時点ではprint出力でよい。メニューバーアイコンを `MenuBarLabel`(バッジ件数、CI失敗で警告アイコン)に差し替える。

**Acceptance criteria:**
- [x] 起動後、実データがポーリングされ `AppState.lastUpdated` が更新され続ける(2tick連続成功をログで確認)
- [x] `.failed(.auth)` でループを抜けて `.authError`(再ログイン手順)を表示。token取得失敗時も同様(実装済み。gh auth logoutでの実地確認はユーザーの最終確認項目)
- [x] `.failed` でも前回snapshotは表示に残る(statusのみ変化)

**Verification:**
- [x] 手動確認: 起動して1分待ちポーリングを確認(polled 2回、events=0)。gh auth logout での authError 表示はユーザーの最終確認項目に残す

**Dependencies:** Task 2〜9

**Files likely touched:** `App/AppController.swift`, `App/MenuBarLabel.swift`, `App/GHMenubarApp.swift`

**Estimated scope:** M(3ファイル)

- [x] 完了 → コミット: `feat: wire polling loop into app via AppController`

### Task 11: PopoverView — 4セクションUI

**Description:** ポップオーバー本体(幅360・高さ最大480程度のScrollView)。ヘッダに「最終更新: N分前」+ status非okのときの警告文。4セクション(レビュー依頼 / 自分のPR / issue / 通知)、PR行にはCI・レビュー状態アイコン、isDraftは薄く。行クリックでブラウザを開く。フッタに「設定...」(`SettingsLink`)と「終了」。

**Acceptance criteria:**
- [x] 実アカウントで4セクションが表示され、空セクションは「なし」を薄く表示(実装済み。目視はユーザー最終確認)
- [x] 行クリックで該当ページがブラウザで開く(通知行は `webURL ?? リポジトリURL`)(実装済み。目視はユーザー最終確認)
- [x] ネットワーク断で警告表示に変わり、復帰で自動的に戻る(実装済み。目視はユーザー最終確認)

**Verification:**
- [x] ビルド成功・起動してポーリング継続・クラッシュなしを確認。UI目視(4セクション/クリック/警告表示)はユーザー最終確認項目へ

**Dependencies:** Task 10

**Files likely touched:** `App/PopoverView.swift`, `App/GHMenubarApp.swift`

**Estimated scope:** M(2ファイルだがUI密度が高い)

- [x] 完了 → コミット: `feat: add popover UI with four sections`

### Task 12: macOS通知と設定画面

**Description:** `UNUserNotificationCenter` ラッパー(許可要求、通知クリックでURLを開くdelegate)を作り、AppControllerのprintを差し替える。`NotificationPrefs` は毎tick UserDefaultsから構築(設定変更を即反映)。設定画面(`Form` + `@AppStorage`): ポーリング間隔Picker / 通知トグル4種 / エンドポイントTextField(次回起動で反映と注記)/ ログイン時自動起動(`SMAppService`)。

**Acceptance criteria:**(実装・ビルド・起動確認済み。以下3点は対話が必要なためユーザー最終確認項目)
- [ ] 初回起動で通知許可ダイアログが出る。差分イベント(テストリポジトリでレビュー依頼を付ける等)で通知が届き、クリックで該当ページが開く
- [ ] 設定で通知OFFにしたイベント種別は通知されない
- [ ] 自動起動ONで `SMAppService.mainApp.status` がenabledになる

**Verification:**
- [x] ビルド成功・起動・常駐を確認。上記3点の実地確認はユーザーへ

**Dependencies:** Task 10(Task 11と並行可)

**Files likely touched:** `App/UserNotificationPresenter.swift`, `App/SettingsView.swift`, `App/AppController.swift`, `App/GHMenubarApp.swift`

**Estimated scope:** M(4ファイル)

- [x] 完了 → コミット: `feat: add macOS notifications and settings window`

## Checkpoint 3: 完成

- [x] メニューバー常駐・バッジ表示・ポップオーバー4セクション表示をユーザー確認済み(2026-07-16)
- [ ] 残りのSuccess Criteria手動確認(任意): 通知の実受信(テストリポジトリでレビュー依頼)、通知トグルOFFの動作、自動起動、`gh auth logout` 時の再ログイン案内表示
- [ ] 人間レビュー

## Phase 4: ポップオーバー一覧性改善(2026-07-16追加)

### Task 13: AppState — セクション別件数への置き換え

**Description:** メニューバーをセクション別のアイコン+数値表示にするため、`AppState.badgeCount`(レビュー依頼+通知の合算)を廃止し、`reviewRequestedCount` / `unreadNotificationCount` に置き換える。`hasCIFailure` は据え置き。

**Acceptance criteria:**
- [x] `reviewRequestedCount` / `unreadNotificationCount` がsnapshotから導出される(snapshot nilなら0)
- [x] `badgeCount` が削除され、参照箇所が残っていない(MenuBarLabelは合算表示のまま新プロパティに適応、再設計はTask 14)

**Verification:**
- [x] `cd Core && swift test` がパス(35テスト)+ Appビルド成功

**Dependencies:** Task 8

**Files likely touched:** `Core/Sources/Core/AppState.swift`, `Core/Tests/CoreTests/AppStateTests.swift`

**Estimated scope:** XS(2ファイル)

- [x] 完了 → コミット: `feat: replace badge count with per-section counts in AppState`

### Task 14: 3列ポップオーバーとメニューバーのセクション別表示

**Description:** PopoverViewを3列マルチカラム(PR列=レビュー依頼+自分のPR / issue列 / 通知列、各列独立スクロール、幅760・高さ520程度)に作り変える。各セクションヘッダに件数+警告を表示。MenuBarLabelをセクション別のアイコン+数値(レビュー依頼 / 通知、0件は数値非表示、CI失敗で警告アイコン)にする。

**Acceptance criteria:**
- [x] ポップオーバーが3列で表示され、スクロールなしで全セクションの件数・状態が見える(ユーザー確認済み)
- [x] 各列が独立してスクロールし、行クリックでブラウザが開く(既存動作の維持)
- [x] メニューバーにレビュー依頼数・通知数がアイコン+数値で出る(0件は数値非表示)。CI失敗時に警告アイコン(ユーザー確認済み)

**Verification:**
- [x] ビルド成功・起動・目視確認(2026-07-16)。追加修正: メニューバーはImageRendererでテンプレート画像化+fixedSize、見出しのsticky廃止、設定ウィンドウの前面化

**Dependencies:** Task 13

**Files likely touched:** `App/PopoverView.swift`, `App/MenuBarLabel.swift`

**Estimated scope:** S(2ファイル)

- [x] 完了 → コミット: `feat: redesign popover with three-column layout and per-section menu bar counts`

## Checkpoint 4: 一覧性改善

- [x] `cd Core && swift test` 全件パス(35テスト)
- [x] 3列表示・メニューバー表示・設定ウィンドウ前面化のユーザー確認(2026-07-16。その後2列+ゆとりレイアウトに改善)

## Phase 5: カスタムセクション(2026-07-16追加)

コントラクトの詳細は `tasks/plan.md` の「Phase 5 主要コントラクト」を正とする。

### Task 15: SectionConfig / WorkItem / SectionConfigStore

**Description:** セクション定義(`SectionConfig`: 名前+クエリ+通知3トグル+バッジトグル)、PR/issue混在を表す `WorkItem`、UserDefaults永続化の `SectionConfigStore`(未保存ならプリセット3種)を作る。

**Acceptance criteria:**
- [x] `SectionConfig` がCodableでencode→decodeラウンドトリップする
- [x] `SectionConfigStore.load()` が未保存時にプリセット3種(レビュー依頼/自分のPR/アサインissue)を返し、`save()` 後は保存値を返す
- [x] `WorkItem` のid・`pullRequest` アクセサが正しい

**Verification:** `cd Core && swift test`

**Dependencies:** None / **Files:** `Core/Sources/Core/Models.swift`, `Core/Sources/Core/Sections.swift`, `Core/Tests/CoreTests/SectionsTests.swift` / **Scope:** S

- [x] 完了 → コミット: `feat: add section config model, work item, and persistent store`

### Task 16: GitHubClient — 動的セクションクエリ

**Description:** `fetchItems`/`ItemsResult` を `fetchSections(_ configs:) -> [SectionFetchResult]` に置き換える。エイリアス `s0..sN` + GraphQL variablesで1クエリに束ね、`__typename` でPR/issueを判別。GraphQL部分エラーはセクション単位の `errorMessage` に対応付ける。

**Acceptance criteria:**
- [x] 2セクション(PRクエリ/issueクエリ)が1リクエストでデコードされ、送信ボディのvariablesに各クエリ文字列が入る
- [x] 部分エラー: `s1: null` + errors(path: s1)→ 該当セクションのみ `items == nil` + `errorMessage`
- [x] 401/403系のステータス処理は従来通り(既存checkStatusを共用)。旧fetchItemsはTask 18の切り替え時に削除(コンパイル可能な状態を保つため追加のみ)

**Verification:** `cd Core && swift test`

**Dependencies:** Task 15 / **Files:** `Core/Sources/Core/GitHubClient/GitHubClient.swift`, `Core/Tests/CoreTests/GitHubClientTests.swift` / **Scope:** M

- [x] 完了 → コミット: `feat: fetch user-defined sections via dynamic GraphQL query`

### Task 17: Snapshot/SnapshotDiff の一般化(17〜19は1コミットに統合: 62c85ce)

**Description:** `Snapshot` を `sections: [SectionSnapshot]` + `notifications` に再定義し、`Event` にセクション情報を内包させる。差分はセクションidで対応付け、oldに存在しないセクションはイベントを出さない(新規セクション/定義変更直後の抑制がここで自然に効く)。

**Acceptance criteria:**
- [x] newMatch: セクション内に新idが現れたら発火(PR/issueとも)。既存では発火しない
- [x] CI/レビュー変化: 同一セクション同一idのPRで従来ルール通り発火
- [x] oldに存在しないセクションid・初回(old nil)はイベントなし

**Verification:** `cd Core && swift test`(テーブル駆動を移植・拡張)

**Dependencies:** Task 15 / **Files:** `Core/Sources/Core/Polling/SnapshotDiff.swift`, `Core/Sources/Core/Models.swift`, `Core/Tests/CoreTests/SnapshotDiffTests.swift` / **Scope:** M

- [x] 完了 → コミット: `feat: generalize snapshot diff to user-defined sections`

### Task 18: PollingService — 動的セクションと定義変更抑制

**Description:** `tick(configs:)` に変更。セクションの前回値補完・差分をidで対応付け、**クエリが変わったセクションは前回値補完と差分の対象から外す**(=そのtickは通知されない)。エラー処理・304・レート制限の挙動は維持。

**Acceptance criteria:**
- [x] 2tick目で newMatch が出る / 304で通知保持 / 部分エラーは前回値補完(すべてセクション版で)
- [x] クエリを変更したセクションは変更直後のtickでイベントを出さず、次のtickから差分が出る
- [x] 401リトライ / レート制限延期 / ネットワークエラーの挙動が維持されている

**Verification:** `cd Core && swift test`

**Dependencies:** Task 16, 17 / **Files:** `Core/Sources/Core/Polling/PollingService.swift`, `Core/Tests/CoreTests/PollingServiceTests.swift` / **Scope:** M

- [x] 完了 → コミット: `feat: poll user-defined sections with definition-change suppression`

### Task 19: Notifier / AppState の一般化

**Description:** `NotificationPrefs` を廃止し、イベントに内包された `SectionConfig` のトグルでフィルタする `Notifier.contents(for:newNotificationEnabled:)` に変更。`AppState` は `configs` を持ち、badgeCount=バッジONセクションの合計、hasCIFailure=CI通知ONセクション内の失敗PR、に再定義。

**Acceptance criteria:**
- [x] newMatch/CI系/レビュー系がそれぞれのセクショントグルでフィルタされる。newMatchのtitleは「\(セクション名)に追加」
- [x] badgeCountがincludeInBadgeのセクションだけ合算される。hasCIFailureがnotifyOnCIChangeのセクションだけ見る

**Verification:** `cd Core && swift test`

**Dependencies:** Task 17 / **Files:** `Core/Sources/Core/Notifier.swift`, `Core/Sources/Core/AppState.swift`, 対応テスト2本 / **Scope:** S

- [x] 完了 → コミット: `feat: drive notifications and badge from per-section settings`

### Task 20: SectionQueryForm — フォーム⇄クエリ変換

**Description:** フォームUI(種別/対象/ラベル含む・除く/リポジトリ)の背後のモデル。`buildQuery()` でクエリ文字列を生成し、`init?(parsing:)` で表現可能なクエリを解析(不能ならnil→詳細モード)。

**Acceptance criteria:**
- [x] 代表的な組み合わせのbuildQueryが正しい(例: PR+レビュー依頼+label:need_review → `is:open is:pr review-requested:@me label:need_review`)
- [x] parsing: buildQueryの出力をラウンドトリップできる。未知の修飾子や引用符付きはnil

**Verification:** `cd Core && swift test`

**Dependencies:** None / **Files:** `Core/Sources/Core/SectionQueryForm.swift`, `Core/Tests/CoreTests/SectionQueryFormTests.swift` / **Scope:** S

- [x] 完了 → コミット: `feat: add form model that builds and parses section queries`

### Task 21: App — 動的セクションの表示

**Description:** AppControllerが毎tick `SectionConfigStore` からconfigsを読み `tick(configs:)` に渡し、`AppState.configs` を更新。PopoverViewは左列をセクション設定順の動的ゾーン(先頭が可変、以降は件数に応じた高さ)で描画し、セクションエラーはゾーン内に表示。MenuBarLabelはbadgeCount+通知数に変更。

**Acceptance criteria:**
- [x] プリセット3セクションで従来と同等の表示・通知が動く
- [x] メニューバーがバッジONセクション合計+通知数になる

**Verification:** ビルド成功・起動・ポーリング確認(print)

**Dependencies:** Task 15〜19 / **Files:** `App/AppController.swift`, `App/PopoverView.swift`, `App/MenuBarLabel.swift` / **Scope:** M

- [x] 完了 → コミット: `feat: render user-defined sections in popover and menu bar`

### Task 22: App — 設定画面のセクションエディタ

**Description:** 設定画面をタブ化(一般/セクション)し、セクション一覧(並び替え・追加・削除・最大10)と編集UI(名前、フォームモード⇄詳細モード、通知3トグル、バッジトグル)を作る。保存は `SectionConfigStore` 経由、反映は次tick。

**Acceptance criteria:**
- [x] セクションの追加・編集・削除・並び替えができ、次のtickからポップオーバーに反映される
- [x] フォームで組めない既存クエリは詳細モードで開く。フォーム⇄詳細の切り替えができる
- [x] `label:need_review` のセクションが作れる(実地はCheckpoint 5)

**Verification:** ビルド成功・起動・操作確認

**Dependencies:** Task 20, 21 / **Files:** `App/SettingsView.swift`, `App/SectionEditorView.swift`(新規) / **Scope:** M

- [x] 完了 → コミット: `feat: add section editor to settings`

## Checkpoint 5: カスタムセクション完成

- [x] `cd Core && swift test` 全件パス(49テスト)
- [ ] プリセット3セクションが従来同等に動く(ユーザー確認)
- [ ] `label:need_review` セクションを実際に作り、ラベル付与で通知が来る(ユーザー確認)

## Phase 7: グローバルショートカット(2026-07-16追加。設計は `tasks/plan.md` の「Phase 7 設計メモ」を正とする。Phase 6はplan.mdのみに記載)

### Task 25: KeyboardShortcuts導入と設定画面の録画欄

**Description:** `project.yml` の `packages:` に [KeyboardShortcuts](https://github.com/sindresorhus/KeyboardShortcuts)(from: 2.0.0)を追加してPatrolターゲットに依存させる(Coreには追加しない)。`KeyboardShortcuts.Name.togglePopover` を定義し、一般設定に録画欄 `KeyboardShortcuts.Recorder("ポップオーバーの表示/非表示", name: .togglePopover)` を追加する。デフォルトショートカットは設定しない。

**Acceptance criteria:**
- [x] `xcodegen generate` → `xcodebuild` が成功する(SPM依存が解決される)
- [ ] 一般設定に録画欄が表示され、キーを押すと記録・×で解除できる(実装済み。目視はユーザー確認)
- [ ] 初期状態は未設定(空欄)(同上)

**Verification:**
- [ ] 手動確認: 設定を開いて録画欄でキーの登録・解除ができる

**Dependencies:** None / **Files:** `project.yml`, `App/AppController.swift`(Name定義), `App/SettingsView.swift` / **Scope:** S

- [x] 完了 → コミット: `feat: add KeyboardShortcuts recorder to general settings`

### Task 26: ホットキーでポップオーバーをトグル

**Description:** `AppController.start()` で `KeyboardShortcuts.onKeyUp(for: .togglePopover)` を購読し、`togglePopover()` を実装する。自アプリの `NSStatusBarWindow` から `NSStatusBarButton` を探して `performClick` する(クリック自体がトグルなので開閉どちらもこれ1つ)。開く前に `NSApp.activate()` を呼びキーフォーカスを移す。ボタンが見つからない場合は何もしない。

**Acceptance criteria:**(実装・ビルド済み。動作はユーザー確認)
- [ ] ショートカット登録後、他アプリがアクティブな状態でキーを押すとポップオーバーが開き、もう一度押すと閉じる
- [ ] 録画欄で解除するとキーに反応しなくなる。未設定のまま起動しても従来動作(クリック開閉・右クリックメニュー)に影響がない

**Verification:**
- [ ] 手動確認: 上記2点 + 既存の左クリック・右クリック動作が無傷であること

**Dependencies:** Task 25 / **Files:** `App/AppController.swift` / **Scope:** S

- [x] 完了 → コミット: `feat: toggle popover with a configurable global shortcut`

## Checkpoint 6: グローバルショートカット完成

- [ ] `cd Core && swift test` 全件パス(Coreは無変更のため既存49テストの回帰確認のみ)
- [ ] SPEC.md Success Criteriaのショートカット項目をユーザー確認(登録→他アプリ使用中に開閉/解除→無反応/未設定→従来同一)

## Phase 8: ペイン幅のリサイズ(2026-07-16追加)

### Task 27: ドラッグでのペイン幅・全体幅リサイズ

**Description:** サイドバー幅(200固定)・通知列幅(可変等分)をUserDefaults永続化の `@State` に変え、ペイン境界のDividerに±4pxの不可視ドラッグハンドル(ホバーで左右リサイズカーソル)を重ねる。ウィンドウ左右端にも幅6pxの不可視ハンドルを置き、全体幅を変える(MenuBarExtraウィンドウはコンテンツサイズに追従)。アイテム一覧は残り幅を取る。どの操作でもアイテム一覧が最小幅を割らないよう動的にクランプする。

**Acceptance criteria:**
- [ ] サイドバー/一覧境界・一覧/通知境界・ウィンドウ左右端のドラッグでそれぞれ幅が変わり、再起動後も維持される
- [ ] どの操作でもアイテム一覧が最小幅を割らない。通知ペイン非表示時・設定画面でも壊れない

**Verification:**
- [ ] 手動確認: 上記2点 + 境界ホバーでカーソルがリサイズ形状に変わる

**Dependencies:** None / **Files:** `App/PopoverView.swift`, `App/AppController.swift`(DefaultsKey追加) / **Scope:** M

- [x] 完了 → コミット: `feat: make popover panes and window width resizable by dragging`(カーソル安定化・再表示時の再クランプ・ファイル分割のfix/refactorコミットを含む)

### Task 28: ペイン幅の独立モデルへの転換

設計は `tasks/plan.md` の「Phase 8 設計メモ: ペイン幅の独立モデル」を正とする。

**Description:** 全体幅を保存して一覧が残り幅を取る現行モデルを、各ペインが自分の幅を持ち全体幅を導出するモデルに転換する。`workColumnWidth` を新設(旧 `popoverWidth` から初回移行)し、境界ドラッグは隣接2ペイン間の転送、ウィンドウ左右端は一覧のみ増減、通知トグルはウィンドウ幅の増減に変える。`WidthDragHandle` は移動量ベースのAPI(`onDrag(dx)`/`onCommit`)に変更し、`reconcilePaneWidths()` を削除する。

**Acceptance criteria:**
- [ ] 通知ペインをトグルしても、サイドバー・アイテム一覧の幅は変わらず、ウィンドウ幅が通知列ぶんだけ増減する
- [ ] 境界ドラッグでウィンドウ幅は変わらず隣接2ペイン間で幅が移る。ウィンドウ左右端ドラッグで一覧の幅だけが変わる
- [ ] 各ペインのクランプ(sidebar 160〜400 / work 300以上 / notif 260〜700)が転送でも維持され、再起動後も各幅が復元される(旧 `popoverWidth` からの移行を含む)

**Verification:**
- [ ] ビルド成功 + 手動確認: 上記3点(特に「通知ペインを閉じて幅を調整→表示」で一覧が潰れないこと)

**Dependencies:** Task 27 / **Files:** `App/PopoverView.swift`, `App/PaneResizeHandle.swift`, `App/AppController.swift`(DefaultsKey), `SPEC.md`, `.interface-design/system.md` / **Scope:** M

- [x] 完了 → コミット: `feat: give each pane its own width and derive the window width`

### Task 29: 初回ドラッグ不発の修正 — acceptsFirstMouse

**Description:** ウィンドウが非キーのとき、NSViewのデフォルト(`acceptsFirstMouse == false`)では最初のクリックがアクティベーションに消費され `mouseDown` が届かず、初回ドラッグが不発になる(1〜2回で効くようになる症状の原因)。`HandleView` に `acceptsFirstMouse(for:) -> true` を追加し、あわせて `mouseDownCanMoveWindow -> false` でハンドル上のドラッグがウィンドウ移動と解釈される余地も塞ぐ。

**Acceptance criteria:**
- [ ] ポップオーバーを開いた直後や他アプリ操作後でも、1回目のドラッグからリサイズが始まる

**Verification:**
- [ ] ビルド成功 + 手動確認: ポップオーバーを開く→即座に境界をドラッグ、を数回繰り返して全て1回目で効く

**Dependencies:** Task 28 / **Files:** `App/PaneResizeHandle.swift` / **Scope:** XS

- [x] 完了 → コミット: `fix: accept first mouse so pane drags work on the first attempt`(※症状継続。Task 30-31で再調査)

### Task 30: ドラッグ不発の計測 — ハンドルへのログ仕込みと再現

仮説一覧は `tasks/plan.md` の「ドラッグ不発の仮説」を正とする。

**Description:** `HandleView` に `hitTest`(呼び出し座標と返り値)/ `mouseDown` / 最初の `mouseDragged` / `mouseUp` のprintログを一時的に仕込み、ハンドルのラベル(どの境界か)・`window.isKeyWindow`・`NSApp.isActive` を添える。バイナリを直接起動してstdoutをファイルにリダイレクトし、ユーザーが不発を再現したログから「不発時にどのイベントまで届いているか」を特定する。

**Acceptance criteria:**
- [ ] 不発の再現時に、hitTest/mouseDownの到達有無がログで判別できる

**Verification:**
- [ ] ビルド成功 + ユーザーの再現操作でログが取れている

**Dependencies:** Task 29 / **Files:** `App/PaneResizeHandle.swift` / **Scope:** XS(一時コード)

- [x] 完了(2026-07-17実施。結果: 不発時もhitTestは到達、mouseDownが不達 → H2確定。診断結果はplan.md参照。ログはTask 31で除去)

### Task 31: 計測結果に基づくドラッグ不発の修正

**Description:** Task 30でH2(NSHostingViewのジェスチャ認識器がmouseDownを奪う)が確定したため、`NSEvent.addLocalMonitorForEvents` で左マウスイベントをウィンドウ分配前に捕まえる方式に変更する。ハンドル領域内のmouseDownと、それに続くドラッグ列・mouseUpを消費して自前処理する(認識器と構造的に競合しない。右クリックメニューと同じ手法)。あわせてTask 30のログを除去する。

**Acceptance criteria:**
- [ ] どのハンドルでも毎回1回目からリサイズが効く
- [ ] デバッグログが残っていない

**Verification:**
- [ ] ビルド成功 + 手動確認: 各境界・ウィンドウ左右端で「開いて即ドラッグ」を10回程度試し全て成功。行クリック・サイドバーのドラッグ並び替え等の既存操作が無傷

**Dependencies:** Task 30 / **Files:** `App/PaneResizeHandle.swift`, `App/PopoverView.swift` / **Scope:** S

- [x] 完了 → コミット: `fix: capture pane drags with a local event monitor`

## Phase 9: セクション別APIホスト(GitHub.com/GHES併用)

設計・コントラクト・tickデータフローは `tasks/plan.md` の「Phase 9 設計メモ」を正とする。

### Task 32: GitHubHost + HostStore — ホスト定義とURL導出

**Description:** 名前付きホスト `GitHubHost`(id + hostname)と、UserDefaults(`hosts.v1`)への永続化 `HostStore` を新設する。エンドポイントURLはホスト名から規約で導出する(github.com → 既存 `.dotCom`、GHES → `https://HOST/api/graphql` / `https://HOST/api/v3`)。`GitHubHost.dotCom` はid固定で、`load()` は常にこれを先頭に含める。

**Acceptance criteria:**
- [x] `GitHubHost(hostname: "ghes.example.com").endpoint` がgraphQL=`https://ghes.example.com/api/graphql`、rest=`https://ghes.example.com/api/v3` を返し、`"github.com"` は `.dotCom` と一致する
- [x] `HostStore.load()` が未保存なら `[.dotCom]`、保存済みでもdotComが先頭に補完される
- [x] save→loadでラウンドトリップする

**Verification:**
- [x] `cd Core && swift test` がパス(66テスト)

**Dependencies:** None / **Files:** `Core/Sources/Core/Hosts.swift`, `Core/Tests/CoreTests/HostsTests.swift` / **Scope:** S

- [x] 完了 → コミット: `feat: add GitHubHost and HostStore with URL derivation`

### Task 33: SectionConfig.hostID / NotificationItemのホスト帰属

**Description:** `SectionConfig` に `hostID: UUID?`(nil = github.com)を追加する。旧保存データはキーなし→nilにデコード補完する(symbolName/isVisibleと同じ方式)。`NotificationItem` は `id` を `threadID` にリネームして `hostID: UUID`(initデフォルト = `GitHubHost.dotCom.id`)を追加し、`Identifiable` の `id` は `"\(hostID):\(threadID)"` の合成値にする(ホスト間のthread id衝突を排除)。既読API呼び出し側(App層のビルドはTask 37で修正)とSnapshotDiff/Notifierのコンパイルを通す。

**Acceptance criteria:**
- [x] hostIDキーのない旧JSONが `hostID == nil` でデコードできる(既存フィールドは従来通り)
- [x] 同じthreadIDでもhostIDが違えば `NotificationItem.id` が異なる
- [x] 既存のSnapshotDiff/Notifierテストが引き続きパスする(TestDataヘルパーの追随含む)

**Verification:**
- [x] `cd Core && swift test` がパス(67テスト)

**Dependencies:** Task 32 / **Files:** `Core/Sources/Core/Sections.swift`, `Core/Sources/Core/Models.swift`, `Core/Tests/CoreTests/SectionsTests.swift`, `Core/Tests/CoreTests/ModelsTests.swift` / **Scope:** S

- [x] 完了 → コミット: `feat: add host affiliation to SectionConfig and NotificationItem`

### Task 34: TokenProvider — ホスト別トークン

**Description:** `token()` を `token(hostname: String = "github.com", forceRefresh: Bool = false)` に変更し、`gh auth token --hostname <hostname>` を実行する。キャッシュをhostname単位の辞書にする。`forceRefresh` は該当ホストのみ再取得する。

**Acceptance criteria:**
- [x] hostnameごとに `--hostname` 付きでrunnerが呼ばれ、キャッシュもhostname単位(別ホストの取得が他ホストのキャッシュを壊さない)
- [x] 引数なし呼び出しは `github.com` として動く(`--hostname github.com` は同義)
- [x] 未ログインホストは `.notLoggedIn(stderr)` になる(他ホストには影響しない)

**Verification:**
- [x] `cd Core && swift test` がパス(70テスト)

**Dependencies:** None / **Files:** `Core/Sources/Core/Auth/TokenProvider.swift`, `Core/Tests/CoreTests/TokenProviderTests.swift` / **Scope:** S

- [x] 完了 → コミット: `feat: support per-host tokens in TokenProvider`

### Task 35: PollingService — ホスト別セクション取得とエラー分離

**Description:** `PollingService` のinitを `clientFor: (GitHubHost) -> any GitHubFetching`(host.id単位で内部キャッシュ)+ `refreshToken(hostname:)` に変更し、`tick(configs:hosts:)` でconfigをホスト別にグループ化して並列取得する。ホスト単位の失敗はそのホストのセクションだけ前回値補完+ホスト名入りerrorMessageにし、他ホストは通常更新する。レート制限の `deferUntil` をホスト単位の辞書にする。1ホストでも成功すれば `.updated`、全ホスト失敗時のみ `.failed`(auth > rateLimited > network)。一覧にないhostIDのセクションは空+「ホストが見つかりません」。通知はこのタスクでは従来通り(dotComクライアント経由)でよい。

**Acceptance criteria:**
- [x] 2ホスト構成で片方のfetchSectionsが失敗(auth/network/rateLimited)しても、もう片方のセクションは更新され outcome が `.updated`。失敗ホストのセクションはクエリ既知なら前回値+errorMessage
- [x] レート制限中のホストだけがスキップされ、resetAt経過後に再取得される
- [x] 全ホスト失敗で `.failed`(優先順の検証含む)。ホスト1つ(github.comのみ)の全テストシナリオが従来と同一挙動(既存テストは簡便イニシャライザ経由で無変更のままパス)
- [x] 401→該当ホストの `refreshToken(hostname)` →1回リトライ

**Verification:**
- [x] `cd Core && swift test` がパス(76テスト)

**Dependencies:** Task 32, 33 / **Files:** `Core/Sources/Core/Polling/PollingService.swift`, `Core/Tests/CoreTests/PollingServiceTests.swift` / **Scope:** M

- [x] 完了 → コミット: `feat: fetch sections per host with isolated failures`

### Task 36: PollingService — 通知のマルチホスト統合

**Description:** 通知取得を全ホストに拡張する。`lastModified` / `X-Poll-Interval` をホスト単位の辞書にし、取得した通知に `hostID` を付与して全ホスト分を `updatedAt` 降順にマージする。失敗ホストの通知は前回スナップショットの該当ホスト分を維持する。`effectiveInterval` は全ホストのX-Poll-Intervalの最大値を使う。`markNotificationsRead(ids)` は除去に加えて該当ホストの `lastModified` だけリセットする。コメント抜粋の充填(enrich)は通知の `hostID` に対応するクライアントで行う。

**Acceptance criteria:**
- [x] 2ホストの通知がマージされ `updatedAt` 降順で並ぶ。304のホストは前回値維持
- [x] 片ホスト失敗時、そのホストの通知だけ前回値が残り他ホストは更新される
- [x] 既読化で該当ホストのlastModifiedのみリセットされる(他ホストは条件付きリクエスト継続)
- [x] enrichが通知の帰属ホストのクライアントで `fetchComment` を呼ぶ

**Verification:**
- [x] `cd Core && swift test` がパス(82テスト)

**Dependencies:** Task 35 / **Files:** `Core/Sources/Core/Polling/PollingService.swift`, `Core/Tests/CoreTests/PollingServiceTests.swift` / **Scope:** M

- [x] 完了 → コミット: `feat: merge notifications across hosts`

### Task 37: AppController — ホスト別クライアント結線と既読ルーティング

**Description:** `AppController` を新しいPollingService initに追随させる。`HostStore` を毎tick読み直して `tick(configs:hosts:)` に渡し、`clientFor` でホスト別 `GitHubClient` を生成(トークンは `token(hostname:)`)する。起動時のグローバル疎通ゲート(viewerLogin)は廃止し、gh未インストール検出のみ全体の `authError` とする。既読化(1件/全件)は `item.hostID` から該当クライアントへ `markNotificationRead(threadID:)` をルーティングする。レガシー移行: 旧 `graphQLURL`/`restBaseURL` がdotCom以外なら、URLホスト名からGitHubHostを作って一覧に追加し、hostID未設定の全セクションをそのホストに付け替えてから旧キーを削除する。

**Acceptance criteria:**
- [x] github.comのみの構成で従来と同一挙動(起動→ポーリング→通知→既読化)※起動〜初回ポーリングはスモーク確認済み、既読化はCheckpoint 8で確認
- [x] ホスト追加が再起動なしで次tickから反映される(毎tick `HostStore.load()`)
- [x] 全件既読がホストごとの `markAllNotificationsRead` に分かれて呼ばれる
- [x] 旧エンドポイント設定(カスタムURL)からの移行で、既存セクションが新ホストに付け替わる

**Verification:**
- [x] `xcodegen && xcodebuild build` 成功 + スモーク実行で初回ポーリング成功(sections=[1/1/0/21] notif=9)。UI操作の確認はCheckpoint 8

**Dependencies:** Task 34, 35, 36 / **Files:** `App/AppController.swift` / **Scope:** M

- [x] 完了 → コミット: `feat: wire per-host clients and read routing in AppController`

### Task 38: 設定画面 — ホスト一覧エディタ

**Description:** `GeneralSettingsView` のAPIエンドポイント欄(TextField 2つ)をホスト一覧に置き換える。一覧はHostStore経由で読み書きし、行にはホスト名を表示(github.comは「デフォルト」表記で削除不可)。追加はホスト名のTextField+追加ボタンで、スキーム(`https://`)・スラッシュ・空白を含む入力は正規化または拒否する。フッターに「トークンは gh auth login --hostname <ホスト名> で取得します」の案内を出す。「次回起動で反映」の注記は削除する(次tickから反映)。

**Acceptance criteria:**
- [x] ホストの追加・削除ができ、再起動後も維持される。github.comは削除できない(削除ボタン非表示 + ガード)
- [x] `https://ghes.example.com/` のような入力が `ghes.example.com` に正規化される(スキーム・パス・空白除去、重複は追加ボタン無効)
- [x] セクションから参照中のホストを削除しようとした場合の挙動が破綻しない(削除は許可し、該当セクションは「ホストが見つかりません」エラー表示になる — Task 35の挙動。削除ボタンのヘルプで注意書き)

**Verification:**
- [x] ビルド成功。UI操作(追加→再起動→削除)の実機確認はCheckpoint 8

**Dependencies:** Task 32, 37 / **Files:** `App/SettingsView.swift`, `App/AppController.swift`(DefaultsKey整理) / **Scope:** S

- [x] 完了 → コミット: `feat: replace endpoint fields with host list editor`

### Task 39: セクションエディタ — ホスト選択

**Description:** `SectionEditorView` にホストPickerを追加する(選択肢はHostStoreの一覧、タグは `UUID?` でnil = github.com)。ホストが複数あるときのみ表示し、1つだけなら出さない(従来と同じ見た目を維持)。セクション一覧やポップオーバーの見た目は変えない(セクションエラーにはTask 35でホスト名が入る)。

**Acceptance criteria:**
- [x] ホスト2つ以上でPickerが出て、選択がセクションに保存・復元される(バインディングは `$section.hostID`、nil = github.com)
- [x] ホスト1つ(github.comのみ)ではPickerが表示されず従来と同じ画面
- [x] GHESホストを選んだセクションがGHESのデータを表示する(ユーザー確認 2026-07-17)

**Verification:**
- [x] ビルド成功。GHES実機での動作確認はCheckpoint 8

**Dependencies:** Task 33, 37, 38 / **Files:** `App/SectionEditorView.swift` / **Scope:** S

- [x] 完了 → コミット: `feat: add host picker to section editor`

### Task 40: ホスト障害の可視化 — Snapshot.hostIssues とバナー表示

**Description:** VPN切断中のGHESなど、ホスト単位の取得失敗が「前回値の表示」で正常に見えてしまう問題への対応(ユーザー報告)。Coreに `HostIssue` と `Snapshot.hostIssues` を追加してtickごとに失敗ホストを可視化し、Appのポップオーバー上部バナーで「接続エラー(host) — 前回の取得結果を表示しています」を表示する。セクションのエラー行は警告アイコン+メッセージに変更し、リクエストタイムアウトを15秒に短縮する。

**Acceptance criteria:**
- [x] 片ホスト失敗のtickで `snapshot.hostIssues` に hostname と「接続エラー(host)」等のメッセージが入る(レート制限スキップ中も含む)
- [x] 全ホスト成功なら `hostIssues == []`
- [x] 全体エラーがない場合でもhostIssuesがあればポップオーバー上部にオレンジのバナーが出る

**Verification:**
- [x] `cd Core && swift test` がパス(86テスト)
- [x] ビルド成功 + 到達不能なテストホストを追加したスモーク実行で他ホストのポーリング継続を確認
- [x] バナー表示の見た目(ユーザー確認 2026-07-17。強すぎたため後続でグレー化 → サイドバーのホスト見出し注記に移動)

**Dependencies:** Task 35, 36 / **Files:** `Core/Sources/Core/Models.swift`, `Core/Sources/Core/Polling/PollingService.swift`, `Core/Tests/CoreTests/PollingServiceTests.swift`, `App/PopoverView.swift`, `App/AppController.swift` / **Scope:** M

- [x] 完了 → コミット: `feat: surface per-host fetch failures in the popover`

## Phase 10: マルチホストの出荷前レビュー対応(2026-07-17追加)

`/ship` の3並列レビュー(code-reviewer / security-auditor / test-engineer)で出た指摘の一括修正。
Critical 0 / Important 3 / security Medium 1 + Low 3 / テストギャップ多数 → `effectiveInterval` の
ホスト別スケジューリング(設計変更を伴う後続機能)を除く全件を修正した。

### Task 41: ホスト変更をベースラインリセットとして扱う

- [x] `lastFetchedQueries` の値をホスト+クエリの複合キー(`baselineKey`)にする
- [x] クエリを変えずにホストを付け替えたセクションが1tickイベント抑制される(誤通知の嵐を防止)
- [x] 新ホストが取得失敗中に旧ホストのアイテムが前回値として出ない
- [x] 完了 → コミット: `fix: treat a section's host change as a baseline reset`

### Task 42: worstErrorのauth昇格を全ホストauth時のみに限定

- [x] 一部ホストのauth失敗+他ホストの一時失敗でポーリングが恒久停止しない
- [x] 全ホストレート制限時は最早resetを返す。猶予中ホスト+新規失敗の相互作用テスト追加
- [x] 完了 → コミット: `fix: stop polling only when every failed host reports auth`

### Task 43: 全既読化のホスト別隔離

- [x] `markAllNotificationsRead` をホストごとにタスクグループで独立実行し、成功ホスト分だけローカル反映
- [x] 完了 → コミット: `fix: isolate per-host failures in mark-all-read`

### Task 44: トークンの信頼境界(security Medium/Low)

- [x] `fetchComment` はサーバー提供URLを自ホスト+HTTPSに限定(`GitHubClientError.untrustedURL`)
- [x] コメントキャッシュ・クライアント対応表を `(hostID, URL)` キーに変更(横取り・汚染防止)
- [x] URLSessionにリダイレクト拒否デリゲート(Authorizationのクロスオリジン流出防止)
- [x] 完了 → コミット: `fix: keep bearer tokens within their own host's trust boundary`

### Task 45: ホスト名検証のCore移設と強制アンラップ除去

- [x] `GitHubHost.isValidHostname`(小文字英数字・ドット・ハイフン+任意ポート)をCoreに追加
- [x] `endpoint` はURLComponentsで構築し、不正時はクラッシュせず `invalid.invalid` に縮退
- [x] `HostStore.load` が不正・重複ホスト名を弾く(二重ポーリング・通知重複の防止)
- [x] 完了 → コミット: `fix: validate hostnames in Core and drop the endpoint force-unwrap`

### Task 46: ポーリング状態管理の硬化

- [x] 通知ソートにid副キー(updatedAt同値の順序揺れ防止)
- [x] tick冒頭で削除済みホストの持ち越し状態(Last-Modified等・クライアント)を破棄
- [x] `fetchSections` の件数契約を明記し、違反時は誤帰属せず前回値補完
- [x] 未カバー分岐のテスト追加(空ホスト一覧・明示的dotCom・リフレッシュ失敗・生成回数・hostIssues順序・assigned全フィールド)
- [x] 完了 → コミット: `fix: harden polling state management across host-list changes`

### Task 47: サイドバーの監視駆動化+孤児ラベル+SPEC更新

- [x] ホスト一覧を `AppState.hosts` に載せ、設定変更を即時反映(+`refreshNow`)
- [x] 削除済みホスト参照のグループに「不明なホスト」見出し
- [x] SPEC.mdのエンドポイント記述をAPIホスト(GHES対応)に更新し、スコープ外リストからGHESを削除
- [x] 完了 → コミット: `fix: drive sidebar host grouping from observable state` / `docs: ...`

**Verification:** `cd Core && swift test` 110テスト全パス。`xcodebuild build` 成功。
UI変更(全既読の部分失敗・ホスト追加の即時反映・不明なホスト見出し)の実機確認はCheckpoint 9。

### Task 48: ホスト往復での全アイテム再通知を防ぐ(Checkpoint 9で発見)

**Description:** Checkpoint 9の初回実施でセクションを A(github.com)→ B(取得失敗中)→ A と
往復させたところ、Aに戻したtickで `events=20`(全アイテムがnewMatch扱い)がログに出た。
B失敗中のtickでスナップショットが空として記録され、Aに戻るとベースラインは「既知」のため
空→全件の差分になる。Task 41(一方向の切替抑制)の漏れ。

- [x] 失敗テスト(`testHostRoundTripThroughFailingHostDoesNotReplayEvents`)で再現を固定
- [x] `snapshotBaselines` でスナップショット各セクションのitemsの由来(ホスト+クエリ)を追跡し、差分イベントを同一ベースライン同士の比較に限定
- [x] 完了 → コミット: `fix: do not replay events after a host round-trip through a failing host`

## Checkpoint 9: 出荷前レビュー対応の実機確認(ユーザー確認 2026-07-17)

- [x] ホストを追加・削除するとサイドバーのグループ表示が即座に変わる
- [x] セクションのホストを切り替えても通知が大量発火しない(修正版でホスト往復を再実施し、ログで `events=0` を確認。修正前の同一操作は `events=20`)
- [x] GHES到達不能時に「すべて既読にする」でgithub.com分だけ既読になり、GHES分は残る(ログの通知 12→1 とも整合)
- [x] 削除済みホストを参照するセクションに「不明なホスト」見出しが付く

初回実施で Task 48 のバグを発見 → 修正・再ビルド後に再実施して全項目クリア。

## Phase 11: 変更タイムライン(2026-07-17追加)

SPEC.md「変更タイムライン」要件。設計・コントラクトは `tasks/plan.md` の Phase 11 設計メモを正とする。

### Task 49: TimelineEvent + TimelineStore — イベント履歴の永続化(Core)

**Description:** `Timeline.swift` を新規作成し、`TimelineEvent`(id / occurredAt / kind / sectionName / sectionSymbolName / title / repository / number / url、Codable)と `TimelineStore`(UserDefaults "timeline.v1"、上限200件、新しい順)を実装する。`TimelineEvent.make(from:at:id:)` で `Event` から変換し、`.newNotification` はnilを返す。`AppState` に `timelineEvents: [TimelineEvent] = []` を追加する。

**Acceptance criteria:**
- [x] `make(from:at:)` が5種のEventを正しくマップする: newMatchはWorkItemのPR/issue両方から title/repository/number/url を取れる。CI系・レビュー系はPRから。sectionName/sectionSymbolName はEventが内包するconfigの値
- [x] `.newNotification` は nil(タイムライン対象外)
- [x] `load()` は未保存・デコード不能データで [] を返す
- [x] `append` が先頭(新しい側)に追加し、200件超過分を末尾(古い側)から捨てて保存する。別インスタンスの `load()` で順序ごと復元される
- [x] `clear()` 後は `load()` も [] を返す

**Verification:**
- [x] `cd Core && swift test` がパス(120テスト)

**Dependencies:** None / **Files:** `Core/Sources/Core/Timeline.swift`, `Core/Sources/Core/AppState.swift`, `Core/Tests/CoreTests/TimelineTests.swift` / **Scope:** S

- [x] 完了 → コミット: `feat: add timeline event model and persistent store`

### Task 50: AppController — タイムライン記録の結線(App)

**Description:** `AppController` に `TimelineStore` を持たせ、`start()` で `load()` を `state.timelineEvents` に反映する。`apply(.updated)` で `events.compactMap { TimelineEvent.make(from: $0, at: Date()) }` を `append` し、戻り値をstateへ反映する(Notifierの前段の生eventsを使い、macOS通知トグルと独立に記録する)。ペイン用の `clearTimeline()`(store.clear + state反映)と `DefaultsKey.timelinePaneVisible` / `timelineColumnWidth` を追加する(キーの使用はTask 51)。

**Acceptance criteria:**
- [x] 起動直後に保存済み履歴が `state.timelineEvents` に載る
- [x] tickでイベントが発生すると新しい順でstateに反映され、再起動後も残る(`TimelineStore.append` の戻り値を反映)
- [x] newNotificationイベントはタイムラインに載らない(`make` がnilを返しcompactMapで落ちる)
- [x] macOS通知トグルOFFのセクションのイベントも載る(Notifierの前段の生eventsを記録)
- [x] `clearTimeline()` でstateと保存データの両方が空になる

**Verification:**
- [x] `xcodegen generate` + `xcodebuild build` 成功。実イベントでの記録確認はCheckpoint 10

**Dependencies:** Task 49 / **Files:** `App/AppController.swift` / **Scope:** S

- [x] 完了 → コミット: `feat: record timeline events in the polling loop`

### Task 51: PopoverView — タイムラインペインとレールトグル(App)

**Description:** `timelineColumn`(`zone` ベース)をアイテム一覧と通知列の間に追加する。レールに時計アイコン(`clock.arrow.circlepath`、件数バッジなし)のトグルを追加し、表示状態をDefaultsKeyに保存する(デフォルト非表示)。幅モデルを拡張: `timelineColumnWidth`(デフォルト320、クランプ260〜700)を `derivedPopoverWidth` に加算し、境界ドラッグを3パターン(一覧|タイムライン、タイムライン|通知、タイムライン非表示時の一覧|通知=従来)に対応させる。行はkind別グリフ+イベントラベル+タイトル+メタ行(repo#number / セクション名 / 相対時刻)で、行クリックでURLを開く。ヘッダに全クリア(2段階クリック確認、4秒自動キャンセル)。

**Acceptance criteria:**
- [x] レールの時計アイコンでペインが開閉し、表示状態・幅が再起動後も維持される(実機操作はCheckpoint 10)
- [x] 通知ペインと独立にトグルでき、同時表示できる。トグルはウィンドウ幅の増減として現れ、他ペインの幅は変わらない(derivedPopoverWidthに加算)
- [x] 3パターンの境界ドラッグで隣接ペイン間の幅転送が働く(ウィンドウ幅不変)。ウィンドウ左右端ドラッグは従来通り一覧の幅を増減する
- [x] 行クリックで該当PR/issueがブラウザで開く(ItemRow)。全クリアで空になる(2段階クリック確認)
- [x] 彩色が既存方針に従う: CI失敗=赤、要修正=橙、承認=緑、新規マッチ・CI回復=灰

**Verification:**
- [x] ビルド成功。実機の見た目・操作はCheckpoint 10で確認

**Dependencies:** Task 49, 50 / **Files:** `App/PopoverView.swift` / **Scope:** M

- [x] 完了 → コミット: `feat: add timeline pane to the popover`

## Checkpoint 10: 変更タイムライン完成

- [x] `cd Core && swift test` 全件パス(120テスト)
- [x] 新ビルドで時計トグルからタイムラインペインが開き、履歴なしの初期表示が正しい(ユーザー確認 2026-07-17)
- [x] 実イベント(例: CI失敗)がタイムラインに新しい順で並び、行クリックで該当ページが開く(ユーザー確認 2026-07-17)
- [x] macOS通知OFFのセクションのイベントも記録される(ユーザー確認 2026-07-17)
- [x] 再起動後も履歴が残る。全クリアで空になり、再起動後も空のまま(ユーザー確認 2026-07-17)
- [x] タイムライン・通知ペインの同時表示と境界ドラッグが破綻しない(ユーザー確認 2026-07-17)

## Phase 12: 通知まわりの整理 — ホスト別設定と通知欄グルーピング(2026-07-17追加)

SPEC.md「メニューバー表示」「ポーリング」「APIホスト」「表示(通知列)」の変更。
設計・コントラクトは `tasks/plan.md` の Phase 12 設計メモを正とする。

### Task 52: GitHubHost.pollInterval / includeInBadge + HostStoreのdotCom設定保持(Core)

**Description:** `GitHubHost` に `pollInterval: TimeInterval`(デフォルト60)と `includeInBadge: Bool`(デフォルトtrue)を追加する。旧保存データはキーなし→デフォルト補完(SectionConfigのデコーダと同方式)。`HostStore.load()` を変更し、保存済みdotComエントリがあればその設定を引き継ぐ(id・hostnameは固定のまま)。

**Acceptance criteria:**
- [x] 旧形式(新フィールドなし)のJSONがデコードでき、pollInterval=60 / includeInBadge=true になる
- [x] dotComの設定(間隔・トグル)をsave→loadで復元できる。hostnameとidは保存値に関わらず固定
- [x] 既存のバリデーション(不正ホスト名・重複の除去、dotCom先頭)が維持される

**Verification:**
- [x] `cd Core && swift test` がパス(123テスト)

**Dependencies:** None / **Files:** `Core/Sources/Core/Hosts.swift`, `Core/Tests/CoreTests/HostsTests.swift` / **Scope:** S

- [x] 完了 → コミット: `feat: add per-host poll interval and badge settings`

### Task 53: PollingService — ホスト別スケジューリング(Core)

**Description:** `lastFetchedAt: [UUID: Date]` を導入し、tickで「前回取得時刻 + max(host.pollInterval, serverPollInterval)」の期限前のホストをスキップする(前回値補完・ベースライン保持。hostIssue・エラー集計・イベントなし)。全ホストスキップのtickは前回スナップショットのまま `.updated(prev, [])`。`nextTickDelay()`(次期限までの秒数、下限1秒、レート制限は `max(期限, deferUntil)`)と `invalidateSchedule()`(全ホスト即時対象化)を追加し、`effectiveInterval(userInterval:)` を削除する。削除済みホストの `lastFetchedAt` はtick冒頭で破棄する。

**Acceptance criteria:**
- [x] 間隔300秒のホストが期限前のtickで取得されず(クライアント呼び出し回数で検証)、前回値が保持され、イベント・hostIssuesも発生しない
- [x] 期限が過ぎたtickで再取得され、差分イベントが正しく出る(スキップを挟んでもベースラインが保たれ再通知の嵐にならない)
- [x] 全ホストスキップのtickが `.updated`(前回スナップショット・イベント0)を返す
- [x] `nextTickDelay()` が複数ホストの最小残り時間を返す(下限1秒)。X-Poll-Intervalが host.pollInterval より大きいときはそちらが効く
- [x] `invalidateSchedule()` 後のtickで全ホストが取得される
- [x] ホスト1つ・デフォルト間隔の全既存シナリオが従来と同一挙動(既存テストはeffectiveInterval参照の3件のみnextTickDelayへ書き換え、他は無変更でパス)
- [x] (追加)期限が来たホストだけ失敗しても健全なスキップ中ホストがあれば `.updated`(部分障害)。スキップ中も直近障害のhostIssue・エラー行が見え続ける

**Verification:**
- [x] `cd Core && swift test` がパス(130テスト)

**Dependencies:** Task 52 / **Files:** `Core/Sources/Core/Polling/PollingService.swift`, `Core/Tests/CoreTests/PollingServiceTests.swift` / **Scope:** M

- [x] 完了 → コミット: `feat: schedule polling per host`

**設計ノート(実装時決定):** スケジューリングは `nextTickDelay()` が「起床時刻までに期限が来るホスト」を
計画し、tickは「計画対象 or 期限到来 or 未取得」だけ取得する方式。計画なし(初回・invalidate後・
テストの直接呼び出し)は全ホスト取得のため、既存テストのシナリオがそのまま成立する。
失敗の持ち越しは `lastError`(取得成功で解消)で表現し、hostIssues・セクションエラー行・
全ホスト失敗判定はすべてこれを参照する(スキップ中も障害表示が消えない)。

### Task 54: AppState.menuBarNotificationCount + MenuBarLabelの条件表示(Core + App)

**Description:** `AppState` に `menuBarNotificationCount: Int?` を追加する(includeInBadge ONのホストの通知のみ合算。ONのホストが1つもなければnil)。`unreadNotificationCount`(レール用・全ホスト)は変更しない。`MenuBarLabel` はnilのときベルセグメントを描かない。

**Acceptance criteria:**
- [x] 2ホストで片方OFFのとき、OFFホストの通知が件数から除かれる
- [x] 全ホストOFFでnil(ベル非表示)、ONのホストがあれば0件でも0を返す
- [x] 一覧にないhostIDの通知は数えない
- [x] `unreadNotificationCount` は従来通り全ホスト合算

**Verification:**
- [x] `cd Core && swift test` がパス(133テスト)+ ビルド成功

**Dependencies:** Task 52 / **Files:** `Core/Sources/Core/AppState.swift`, `Core/Tests/CoreTests/AppStateTests.swift`, `App/MenuBarLabel.swift` / **Scope:** S

- [x] 完了 → コミット: `feat: gate the menu bar notification count by host`

### Task 55: AppController — nextTickDelayループと旧pollInterval移行(App)

**Description:** ポーリングループのsleepを `service.nextTickDelay()` に置き換え、`refreshNow()` で `invalidateSchedule()` を呼んでからsleepを中断する。起動時に一度だけ、旧 `DefaultsKey.pollInterval` が存在すれば全ホストの `pollInterval` に書き込んで保存しキーを削除する(migrateLegacyEndpointと同方式)。`userPollInterval()` は削除する。

**Acceptance criteria:**
- [x] 旧全体設定(例: 300)が全ホストの間隔に移行され、旧キーが消える
- [x] セクション編集・手動更新で全ホストが即時取得される(refreshNowがinvalidateSchedule→sleep中断)
- [x] github.comのみ・移行なしの構成で従来と同一挙動(デフォルト60秒間隔)

**Verification:**
- [x] ビルド成功。実機の間隔確認はCheckpoint 11

**Dependencies:** Task 53 / **Files:** `App/AppController.swift` / **Scope:** S

- [x] 完了 → コミット: `feat: drive the polling loop from per-host schedules`

### Task 56: 設定画面 — ホスト行の間隔Picker・件数トグル、全体Picker削除(App)

**Description:** 一般設定の全体「ポーリング間隔」Pickerを削除し、ホスト一覧の各行(github.com含む)に間隔Picker(30秒/1分/5分)と「メニューバーの通知件数に含める」トグルを置く。変更は即 `HostStore.save` + `state.hosts` 更新 + `refreshNow()`。

**Acceptance criteria:**
- [x] 各ホスト(dotCom含む)の間隔・トグルを変更でき、再起動後も維持される(保存はonChange(of: hosts)に一本化)
- [x] 変更が次のtickを待たずに反映される(refreshNow)
- [x] ホストの追加・削除・重複チェック等の既存動作が維持される

**Verification:**
- [x] ビルド成功。UI操作の実機確認はCheckpoint 11

**Dependencies:** Task 52, 55 / **Files:** `App/SettingsView.swift` / **Scope:** M

- [x] 完了 → コミット: `feat: move poll interval and badge toggle into the host list`

### Task 57: 通知欄のホスト別グループとアコーディオン(App)

**Description:** `state.hosts.count > 1` のとき通知欄をホスト順にグループ表示する。見出しはシェブロン+ホスト名+件数で、**0件のホストも見出しを出す**。見出しクリックで折りたたみ、状態は `DefaultsKey.collapsedNotificationHosts`(hostIDのuuidString配列)に永続化。一覧にないhostIDの通知は「不明なホスト」見出しで末尾(0件なら出さない)。ホスト1つなら従来のフラット表示。全既読ボタンは全ホスト対象のまま変更しない。

**Acceptance criteria:**
- [x] 2ホスト以上で見出しが出る(0件ホスト含む)。ホスト1つで従来と同じ見た目
- [x] 折りたたみがクリックでトグルされ、再起動後も維持される(collapsedNotificationHosts)
- [x] グループ内の通知は従来通り `updatedAt` 降順。既読化・コメント展開・リンクが従来通り動く(notificationRowを共用)
- [x] 削除済みホストの通知(過渡状態)が「不明なホスト」に表示される

**Verification:**
- [x] ビルド成功。実機確認はCheckpoint 11

**Dependencies:** Task 52 / **Files:** `App/PopoverView.swift`, `App/AppController.swift`(DefaultsKey追加) / **Scope:** M

- [x] 完了 → コミット: `feat: group the notification pane by host`

### Task 58: 通知欄グループの多段ペイン化 — 固定見出し+個別スクロール+高さ調整(App)

**Description:** Task 57の「単一スクロール内のアコーディオン」を多段ペイン方式に置き換える(ユーザー要望: 見出しが画面外に行かない・グループ高さを個別調整したい)。各グループは固定見出し(高さ一定)+個別ScrollViewを持ち、列の高さをGeometryReaderで取得して展開中グループに保存済み比率で配分する。グループ境界に縦リサイズハンドル(`WidthDragHandle` を軸対応に一般化した `HeightDragHandle`)を置き、ドラッグで隣接する展開中グループ間の高さを転送する(最小60px)。高さ配分は `DefaultsKey.notificationGroupHeights`([String: Double])に、折りたたみは従来キーに永続化。ホスト1つのフラット表示は従来通り。

**Acceptance criteria:**
- [x] グループ内をスクロールしても各グループの見出しが常に見える(見出しはScrollViewの外の固定行)
- [x] 境界ドラッグでグループの高さ配分が変わり、再起動後も維持される(notificationGroupHeights)
- [x] 折りたたむと見出しだけになり、残り高さが展開中グループに配分される。全部折りたたんでも破綻しない(Spacerが残りを埋める)
- [x] 3グループ以上(不明なホスト含む)でも境界ごとに正しい隣接ペア(上下の最寄り展開中グループ)が調整される
- [x] ホスト1つでは従来のフラット表示のまま

**Verification:**
- [x] ビルド成功。実機確認はCheckpoint 11

**Dependencies:** Task 57 / **Files:** `App/PopoverView.swift`, `App/PaneResizeHandle.swift`, `App/AppController.swift`(DefaultsKey追加) / **Scope:** M

- [x] 完了 → コミット: `feat: turn notification host groups into resizable stacked panes`

### Task 59: 新着通知のmacOS通知をホスト別トグルに(Core + App)

**Description:** `GitHubHost` に `notifyOnNewNotification: Bool`(デフォルトtrue)を追加し、`Notifier.contents` の全体フラグ `newNotificationEnabled: Bool` を `newNotificationEnabledHostIDs: Set<UUID>` に置き換える(`.newNotification` は通知の `hostID` がセットに含まれるときだけ通知)。`AppController.apply` は `state.hosts` から有効ホスト集合を作って渡す。旧 `notifyNewNotification` キーは起動時に一度だけ全ホストへ移行して削除する。`HostStore.load` のdotCom設定引き継ぎに新フィールドを追加。

**Acceptance criteria:**
- [x] 通知OFFのホストの新着通知イベントはmacOS通知にならず、ONのホストは従来通り通知される
- [x] 旧形式(フィールドなし)の保存データはtrue補完。dotComの設定も引き継がれる
- [x] 旧全体トグル(例: false)が全ホストへ移行され、旧キーが消える
- [x] 一覧にないホストの通知イベントは通知しない(削除直後の過渡状態。有効集合に含まれないため)

**Verification:**
- [x] `cd Core && swift test` がパス(134テスト)+ ビルド成功

**Dependencies:** Task 52 / **Files:** `Core/Sources/Core/Hosts.swift`, `Core/Sources/Core/Notifier.swift`, `Core/Tests/CoreTests/HostsTests.swift`, `Core/Tests/CoreTests/NotifierTests.swift`, `App/AppController.swift` / **Scope:** S

- [x] 完了 → コミット: `feat: gate new-notification alerts by host`

### Task 60: 設定画面 — ホスト行の設定項目を縦並びに(App)

**Description:** ホスト行の設定項目(間隔Picker・件数トグル・Task 59の新着通知トグル)を横並びから縦並びに変更する。一般設定の全体「新着通知を通知」トグルは削除(ホスト行へ移動)。

**Acceptance criteria:**
- [x] 各ホスト行で 間隔 / 件数トグル / 新着通知トグル が縦に並ぶ
- [x] 一般設定から全体の新着通知トグルが消えている
- [x] 変更の即時反映・永続化は従来通り(onChange経路)

**Verification:**
- [x] ビルド成功。見た目の実機確認はCheckpoint 11

**Dependencies:** Task 59 / **Files:** `App/SettingsView.swift` / **Scope:** S

- [x] 完了 → コミット: `feat: stack per-host settings vertically in the host list`

## Checkpoint 11: 通知まわりの整理完成

- [x] `cd Core && swift test` 全件パス(133テスト)
- [ ] ホストの件数トグルOFFでメニューバーの件数から除外され、全OFFでベルが消える。レール・通知ペインは変わらない(ユーザー確認)
- [x] 2ホスト以上で通知欄がグループ表示(0件ホストも見出しあり)。多段ペイン化(Task 58)後、見出し常時表示・境界ドラッグでの高さ調整・展開中1つのときの全高展開を確認(ユーザー確認 2026-07-17)
- [ ] ホスト別間隔(例: github.com 1分、GHES 5分)がそれぞれ独立に効く(ログのpolled間隔で確認)(ユーザー確認)
- [ ] 旧全体間隔の設定値が移行され、セクション編集の即時反映も従来通り動く(ユーザー確認)
`cd Core && swift test` 111テスト全パス。

## Phase 13: 表示モード — 画面中央パネル(2026-07-21追加)

設計は `tasks/plan.md` の「Phase 13 設計メモ」を正とする。App層のみ(Core変更なし)。

### Task 61: 表示モード設定の土台(App)

**Description:** `AppController.DefaultsKey.displayMode`("menuBar" / "centered"、未保存はmenuBar)を追加し、一般設定の先頭Sectionに表示位置のPicker(「メニューバーに吸着」/「画面中央」)を置く。値の読み書きだけで、表示の切り替え自体はTask 63。

**Acceptance criteria:**
- [x] 一般設定に「表示位置」Pickerが出て、選択がUserDefaultsに保存される
- [x] 未設定時のデフォルトは「メニューバーに吸着」(従来挙動)
- [x] Pickerを切り替えてもこの時点では表示挙動は変わらない(結線前)

**Verification:**
- [x] `xcodebuild ... build` が成功し、設定画面で選択・再起動後も値が保持されることを手動確認

**Dependencies:** None

**Files likely touched:** `App/AppController.swift`, `App/SettingsView.swift`

**Estimated scope:** S

- [x] 完了 → コミット: `feat: add display-mode setting with a location picker`

### Task 62: CenteredPanelController — パネル生成と閉じる挙動(App)

**Description:** plan.mdのコントラクト通りの `CenteredPanelController` を新設する。borderless・floating・全Space対応のNSPanelに `PopoverView` をホストし、マウスのある画面の横中央・上辺1/4に表示。resignKey / ESC(cancelOperation)で閉じ、コンテンツ幅の変化で横中央を保つ。

**Acceptance criteria:**
- [x] `toggle()` で表示/非表示が切り替わり、表示時にキーフォーカスが移る(NSApp.activate)
- [x] マウスのあるディスプレイの横中央・上辺=visibleFrameの上から1/4に出る
- [x] パネル外クリック・他アプリへの切り替え・ESCで閉じる
- [x] 角丸+影付きで、中身は既存ポップオーバーと同一(4ペイン)
- [x] 通知ペインの開閉やペイン幅ドラッグで幅が変わっても横中央を保つ(上辺は不動)

**Verification:**
- [x] ビルド成功。一時的なデバッグ起動(またはTask 63結線後)でパネル表示を手動確認

**Dependencies:** Task 61

**Files likely touched:** `App/CenteredPanelController.swift`(新規), `project.yml`(不要: sourcesはApp配下glob)

**Estimated scope:** M

- [x] 完了 → コミット: `feat: add centered floating panel hosting the popover view`

### Task 63: AppController結線 — クリック横取り・ショートカット・モード切替(App)

**Description:** 中央モード時にステータスアイコンへの左クリックをローカルイベントモニタで消費してパネルをトグルする。グローバルショートカットもモードで分岐(centered=パネル、menuBar=既存performClick)。モード切替時は表示中のプレゼンテーションを閉じ、MenuBarExtraコンテンツを世代idで作り直す。

**Acceptance criteria:**
- [x] 中央モード: アイコン左クリックでパネルがトグルし、MenuBarExtraのポップオーバーは開かない
- [x] メニューバーモード: 従来のポップオーバー挙動が完全に無変化
- [x] ショートカットが両モードで正しい方をトグルする(DEBUGフック経由で実測: centered=パネル、menuBar=ポップオーバー)
- [x] 設定でモードを切り替えると、開いていた表示は閉じ、次の表示から新モードになる
- [x] モードを往復してもペイン幅などの記憶が最新値で表示される(世代idによる再生成)

**Verification:**
- [x] ビルド成功+上記5項目の手動確認(右クリック終了メニューが両モードで生きていることも含む)

**Dependencies:** Task 62

**Files likely touched:** `App/AppController.swift`, `App/GHMenubarApp.swift`

**Estimated scope:** M

- [x] 完了 → コミット: `feat: open the popover as a centered panel when the display mode selects it`

### Task 64: 磨きと回帰チェックリスト(App)

**Description:** エッジケースの検証と微調整。ESCの優先順位(セクション設定ダイアログ表示中はダイアログのみ閉じる)、パネル内での既存機能(ジャンプ・並び替え・ペインリサイズ・⌘Q・エディタ)の回帰確認、縦位置の見た目調整。

**Acceptance criteria:**
- [x] ダイアログ表示中のESCはダイアログだけを閉じ、もう一度ESCでパネルが閉じる
- [x] パネル内でサイドバーのクリックジャンプ・ドラッグ並び替え・ペイン幅ドラッグ・通知既読化・⌘Qが動く
- [x] メニューバーモードに戻しても全機能が従来通り
- [x] 縦位置(上辺1/4)を実際に見て、必要ならSPECごと調整

**Verification:**
- [x] 手動チェックリスト全消化(不具合があればタスクを追加して修正)

**Dependencies:** Task 63

**Files likely touched:** 調整に応じて `App/CenteredPanelController.swift`, `App/PopoverView.swift`, `SPEC.md`

**Estimated scope:** S

- [x] 完了(手動チェックリスト全消化・修正不要)→ コミット: `docs: check off centered display-mode verification`

## Phase 14: ペイン切り替えのサイドバー統合(2026-07-21追加)

設計は `tasks/plan.md` の「Phase 14 設計メモ」を正とする。App層のみ(Core変更なし)。

### Task 65: サイドバー下部のペイン切り替え行(App)

**Description:** `SidebarPaneToggleRow` を新設し、サイドバーの設定ナビの上に区切り線で分けたゾーンとして「タイムライン」「通知」の2行(この順。ペインの左右順と一致)を置く。行アナトミーは `SidebarNavRow` と同一で、ON時は持続背景(0.09)、通知行はペインを閉じているときだけ未読バッジ(赤カプセル+capped count)を行末に表示する。アクション・永続化は現行レールのトグルと同一(withAnimation + UserDefaults書き込み)。この時点ではレールは残す(両方から開閉できる過渡状態で動作比較する)。

**Acceptance criteria:**
- [x] サイドバー下部に「タイムライン」「通知」行が出て、クリックで各ペインが独立に開閉する(アニメーション・永続化はレールと同一)
- [x] 表示中の行に持続背景が付き、非表示の行はホバーでのみ薄い背景が付く
- [x] 通知ペインが閉じていて未読があるときだけ「通知」行の行末に赤バッジが出る(表示はレールと同じcapped形式)。ペインを開くと消える
- [x] タイムライン行にバッジは付かない
- [x] サイドバー最小幅(160)でもラベル・バッジが崩れない(lineLimit(1))
- [x] `.help` ツールチップ(「通知を表示/隠す」等)がレールと同等に出る
- [x] 設定画面表示中も行は操作でき、メインに戻ると反映されている

**Verification:**
- [x] ビルド成功。実機確認はCheckpoint 12

**Dependencies:** None / **Files:** `App/PopoverView.swift` / **Scope:** S

- [x] 完了 → コミット: `feat: add pane toggle rows to the sidebar bottom zone`

### Task 66: アイコンレールの撤去(App)

**Description:** `notificationRail` / `NotificationRailToggle` / `TimelineRailToggle` / `railWidth` を削除し、`derivedPopoverWidth` からレール分(`+ 1 + Self.railWidth`)とルートHStackのレール直前の `Divider` を除去する。各ペインの保存幅・DefaultsKeyは変更しない。

**Acceptance criteria:**
- [x] 右端のレールが消え、ウィンドウ右端は通知列(通知非表示ならタイムライン列/一覧)で自然に終わる
- [x] 全体幅が41px減るだけで、各ペインの保存幅は変わらない(再起動後も従来の幅)
- [x] ウィンドウ右端のドラッグ(一覧幅の増減)が従来通り動く
- [x] 中央表示モードでペイン開閉により幅が変わったとき、横中央の再センタリングが従来通り動く

**Verification:**
- [x] ビルド成功 + `swift test` 134件パス。実機確認はCheckpoint 12

**Dependencies:** Task 65 / **Files:** `App/PopoverView.swift`, `Core/Sources/Core/AppState.swift`(docコメントのみ) / **Scope:** S

- [x] 完了 → コミット: `feat: remove the right icon rail`

### Task 67: サイドバーの3ペイン木構造と状態表現の統一(App)

**Description:** 初版へのフィードバック反映(設計は plan.md「デザイン改訂」を正とする)。(1) 旧「セクション」ヘッダーを「PR / Issue」のペイン見出し行(12ptアイコン18pt幅 + 14ptラベル + 行末に+ボタン)に置き換え、セクション一覧を+12pxインデントして中身であることを示す。(2) `SidebarPaneToggleRow` の持続背景を廃止し、表示状態を文字の濃淡(表示中=タイトルprimary/アイコンsecondary、非表示=両方tertiary)で示す。背景はホバーのみ。

**Acceptance criteria:**
- [x] サイドバー先頭に「PR / Issue」行が出て、旧「セクション」見出しは消えている。+ボタン(追加・上限で無効化)は行末で従来通り動く
- [x] セクション行・ホスト見出しがペイン行よりインデントされ、内包関係が見える。D&D並び替え・ドロップインジケータは従来通り動く
- [x] 3つのペイン行(PR / Issue・タイムライン・通知)が同じアナトミー・同じインデント深度で並ぶ
- [x] タイムライン・通知行の持続背景がなくなり、表示中=濃い文字、非表示=薄い文字で示される。ホバー背景・未読バッジ・開閉動作は従来通り
- [x] 設定行の選択背景は従来通り(背景=選択の言語は維持)

**Verification:**
- [x] ビルド成功 + `swift test` 134件パス。実機確認はCheckpoint 12

**Dependencies:** Task 66 / **Files:** `App/PopoverView.swift` / **Scope:** S

- [x] 完了 → コミット: `feat: restructure the sidebar as a three-pane tree`

### Task 68: 命名の変更 — フィード / フィルタ(App + docs)

**Description:** UI文言を「PR / Issue」→「フィード」、「セクション」→「フィルタ」に置き換える(命名の選定理由は plan.md「デザイン改訂」の命名の項を正とする)。PopoverView(ペイン行ラベル・追加ツールチップ・エディタ見出し・新規デフォルト名・空状態・エラー文言・行の⚙ツールチップ)と SettingsView(ホスト説明・削除ツールチップ)が対象。SPEC.md も用語を統一し、コード識別子・保存キーは据え置く。

**Acceptance criteria:**
- [x] サイドバー先頭のペイン行が「フィード」と表示される
- [x] 「フィルタを追加」「フィルタ設定」「新しいフィルタ」「表示中のフィルタがありません」等、UI文言が「フィルタ」表記に統一されている
- [x] コード識別子・UserDefaultsキーは無変更で、既存の保存データがそのまま読める
- [x] SPEC.md の表記が「フィード」「フィルタ」に統一され、旧称とコード識別子の対応が明記されている

**Verification:**
- [x] ビルド成功 + `swift test` 全件パス。実機確認はCheckpoint 12

**Dependencies:** Task 67 / **Files:** `App/PopoverView.swift`, `App/SettingsView.swift`, `SPEC.md` / **Scope:** S

- [x] 完了 → コミット: `feat: rename the panes to feed and sections to filters`

### Task 69: フィード列にペインヘッダを追加(App)

**Description:** フィード列(2列目)にタイムライン・通知と同じ `zoneHeader`(「フィード」+ list.bulletアイコン)を付け、3ペインの同列性を列側でも示す。件数は出さない(各フィルタ見出しに件数があり、重複マッチを含む合計は誤解を招くため)。既存のScrollViewReaderは `workColumnScrollView` に切り出し、幅指定は外側のVStackへ移す。

**Acceptance criteria:**
- [x] フィード列の先頭に「フィード」ヘッダが出て、タイムライン・通知のヘッダと同じ見た目(13pt semibold + 12ptアイコン)
- [x] ヘッダに件数・アクセサリは出ない
- [x] サイドバーからのジャンプ・折りたたみ・スクロールは従来通り動く
- [x] 列幅・リサイズ挙動は従来通り

**Verification:**
- [x] ビルド成功 + `swift test` 134件パス。実機確認はCheckpoint 12

**Dependencies:** Task 68 / **Files:** `App/PopoverView.swift` / **Scope:** S

- [x] 完了 → コミット: `feat: add a pane header to the feed column`

### Task 70: 命名の変更 — タイムライン → アクティビティ(App + docs)

**Description:** UI文言の「タイムライン」を「アクティビティ」に置き換える(選定理由は plan.md「デザイン改訂」の命名の追補を正とする)。対象はサイドバーのトグル行タイトルと列のzoneHeaderタイトル(ツールチップはtitle連動、消去まわりは「履歴」表記のため変更なし)。SPEC.md も用語を統一し、コード識別子(`TimelineEvent` 等)・保存キー(`timeline.v1`)は据え置く。

**Acceptance criteria:**
- [x] サイドバーのトグル行と列ヘッダが「アクティビティ」と表示される(ツールチップも「アクティビティを表示/隠す」)
- [x] コード識別子・UserDefaultsキーは無変更で、既存のイベント履歴・開閉状態がそのまま読める
- [x] SPEC.md の表記が「アクティビティ」に統一され、旧称とコード識別子の対応が明記されている

**Verification:**
- [x] ビルド成功 + `swift test` 134件パス。実機確認はCheckpoint 12

**Dependencies:** Task 69 / **Files:** `App/PopoverView.swift`, `SPEC.md` / **Scope:** S

- [x] 完了 → コミット: `feat: rename the timeline pane to activity`

### Task 71: 3列レイアウト — 右ペインのタブ化(App)

**Description:** 設計は plan.md「デザイン改訂2」を正とする。アクティビティ列・通知列を1つの右ペインに集約し、タブ(アクティビティ / 通知)で切り替える。右ペインの開閉はフィード列ヘッダ右端の `RightPaneToggleButton`(sidebar.right)。サイドバーのトグル行は廃止。状態は新キー rightPaneVisible / rightPaneTab / rightPaneWidth に保存し、未保存時のみ旧キーから移行する。

**Acceptance criteria:**
- [x] 3列構成(サイドバー | フィード | 右ペイン)になり、右ペインにタブ「アクティビティ」「通知」が出る
- [x] フィード列ヘッダ右端のボタンで右ペインが開閉し、ウィンドウ幅の増減として現れる(他列の幅は不変)
- [x] タブ切り替えで内容とアクセサリ(履歴消去 / 全既読)が切り替わり、2段階確認はタブ切り替えで仕切り直される
- [x] 未読バッジ: ペインを閉じているとき=開閉ボタン、アクティビティタブ表示中=通知タブ(赤)、通知タブ選択中=グレー件数
- [x] 旧設定の引き継ぎ: 旧2ペインのどちらかが開いていれば右ペインも開いた状態、旧タイムラインのみ表示ならアクティビティタブ、幅は旧通知列幅
- [x] フィード|右ペイン境界のドラッグ・ウィンドウ左右端のドラッグが従来通り動く
- [x] サイドバーからアクティビティ・通知の行が消え、フィード見出し行+フィルタ+設定になる
- [x] 通知タブ内のホスト別グループ(多段ペイン・高さ調整)は従来通り動く

**Verification:**
- [x] ビルド成功 + `swift test` 134件パス。実機確認はCheckpoint 12

**Dependencies:** Task 70 / **Files:** `App/PopoverView.swift`, `App/AppController.swift`(DefaultsKey追加), `SPEC.md` / **Scope:** M

- [x] 完了 → コミット: `feat: merge activity and notifications into a tabbed right pane`

## Checkpoint 12: サイドバー統合完成(→ Task 71で3列レイアウトに改訂)

- [x] `cd Core && swift test` 全件パス(134テスト。App層のみの変更で影響なし)
- [ ] SPEC.mdの新Success Criteria(右ペインの開閉・タブ切り替え・未読バッジ・旧設定の引き継ぎ・フィルタのインデント表示)を両表示モードで確認(ユーザー確認)

## Phase 15: 通知のアクティビティ統合(2026-07-21追加)

設計は `tasks/plan.md` の「Phase 15 設計メモ」を正とする。

### Task 72: 通知をアクティビティに記録(Core + App)

**Description:** `TimelineEvent` に `.notification` Kindと `reason` / `commentAuthor` / `commentExcerpt` を追加し、`sectionName` / `sectionSymbolName` / `number` をオプショナル化する。`make(from: .newNotification)` はreason・コメント詳細を写して変換(URL不明はnil)。App側はアクティビティ行にreason別ラベル(メンション/レビュアー登録/アサイン/コメント/通知)と `reasonSymbol` の灰グリフ、投稿者+抜粋1行を追加。番号・フィルタ名なしのメタ行に対応。

**Acceptance criteria:**
- [x] 新しく未読になった通知がアクティビティに記録される(kind=.notification、reason保持)
- [x] コメントアンカーURL優先で開き先を持ち、URL不明の通知は記録しない
- [x] 記録時点のコメント投稿者・抜粋が写され、行に1行で表示される
- [x] 主要reason(mention/team_mention・review_requested・assign・comment)に専用ラベル、他は「通知」
- [x] 旧形式の保存済み履歴(新フィールドなし)がそのまま読める
- [x] PR/issue系イベントの表示・記録は無変化

**Verification:**
- [x] `cd Core && swift test` 全件パス(137テスト。新規3件: 通知変換・抜粋コピー・URL不明・旧形式decode)+ ビルド成功

**Dependencies:** Task 71 / **Files:** `Core/Sources/Core/Timeline.swift`, `Core/Tests/CoreTests/TimelineTests.swift`, `App/PopoverView.swift`, `SPEC.md` / **Scope:** M

- [x] 完了 → コミット: `feat: record new notifications in the activity history`

## Checkpoint 13: 通知のアクティビティ統合完成

- [x] `cd Core && swift test` 全件パス(137テスト)
- [ ] 実通知(例: メンションやコメント)がアクティビティに種別ラベル+抜粋付きで記録され、既読化後も残る(ユーザー確認)
- [ ] 保存済みのアクティビティ履歴が更新後もそのまま表示される(ユーザー確認)

## Phase 16: チャンネル — 表示と通知の出口の分離(2026-07-22追加)

設計・コントラクトは `tasks/plan.md` の「Phase 16 設計メモ」を、概念は `docs/queries-and-channels.md` を正とする。

### Task 73: ChannelConfig + ChannelConfigStore(Core)

**Description:** チャンネル定義 `ChannelConfig`(名前+アイコン+メニューバー表示トグル+通知3トグル)と、UserDefaults(`channels.v1`)への永続化 `ChannelConfigStore` を新設する。`ChannelConfig.defaultChannel` はid固定(名前「デフォルト」、表示オン、新規マッチ通知のみオン)。`load()` は不変条件を正規化で保証する: デフォルトチャンネルが無ければ先頭に補完し、表示オンが1つも無ければデフォルトチャンネルをオンに直す。

**Acceptance criteria:**
- [x] `load()` が未保存時に `[.defaultChannel]` を返し、save→loadで並び順込みでラウンドトリップする
- [x] デフォルトチャンネルを含まない保存データのloadで先頭に補完される
- [x] 全チャンネル表示オフの保存データのloadでデフォルトチャンネルの表示がオンに直る

**Verification:**
- [x] `cd Core && swift test` がパス

**Dependencies:** None / **Files:** `Core/Sources/Core/Channels.swift`, `Core/Tests/CoreTests/ChannelsTests.swift` / **Scope:** S

- [x] 完了 → コミット: `feat: add channel config model and persistent store`

### Task 74: SectionConfig.channelID とプリセットの所属(Core)

**Description:** `SectionConfig` に `channelID: UUID?`(nil = 未所属)を追加する。旧保存データはキーなし→nilにデコード補完する(hostIDと同じ方式)。プリセットは「レビュー依頼」のみ `ChannelConfig.defaultChannel.id` に所属させ、他2つは未所属にする。旧通知・バッジトグルはこの時点では残す(削除はTask 77)。

**Acceptance criteria:**
- [x] channelIDキーのない旧JSONが `channelID == nil` でデコードできる(既存フィールドは従来通り)
- [x] encode→decodeでchannelIDがラウンドトリップする
- [x] プリセットの「レビュー依頼」だけがデフォルトチャンネル所属

**Verification:**
- [x] `cd Core && swift test` がパス

**Dependencies:** Task 73 / **Files:** `Core/Sources/Core/Sections.swift`, `Core/Tests/CoreTests/SectionsTests.swift` / **Scope:** XS

- [x] 完了 → コミット: `feat: add channel affiliation to SectionConfig`

### Task 75: Notifier — チャンネルルーティングと重複排除(Core)

**Description:** `Notifier.contents` を `contents(for:channels:newNotificationEnabledHostIDs:)` に変更する。PR/issue系イベントは `section.channelID` でチャンネルを解決し、チャンネルの通知トグルで絞り込む(未所属・一覧に無いIDは出さない)。同一チャンネル×同一アイテム×同一イベント種別は最初の1件だけに間引く。newMatchのタイトルは「\(channel.name)に追加」に変更。newNotificationのホストトグル制御は従来通り。

**Acceptance criteria:**
- [x] 各イベント種別が所属チャンネルのトグルでフィルタされる(newMatch→notifyOnNewMatch / CI系→notifyOnCIChange / レビュー系→notifyOnReviewDecision)
- [x] 未所属フィルタ・存在しないchannelIDのイベントは通知にならない
- [x] 同一チャンネル内の2フィルタが同じアイテムのnewMatchを出したとき通知は1件。チャンネルが違えば2件
- [x] newMatchのタイトルがチャンネル名になり、newNotificationは従来通りホストトグルで制御される

**Verification:**
- [x] `cd Core && swift test` がパス

**Dependencies:** Task 74 / **Files:** `Core/Sources/Core/Notifier.swift`, `Core/Tests/CoreTests/NotifierTests.swift` / **Scope:** S

- [x] 完了 → コミット: `feat: route notifications through channels with dedup`

### Task 76: AppState — チャンネル別セグメントとCI警告(Core)

**Description:** `AppState` に `channels: [ChannelConfig]` を追加し、`badgeSegments` を「showsInMenuBarのチャンネルを並び順に、count = 所属フィルタのitemsのユニークなWorkItem.id数」に再定義する。`hasCIFailure` は「notifyOnCIChangeがオンのチャンネルに所属するフィルタ内にCI失敗PR」に変更する。

**Acceptance criteria:**
- [x] 2フィルタを同一チャンネルに所属させ、共通の1アイテムを両方が持つときcountがユニーク数になる(2+2で共通1件なら3)
- [x] 表示オフのチャンネルはセグメントに出ない。表示オンで0件のチャンネルはcount 0で出る
- [x] hasCIFailureがCI通知オンのチャンネルの所属フィルタだけを見る(未所属フィルタの失敗PRでは立たない)

**Verification:**
- [x] `cd Core && swift test` がパス

**Dependencies:** Task 74 / **Files:** `Core/Sources/Core/AppState.swift`, `Core/Tests/CoreTests/AppStateTests.swift` / **Scope:** S

- [x] 完了 → コミット: `feat: derive menu bar segments from channels`

### Task 77: SectionConfig — 旧通知・バッジ設定の撤廃(Core)

**Description:** `SectionConfig` から `notifyOnNewMatch` / `notifyOnCIChange` / `notifyOnReviewDecision` / `includeInBadge` を削除し、init・Codable・プリセット・TestDataヘルパー・全テストを追随させる(参照はTask 75-76でチャンネル版に移行済みのため、残るのは定義とテストデータのみ)。

**Acceptance criteria:**
- [x] 4フィールドが削除されCoreがコンパイルできる(App層のビルドはTask 78で修正)
- [x] 旧キーを含む保存済みJSONがそのままデコードできる(余分なキーは無視される)
- [x] 全テストがパスする

**Verification:**
- [x] `cd Core && swift test` がパス

**Dependencies:** Task 75, 76 / **Files:** `Core/Sources/Core/Sections.swift`, `Core/Tests/CoreTests/`(TestData・追随テスト) / **Scope:** S

- [x] 完了 → コミット: `feat: drop per-filter notification and badge settings`

### Task 78: AppController — チャンネルの結線(App)

**Description:** `AppController` が `ChannelConfigStore` を起動時・毎tickに読み直して `state.channels` を更新し、`Notifier.contents(for:channels:newNotificationEnabledHostIDs:)` に渡すよう変更する。旧フィールド参照が残っていればチャンネル版に置き換え、App層のビルドを回復する。

**Acceptance criteria:**
- [x] 起動→ポーリングで、デフォルトチャンネルのセグメント(0件なら「0」)がメニューバーに出る
- [x] チャンネル設定の変更(保存)が次のtickを待たずメニューバーへ反映される

**Verification:**
- [x] `xcodegen generate` → `xcodebuild build` 成功 + スモーク実行(起動・ポーリング継続)

**Dependencies:** Task 77 / **Files:** `App/AppController.swift` / **Scope:** S

- [x] 完了 → コミット: `feat: wire channels into the app controller`

### Task 79: 設定画面 — チャンネル管理UI(App)

**Description:** 一般設定に「チャンネル」グループを新設する(表示モードとAPIホストの間)。一覧行はアイコン+名前(表示オフなら「通知のみ」注記)+編集・削除ボタン、並び替え、追加ボタン。編集ダイアログは名前 / アイコンパレット(SectionEditorと共用)/ メニューバー表示トグル / 通知3トグル。デフォルトチャンネルは削除ボタン非表示、最後の表示オンチャンネルの表示トグルはdisabledにする。

**Acceptance criteria:**
- [x] チャンネルの追加・編集・削除・並び替えができ、並び順がメニューバーのセグメント順に反映される
- [x] デフォルトチャンネルに削除ボタンが出ず、最後の表示オンチャンネルの表示トグルが無効化される
- [x] 表示オフにしたチャンネルのセグメントがメニューバーから消え、通知は届き続ける(通知専用)

**Verification:**
- [x] ビルド成功 + 手動確認: 上記3点

**Dependencies:** Task 78 / **Files:** `App/SettingsView.swift`(+必要なら `App/ChannelEditorView.swift` 新規) / **Scope:** M

- [x] 完了 → コミット: `feat: add channel management to settings`

### Task 80: フィルタエディタ — トグル撤廃とチャンネル選択(App)

**Description:** `SectionEditorView` から通知3トグルとバッジトグルの行を撤去し、チャンネルPicker(「なし」+チャンネル一覧、バインディングは `$section.channelID`)を追加する。

**Acceptance criteria:**
- [x] エディタに通知・バッジのトグルが残っていない
- [x] チャンネルの選択が保存・復元される(「なし」= 未所属)
- [x] 未所属フィルタがポップオーバーには表示され、メニューバー件数・macOS通知には現れない

**Verification:**
- [x] ビルド成功 + 手動確認: 上記3点

**Dependencies:** Task 79 / **Files:** `App/SectionEditorView.swift` / **Scope:** S

- [x] 完了 → コミット: `feat: replace filter toggles with channel picker`

### Task 81: フィルタのアイコン廃止 — サイドバーは名前+件数(2026-07-23追加)

**Description:** アイコンの役割がチャンネルに移ったため、フィルタからアイコン設定を撤廃する。`SectionConfig.symbolName` と `TimelineEvent.sectionSymbolName`(UI未使用)を削除し、エディタのアイコンパレット行を除去。サイドバー行とフィード見出しのアイコンを取り、フィルタ名+件数だけの表示にする。旧保存データの余分キーはデコードで無視される(移行なし)。

**Acceptance criteria:**
- [x] `SectionConfig` にsymbolNameがなく、旧JSON(symbolNameキーあり)がそのままデコードできる
- [x] フィルタエディタにアイコンパレットが出ない(チャンネル編集には残る)
- [x] サイドバー行・フィード見出しがフィルタ名+件数の表示になる

**Verification:**
- [x] `cd Core && swift test` がパス + ビルド成功

**Dependencies:** Task 80 / **Files:** `Core/Sources/Core/Sections.swift`, `Core/Sources/Core/Channels.swift`, `Core/Sources/Core/Timeline.swift`, テスト2本, `App/SectionEditorView.swift`, `App/PopoverView.swift`, `SPEC.md`, `docs/queries-and-channels.md` / **Scope:** M

- [x] 完了 → コミット: `feat: drop per-filter icons and show name with count in sidebar`

### Task 82: サイドバーのチャンネルグループ化(2026-07-23追加)

**Description:** サイドバーのフィルタ一覧を所属チャンネルごとのグループ表示にする(ユーザー確認済み: ホスト別グループはチャンネルに置き換え / 未所属は末尾グループ / グループまたぎドラッグは所属も変更)。チャンネル見出し(シェブロン+アイコン+名前+ユニーク件数)クリックで折りたたみ、状態は `collapsedSidebarChannels` に永続化。空チャンネルも見出しを出し、見出しへのドロップでグループ末尾へ所属替え。ホスト障害の注記はサイドバー上部の1行に移設。保存順は表示の平坦化順に揃え、フィード列も同じ順で並ぶ。

**Acceptance criteria:**
- [x] サイドバーがチャンネル見出し+所属フィルタのグループ表示になり、見出しクリックで折りたたみが再起動後も維持される
- [x] 未所属フィルタが末尾の「未所属」グループに出る(無ければグループごと出ない)
- [x] フィルタ行を別グループへドロップすると所属チャンネルが付け替わり、見出しへのドロップで末尾に入る
- [x] ホスト障害は該当フィルタ行のグレー警告アイコン+ホバー注記で示す(ホスト見出し・上部注記行は廃止。2026-07-23フィードバック反映)

**Verification:**
- [x] ビルド成功 + アプリ再起動(表示・ドラッグの実機確認はユーザー)

**Dependencies:** Task 81 / **Files:** `App/PopoverView.swift`, `App/AppController.swift`, `SPEC.md`, `docs/queries-and-channels.md` / **Scope:** M

- [x] 完了 → コミット: `feat: group sidebar filters by channel with collapsible sections`

## Checkpoint 14: チャンネル完成

- [x] `cd Core && swift test` 全件パス(142テスト)
- [ ] 更新直後は既存フィルタが全て未所属(メニューバーは「デフォルト 0」のみ)になるため、フィルタを所属させ直す(ユーザー実施)
- [ ] 2フィルタを同一チャンネルに入れ、共通マッチがあるとき件数がユニーク合算になる(ユーザー確認)
- [ ] 通知専用チャンネル(表示オフ)で、メニューバーに出ずmacOS通知だけ届く(ユーザー確認)
- [ ] SPEC.md Success Criteriaのチャンネル3項目(管理UI・合算・不変条件)を確認(ユーザー確認)
- [ ] サイドバーがフィルタ名+件数の表示になっている(ユーザー確認)
- [ ] サイドバーのチャンネルグループ表示・折りたたみ・ドラッグでの所属替え(ユーザー確認)

### Task 83: ChannelConfig に mutedChannel を追加 + Store 正規化(2026-07-27追加)

**Description:** 「通知なし」規定チャンネル `ChannelConfig.mutedChannel` を定数として追加する。id固定(UUID直書き)、名前「通知なし」、アイコン `bell.slash`、メニューバー表示OFF、通知3種すべてOFF。`ChannelConfigStore.load()` の正規化で**一度だけ**末尾に補完する(シード済みフラグを持ち、補完時は保存も行う)。ユーザーが削除した場合は復活しない(SPEC「普通のチャンネルとして扱う=削除可能」との整合。defaultChannel の毎load補完とは意図的に異なる)。既存の「表示オン1つ以上」不変条件は維持。

**Acceptance criteria:**
- [x] `ChannelConfig.mutedChannel` が定義され、id固定・通知OFF・メニューバー表示OFFの状態を持つ
- [x] 空のUserDefaultsから `ChannelConfigStore.load()` を呼ぶと `[defaultChannel, mutedChannel]` の順で返り、別のStoreインスタンスで再loadしても維持される(シードが永続化される)
- [x] Phase 17以前の保存データ(mutedChannel なし)のloadで mutedChannel が末尾に補完される
- [x] シード後にユーザーが mutedChannel を削除してsaveすると、以後のloadで復活しない
- [x] 「表示オン1つ以上」の不変条件が維持される(mutedChannel は表示オフのままでもデフォルトの表示オンで満たされる)

**Verification:**
- [x] `cd Core && swift test` がパス(144テスト。Channels/ChannelConfigStore の新規テスト含む)

**Dependencies:** Task 82 / **Files:** `Core/Sources/Core/Channels.swift`, `Core/Tests/CoreTests/ChannelsTests.swift` / **Scope:** S

- [x] 完了 → コミット: `feat: introduce muted channel and seed it once on load`

### Task 84: SectionConfig.channelID を non-optional 化(2026-07-27追加)

**Description:** `SectionConfig.channelID` を `UUID?` から `UUID` に変更する。Codable の後方互換デコードで、キーなし・null は `ChannelConfig.mutedChannel.id` へ寄せる。プリセット3つの初期値: レビュー依頼=`defaultChannel.id`、自分のPR・アサインissue=`mutedChannel.id`。テストデータ・関連するNotifier/AppStateの `channelID == nil` 分岐を書き換える(未所属チャンネルは存在しなくなる)。

**Acceptance criteria:**
- [x] `SectionConfig.channelID` が `UUID`(non-optional)
- [x] 旧JSON(`channelID` キーなし)がデコードでき、値が `mutedChannel.id` になる
- [x] 旧JSON(`channelID: null`)がデコードでき、値が `mutedChannel.id` になる
- [x] プリセットの自分のPR・アサインissueが `mutedChannel.id` 所属で作られる
- [x] Notifier / AppState / TestData に「未所属」分岐が残っていない

**Verification:**
- [x] `cd Core && swift test` 全件パス(145テスト)
- [ ] 旧永続データを持つ環境で起動しても既存フィルタが「通知なし」チャンネルへ移行される(ユーザー実機確認は Checkpoint で実施)

**Dependencies:** Task 83 / **Files:** `Core/Sources/Core/Sections.swift`, `Core/Sources/Core/Notifier.swift`, `Core/Sources/Core/AppState.swift`, `Core/Tests/CoreTests/SectionsTests.swift`, `Core/Tests/CoreTests/NotifierTests.swift`, `Core/Tests/CoreTests/AppStateTests.swift`, `Core/Tests/CoreTests/ModelsTests.swift`, `App/PopoverView.swift`, `App/SectionEditorView.swift` / **Scope:** M

- [x] 完了 → コミット: `feat: require channelID and migrate legacy nil to muted channel`

### Task 85: TimelineEvent にチャンネルスナップショットを追加(2026-07-27追加)

**Description:** `TimelineEvent` に `channelID: UUID?` と `channelName: String?` を追加し、イベント生成時に発生元フィルタの所属チャンネルの現在値をスナップショットする(`make(from:at:channels:id:)` に channels を渡す)。通知由来のイベントはチャンネルに属さないため常に nil(表示では全チャンネルに出す。2026-07-28ユーザー決定)。旧データ(2フィールドとも欠落)はデコード時に nil として読める。UIから参照する経路は Task 89 で作る(この Task はデータ層のみ)。

**Acceptance criteria:**
- [x] `TimelineEvent` に channelID / channelName が追加され、Codable が両方に対応
- [x] 旧JSON(2フィールドなし)がデコードでき nil になる
- [x] イベント生成時にフィルタから所属チャンネルを解決してセットする(存在しないチャンネル参照・通知由来は nil 帰属)
- [x] 記録後にフィルタの所属を付け替えても過去イベントの channelID / channelName は変わらない(記録時点の値のコピー)

**Verification:**
- [x] `cd Core && swift test` 全件パス(148テスト。TimelineTests の後方互換・スナップショットケース含む)

**Dependencies:** Task 84 / **Files:** `Core/Sources/Core/Timeline.swift`, `Core/Tests/CoreTests/TimelineTests.swift`, `App/AppController.swift` / **Scope:** M

- [x] 完了 → コミット: `feat: snapshot channel identity on timeline events`

### Task 86: AppState に selectedChannelID とスコープメソッドを追加(2026-07-27追加)

**Description:** `AppState` に `selectedChannelID: UUID?` を追加し、UserDefaults キー `selectedChannelID` に永続化する。`setSelectedChannel(_:)` は存在しないIDを default に寄せるフォールバックを持つ。UI側から使う派生メソッドを2本追加: `filterConfigs(inChannel:)` は指定チャンネル所属のフィルタ、`timelineEvents(inChannel:)` は指定チャンネル帰属のイベント(nil帰属の旧データは非表示)。この Task では UI からの参照はまだ結線しない(Task 87-89)。

**Acceptance criteria:**
- [x] `AppState.selectedChannelID` が読み書きでき、UserDefaults `selectedChannelID` に永続化される(initでUserDefaultsを注入)
- [x] 存在しないIDを設定すると default チャンネルに寄せられる(nilの場合は default 扱い)。削除済み参照は `effectiveSelectedChannelID` が default に読み替える
- [x] `filterConfigs(inChannel:)` / `timelineEvents(inChannel:)` が期待通り絞り込む(通知由来はチャンネル横断で常に含める)
- [x] 起動時(init)に selectedChannelID を復元、無ければ default を選択

**Verification:**
- [x] `cd Core && swift test` 全件パス(155テスト)

**Dependencies:** Task 85 / **Files:** `Core/Sources/Core/AppState.swift`, `Core/Tests/CoreTests/AppStateTests.swift` / **Scope:** M

- [x] 完了 → コミット: `feat: add channel scope selection to app state`

### Task 87: PopoverView サイドバーをチャンネル最上位に再構築(2026-07-27追加)

**Description:** サイドバーを新IAに書き換える。見出しを「フィルタ」に改名、チャンネルを最上位に常に展開表示、配下にフィルタを入れ子表示。チャンネル行のクリックで `selectedChannelID` を更新し、選択中チャンネルはアクセント色系のハイライトで示す。フィルタ追加の「+」は現行の見出し行から**各チャンネル行のホバー時右端**へ移設する。フィルタ行のクリックは既存 `jumpToSection` を維持(フィード列の該当グループへスクロール)。Phase 16 追補で入った `collapsedSidebarChannels` の折りたたみ機構は廃止する(UserDefaults の残存データは読み捨て)。ホスト2つ以上のときのホスト別グループ表示ロジックも撤去する。

**Acceptance criteria:**
- [x] サイドバー見出しが「フィルタ」になっている
- [x] チャンネルが常に展開されて表示され、配下のフィルタが入れ子で並ぶ(折りたたみ廃止)
- [x] チャンネル行をクリックすると `selectedChannelID` が更新される(この時点ではフィード・アクティビティは未追従、次のTaskで結線)
- [x] 選択中チャンネル行がハイライト表示される(SidebarNavRowと同じ `primary.opacity(0.09)`。彩色しない)
- [x] チャンネル行ホバー時に右端に「+」が現れ、クリックでそのチャンネル所属のフィルタが作成される
- [x] 見出し行の従来の「+」は撤去されている
- [x] フィルタ行のクリックは従来通りフィード列の該当グループへスクロールする
- [x] フィルタ行のドラッグ&ドロップでチャンネル間の所属替えができる(既存挙動を維持)

**Verification:**
- [x] ビルド成功 + アプリ再起動
- [ ] サイドバーの見た目・クリック・ドラッグの手動確認(ユーザー)

**Dependencies:** Task 86 / **Files:** `App/PopoverView.swift`, `App/AppController.swift` / **Scope:** L

- [x] 完了 → コミット: `feat: elevate channels to top-level sidebar navigation`

### Task 88: フィード列を選択チャンネルにスコープ(2026-07-27追加)

**Description:** フィード列(中央ペイン)を選択中チャンネル配下のフィルタ結果のみ表示するように変更する。`AppState.filterConfigs(inChannel:)` を使い、選択チャンネル配下の表示ONフィルタだけをグループ表示する。チャンネル切り替え時はスクロール位置をトップにリセット(前回選択のスクロール位置は保持しない、混乱を避ける)。選択外チャンネルのフィルタ行クリックは、先にそのチャンネルへ選択を切り替えてからスクロールする(空振り防止。SPECに追記済み)。既存のフィルタ見出しクリックでの折りたたみ、警告アイコン、ドラッグ並び替えは動作を維持する。

**Acceptance criteria:**
- [x] フィード列に選択中チャンネル配下のフィルタだけが表示される
- [x] チャンネルを切り替えるとフィード列の内容がそのチャンネルのフィルタに切り替わる
- [x] 空のチャンネル(所属フィルタなし)を選択したときは空表示(「チャンネル行の+で追加できます」)
- [x] チャンネル切替時にスクロール位置がトップにリセットされる(ジャンプ由来の切替はジャンプ先を優先)
- [x] 選択外チャンネルのフィルタ行クリックで選択が切り替わってからスクロールする
- [x] フィルタ見出しの折りたたみ・警告・ドラッグは動作する(コード上は無変更)

**Verification:**
- [x] ビルド成功 + アプリ再起動
- [ ] チャンネル切替でフィード列が追従する手動確認(ユーザー)

**Dependencies:** Task 87 / **Files:** `App/PopoverView.swift`, `SPEC.md` / **Scope:** M

- [x] 完了 → コミット: `feat: scope feed pane to selected channel`

### Task 89: アクティビティ列を選択チャンネルにスコープ(2026-07-27追加)

**Description:** アクティビティ列(右ペイン)を選択中チャンネル帰属のイベントのみ表示するように変更する。`AppState.timelineEvents(inChannel:)` を使う。**未読通知由来のイベント(kind = .notification)はチャンネルに属さないため、選択と無関係に常に表示する**(2026-07-28ユーザー決定)。旧PR/issue系データ(`channelID = nil`)は非表示(上限200件のため数日で新方式に置き換わる。「すべて」ビューは今回スコープ外)。ペインヘッダの全クリアボタンは全チャンネル横断で履歴を消す(現行動作を維持)。

**Acceptance criteria:**
- [x] アクティビティ列に選択中チャンネル帰属のイベントだけが表示される
- [x] 通知由来のイベントはどのチャンネルを選択していても表示される
- [x] チャンネル切り替えでアクティビティ列の内容が切り替わる
- [x] 旧PR/issue系データ(channelID nil)は表示されない(数日以内に自然に消える)
- [x] 全クリアボタンは全チャンネル横断で履歴を空にする(件数・動作とも全体基準を維持)

**Verification:**
- [x] ビルド成功 + アプリ再起動
- [ ] チャンネル切替でアクティビティが追従、全クリアが全体を消す手動確認(ユーザー)

**Dependencies:** Task 88 / **Files:** `App/PopoverView.swift` / **Scope:** M

- [x] 完了 → コミット: `feat: scope activity pane to selected channel`

### Task 90: メニューバークリックのチャンネル解決で selectedChannelID を上書き(2026-07-27追加)

**Description:** メニューバーはNSStatusItem 1個+`MenuBarLabel` の焼き込み画像(チャンネル別の独立アイコンは存在しない)のため、クリック位置のX座標ヒットテストでチャンネルを解決する。`MenuBarLabel.render` を、画像に加えて各セグメントのX範囲+チャンネルidを返すよう変更し、AppControllerが保持する。`statusItemClicked` で `NSApp.currentEvent` の位置をボタン座標に変換し、ヒットしたチャンネルがあれば `state.setSelectedChannel(channel.id)` してからパネルをトグルする。範囲外(警告アイコン・余白)のクリックは選択を変えずトグルのみ。グローバルショートカット・ESC等の閉じる動作は selectedChannelID を保持する。

**Acceptance criteria:**
- [x] メニューバーの特定チャンネルのセグメント上をクリックすると、そのチャンネルが選択された状態でパネルが開く
- [x] セグメント範囲外(警告アイコン・余白)のクリックは選択を変えずパネルをトグルする
- [x] パネルが開いたまま別チャンネルのセグメントをクリックすると、閉じずにスコープだけ切り替わる(同一チャンネルは従来通りトグルで閉じる)
- [x] グローバルショートカットで開くと前回選択のチャンネルが復元される(選択はUserDefaults保持)
- [x] パネルを閉じても selectedChannelID は保持される
- [x] 通知OFF・メニューバー表示OFFの「通知なし」チャンネルはメニューバーに出ない(既存挙動)ため、そのチャンネルへの導線はサイドバーからのみ

**Verification:**
- [x] ビルド成功 + アプリ再起動 + `cd Core && swift test` 全件パス(155テスト)
- [ ] セグメント別クリックで対応チャンネルが選択される・範囲外クリックはトグルのみ(ユーザー手動確認)

**Dependencies:** Task 89 / **Files:** `App/MenuBarLabel.swift`, `App/AppController.swift`, `Core/Sources/Core/AppState.swift`(BadgeSegmentにchannelID追加) / **Scope:** M

- [x] 完了 → コミット: `feat: menubar segment click scopes panel to that channel`

### Task 91: Models + GraphQL — 最新コメント2ストリームの取得(2026-07-28追加)

**Description:** `LatestComment`(id/author/excerpt/url/isMine/createdAt)を追加し、`PullRequest` に `latestComment`(会話)と `latestCommentedReview`(state=COMMENTEDのレビュー提出)、`Issue` に `latestComment` を持たせる。GraphQL検索クエリに `comments(last: 1)` と `reviews(last: 1) { comments(last: 1) }` を追加し、デコードで正規化する(レビューはstate=COMMENTEDのみ採用、本文が空なら内包コメントから抜粋、excerptは~200字切り詰め)。フィールド欠落(GHESスキーマ差異)はnilに落として他機能を守る。

**Acceptance criteria:**
- [x] `LatestComment` が定義され、PR/issueの該当フィールドに乗る
- [x] GraphQLレスポンス(会話コメントあり)のデコードで `latestComment` が埋まる(投稿者・抜粋・URL・viewerDidAuthor・createdAt)
- [x] COMMENTEDレビューのデコードで `latestCommentedReview` が埋まり、APPROVED/CHANGES_REQUESTEDのレビューは無視される
- [x] レビュー本文が空のとき内包コメント(暗黙レビュー)から抜粋・URLが取れる
- [x] コメント関連フィールドが無いレスポンスでも他のフィールドは正常にデコードされる(抜粋は200字切り詰め)

**Verification:**
- [x] `cd Core && swift test` 全件パス(157テスト)

**Dependencies:** Task 90 / **Files:** `Core/Sources/Core/Models.swift`, `Core/Sources/Core/GitHubClient/GitHubClient.swift`, `Core/Tests/CoreTests/GitHubClientTests.swift` / **Scope:** M

- [x] 完了 → コミット: `feat: fetch latest comment streams with the search query`

### Task 92: SnapshotDiff — 新規コメントイベント(2026-07-28追加)

**Description:** `Event.newComment(section:item:comment:)` を追加し、差分検出に「同一基準・既知アイテムで最新コメントidが変化(どちらかのストリーム)、新値が非nilかつ !isMine」の規則を足す。両ストリーム同時変化はcreatedAtの新しい方1件に集約。初回マッチ・フィルタ定義変更直後は発火しない(既存の基準機構に乗る)。

**Acceptance criteria:**
- [x] 会話コメントのid変化で newComment が出る(コメント内容を内包)
- [x] COMMENTEDレビューのid変化でも出る。両方変化したら新しい方の1件だけ
- [x] isMine のコメントでは出ない
- [x] 初回マッチのアイテムでは出ない(newMatchのみ)。コメントがnil→nil、X→nil(削除)でも出ない
- [x] 基準不一致のフィルタでは出ない(既存規則の継承)

**Verification:**
- [x] `cd Core && swift test` 全件パス(157テスト。テーブル駆動に7ケース追加。Notifier/TimelineはTask 93-94まで明示のno-op)

**Dependencies:** Task 91 / **Files:** `Core/Sources/Core/Polling/SnapshotDiff.swift`, `Core/Tests/CoreTests/SnapshotDiffTests.swift`, `Core/Tests/CoreTests/ModelsTests.swift` / **Scope:** M

- [x] 完了 → コミット: `feat: detect new comments in the snapshot diff`

### Task 93: ChannelConfig.notifyOnNewComment + Notifier ルーティング(2026-07-28追加)

**Description:** チャンネルに4つ目のトグル `notifyOnNewComment`(既定OFF、デコードはキーなし→OFF)を追加し、Notifierで newComment をこのトグルで絞る。EmissionKey.Kind に newComment を追加してチャンネル内の重複を排除する。通知タイトルは「新しいコメント」、本文は投稿者と抜粋を含める。

**Acceptance criteria:**
- [x] `notifyOnNewComment` が追加され、旧JSON(キーなし)はOFFでデコードされる(custom decoderでチャンネル定義の全消失を防ぐ)
- [x] トグルONのチャンネルの newComment だけがmacOS通知になる(本文 "repo#num 投稿者: 抜粋"、開き先はコメント位置)
- [x] 同一チャンネル×同一アイテムの newComment は同一tick内で1件に間引かれる
- [x] defaultChannel / mutedChannel の規定値はOFF

**Verification:**
- [x] `cd Core && swift test` 全件パス(160テスト)

**Dependencies:** Task 92 / **Files:** `Core/Sources/Core/Channels.swift`, `Core/Sources/Core/Notifier.swift`, `Core/Tests/CoreTests/ChannelsTests.swift`, `Core/Tests/CoreTests/NotifierTests.swift` / **Scope:** S

- [x] 完了 → コミット: `feat: route new-comment events through a channel toggle`

### Task 94: TimelineEvent.newComment + アクティビティ行 + チャンネル編集UI(2026-07-28追加)

**Description:** `TimelineEvent.Kind` に `newComment` を追加し、`make(from:)` で投稿者・抜粋(既存の commentAuthor/commentExcerpt を再利用)・コメント位置URL・チャンネルスナップショットを写す。アクティビティ行はラベル「コメント」+グリフ `bubble.left`。チャンネル編集ダイアログ(設定画面)に「新しいコメントで通知」トグルを追加する。旧 `.notification` kindと表示コードはレガシーとして残す(保存済み履歴の表示のため)。

**Acceptance criteria:**
- [x] newComment の TimelineEvent が投稿者・抜粋・コメントURL・チャンネル帰属を持つ(コメントURLなしはアイテムURLへフォールバック)
- [x] アクティビティに「コメント」行が出て、クリックでコメント位置が開く(グリフは `bubble.left` tertiary)
- [x] チャンネル編集に4つ目のトグル「新しいコメントで通知」が並ぶ
- [x] 旧 `.notification` 行が引き続きデコード・表示できる(kindをレガシーとして残置)

**Verification:**
- [x] `cd Core && swift test` 全件パス(162テスト)+ ビルド成功 + アプリ再起動

**Dependencies:** Task 93 / **Files:** `Core/Sources/Core/Timeline.swift`, `Core/Tests/CoreTests/TimelineTests.swift`, `App/PopoverView.swift`, `App/SettingsView.swift` / **Scope:** M

- [x] 完了 → コミット: `feat: record and render new-comment activity`

### Task 95: 通知イベントの生成経路を撤去(2026-07-28追加)

**Description:** `Event.newNotification` と SnapshotDiff の通知検出、`TimelineEvent.make` の `.newNotification` 分岐、Notifier の `newNotificationEnabledHostIDs` パラメータを削除し、AppController の結線(notifyingHostIDs)も外す。この時点では取得(PollingService/GitHubClient)は残る(Snapshot.notificationsは運ばれるが誰も読まない)。

**Acceptance criteria:**
- [x] `Event` に newNotification が無く、SnapshotDiff は通知を比較しない
- [x] `Notifier.contents(for:channels:)` になり、ホストid集合を受け取らない
- [x] AppController から通知ホスト集合の組み立てが消えている
- [x] 旧 `.notification` 行のデコード保証テストを追加(生JSON)

**Verification:**
- [x] `cd Core && swift test` 全件パス(158テスト)+ ビルド成功 + アプリ再起動

**Dependencies:** Task 94 / **Files:** `Core/Sources/Core/Polling/SnapshotDiff.swift`, `Core/Sources/Core/Notifier.swift`, `Core/Sources/Core/Timeline.swift`, `App/AppController.swift`, テスト4本 / **Scope:** M

- [x] 完了 → コミット: `refactor: drop the notification event source`

### Task 96: 通知の取得・モデルを撤去(2026-07-28追加)

**Description:** `GitHubClient.fetchNotifications` / `NotificationsResult` / `NotificationItem` / `Snapshot.notifications` と、PollingService の通知取得レッグ・コメント詳細の充填(enrich + CommentKey キャッシュ)・条件付きリクエスト状態(If-Modified-Since / X-Poll-Interval)を削除する。ポーリングはホストあたりGraphQL 1リクエストになる。

**Acceptance criteria:**
- [x] Core に NotificationItem / NotificationsResult / fetchNotifications / fetchComment / CommentExcerpt が存在しない(Notifications.swiftごと削除)
- [x] `Snapshot` が notifications を持たない
- [x] PollingService の tick がGraphQL 1本だけを発行する(通知REST・充填リクエスト・If-Modified-Since・X-Poll-Interval状態なし)

**Verification:**
- [x] `cd Core && swift test` 全件パス(141テスト。通知専用の21テストを削除)+ ビルド成功 + アプリ再起動
- [ ] ポーリング継続・フィード表示の実データ確認(Checkpoint 16でユーザー実施)

**Dependencies:** Task 95 / **Files:** `Core/Sources/Core/Models.swift`, `Core/Sources/Core/GitHubClient/`(Notifications.swift削除), `Core/Sources/Core/Polling/PollingService.swift`, `App/AppController.swift`, テスト(NotificationsTests削除・PollingServiceTests/ModelsTests改修) / **Scope:** L

- [x] 完了 → コミット: `refactor: remove the REST notification pipeline`

### Task 97: ホストの新着通知トグル撤去 + docs整合(2026-07-28追加)

**Description:** `GitHubHost.notifyOnNewNotification` と設定画面のホスト別「新着通知を通知」行を削除する(旧保存キーは読み捨て)。`.interface-design/system.md` の通知レール・全既読・cappedCount等の廃止済み記述を掃除し、reasonSymbol/localizedReason はレガシー表示用と明記する。

**Acceptance criteria:**
- [x] `GitHubHost` に notifyOnNewNotification が無く、旧JSON(旧キー残存含む)がそのままデコードできる
- [x] 設定画面のホスト設定がポーリング間隔のみになる
- [x] system.md から廃止済みUI(通知レール・全既読・cappedCount等)の記述が消えている
- [x] 旧全体トグルの移行コードは削除のみに簡約(移行先が消えたため)

**Verification:**
- [x] `cd Core && swift test` 全件パス(141テスト)+ ビルド成功 + アプリ再起動

**Dependencies:** Task 96 / **Files:** `Core/Sources/Core/Hosts.swift`, `Core/Tests/CoreTests/HostsTests.swift`, `App/SettingsView.swift`, `App/AppController.swift`, `.interface-design/system.md` / **Scope:** S

- [x] 完了 → コミット: `refactor: drop the per-host notification toggle`

## Checkpoint 16: コメント差分検出完成

- [ ] `cd Core && swift test` 全件パス
- [ ] フィルタにマッチ中のPRに他人が会話コメント→アクティビティに「コメント」行(投稿者・抜粋)、クリックでコメント位置が開く(ユーザー実データ確認)
- [ ] まとめコメント付きレビュー(COMMENTED)→「コメント」行が出る(ユーザー実データ確認)
- [ ] インラインスレッドへの返信→「コメント」行が出る(暗黙レビュー仮説の実データ確認。**出なければplan.mdのRiskに従い追調査**)
- [ ] 自分のコメントでは行が出ない(ユーザー実データ確認)
- [ ] チャンネルの「新しいコメントで通知」をONにするとmacOS通知が届き、OFFなら届かない(ユーザー確認)
- [ ] 承認・要修正のレビューはコメント行にならず、従来の承認/修正リクエスト行のみ(ユーザー確認)
- [ ] ポーリングがホストあたり1リクエストになっている(ログ確認)
- [ ] 旧・通知由来のアクティビティ行が引き続き表示される(ユーザー確認)

## Checkpoint 15: チャンネルスコープ化完成

- [ ] `cd Core && swift test` 全件パス
- [ ] 既存の未所属フィルタが自動で「通知なし」チャンネルに移行される(旧永続データがある環境での起動確認、ユーザー実施)
- [ ] サイドバー最上位がチャンネル、配下にフィルタが並ぶ(ユーザー確認)
- [ ] チャンネル行選択でフィード・アクティビティが追従する(ユーザー確認)
- [ ] フィルタ行クリックはフィード列の該当グループへスクロールするだけで、スコープは変わらない(ユーザー確認)
- [ ] チャンネル行ホバーの「+」からそのチャンネル所属のフィルタが作成される(ユーザー確認)
- [ ] メニューバーの特定チャンネルアイコンのクリックでそのチャンネルが選択された状態でパネルが開く(ユーザー確認)
- [ ] チャンネル1個の環境でもチャンネル列が表示される(ユーザー確認)
- [ ] SPEC.md Success Criteria の新IA項目6つを確認(ユーザー確認)

### Task 98: GitHub Releases向け配布パイプライン

**Description:** `vMAJOR.MINOR.PATCH` タグからUniversalなReleaseビルドを作り、アドホック署名、バージョン、アーキテクチャを検証してzipとSHA-256チェックサムを生成する。タグpush時はGitHub ActionsがCoreのテストを実行してから同じ手順を呼び出し、GitHub Releaseを自動公開する。READMEにインストール、Gatekeeperの警告を許可する手順、リリース方法を記載する。

**Acceptance criteria:**
- [x] `make package VERSION=1.0.0 BUILD_NUMBER=1` がUniversalアプリのzipと正しいSHA-256チェックサムを生成する
- [x] `vMAJOR.MINOR.PATCH` タグpush用workflowがテスト後にGitHub Releaseへ2ファイルを公開する
- [x] アプリ内バージョンがタグと一致し、署名がアドホックである
- [x] READMEだけで利用者が必要環境、インストール、初回起動、GitHub認証を完了できる

**Verification:**
- [x] `cd Core && swift test`(161テスト)
- [x] `make package VERSION=1.0.0 BUILD_NUMBER=1`
- [x] zip展開後のアプリを起動し、メニューバー常駐を確認
- [x] workflow構文と権限、Release作成コマンドを静的検証

**Dependencies:** None / **Files:** `.gitignore`, `project.yml`, `App/Info.plist`, `Makefile`, `scripts/package-release.sh`, `.github/workflows/release.yml`, `README.md`, `SPEC.md`, `tasks/plan.md`, `tasks/todo.md` / **Scope:** M

### Task 99: Patrolへの改名とソースからのインストール

**Description:** アプリ名をGHMenubarからPatrolに改め、バンドルID、Xcodeプロジェクト、配布物、デバッグ用の通知名、ログの保存先、ドキュメントの表記を揃える(選定理由は plan.md Phase 18を正とする)。利用者向けに、Releaseビルドを `/Applications` へ配置して起動する `make install` を追加し、READMEのインストール手順をソースからのビルドを主にした構成へ書き換える。手元の `lipo` で失敗する配布物のアーキテクチャ検証を、1つずつの検証に改める。

**Acceptance criteria:**
- [x] リポジトリ内の旧名が、過去のファイル名の記録(`App/GHMenubarApp.swift`)を除いて残っていない
- [x] `make install` がReleaseビルドを配置先へコピーし、起動中のPatrolを置き換えて起動する
- [x] `make package VERSION=1.0.0 BUILD_NUMBER=1` が `Patrol-1.0.0-macOS.zip` とチェックサムを生成する
- [x] READMEだけで、利用者がソースからビルドしてインストールと更新ができる

**Verification:**
- [x] `cd Core && swift test`(164テスト)
- [x] `make build` と `make restart` で `com.tokibi.Patrol` として起動し、移行した設定でパネルが表示される
- [x] `make install INSTALL_DIR=<一時ディレクトリ>` で、arm64のReleaseビルドが配置・起動され、quarantine属性が付かない
- [x] `make package VERSION=1.0.0 BUILD_NUMBER=1`

**Dependencies:** Task 98 / **Files:** `.gitignore`, `.interface-design/system.md`, `.github/workflows/release.yml`, `project.yml`, `App/Info.plist`, `App/*.swift`(通知名と表示名), `Makefile`, `scripts/*`, `README.md`, `SPEC.md`, `docs/freeze-diagnostics.md`, `tasks/*` / **Scope:** M

### Task 100: チャンネル削除時の所属クエリの移動

**Description:** チャンネル削除が所属クエリを宙に浮かせていた(削除済みチャンネルのIDを指したまま残り、取得は続くのにどのチャンネルにも表示されない)のを、SPECどおり移動先を選ばせる形に直す。Coreに所属クエリを付け替える `[QueryConfig].reassigningChannel(from:to:)` を追加し、移したクエリは元の相対順のまま移動先チャンネルの末尾に並べる。チャンネル設定ダイアログは、所属クエリがあるとき「削除...」でフッタを移動先の選択に切り替え、移動先を選ぶまで「移動して削除」を無効にする。移動先にできる他チャンネルが無ければ削除ボタンを無効にする。所属クエリが無ければ従来の2段階クリックのまま。

**Acceptance criteria:**
- [x] 所属クエリがあるチャンネルは、移動先を選ぶまで削除できない
- [x] 削除後、クエリは移動先チャンネルの末尾に並び、次のtickを待たずサイドバーに表示される
- [x] 移動先にできる他チャンネルが無いとき、削除ボタンが無効になる
- [x] 所属クエリが無いチャンネルは、従来の2段階クリックで削除できる

**Verification:**
- [x] `cd Core && swift test`(167テスト。付け替えのテスト3件を追加)
- [x] 検証用のチャンネル2つとクエリ1つを一時的に足した実アプリで、DEBUGフック(`debug.armChannelDelete`、`debug.confirmChannelDelete`)により移動先の選択と削除を実行し、保存データとサイドバーで付け替えを確認(検証後に設定を復元)

**Dependencies:** None / **Files:** `Core/Sources/Core/Queries.swift`, `Core/Tests/CoreTests/QueriesTests.swift`, `App/PanelView.swift`, `App/SharedViews.swift`, `SPEC.md`, `docs/queries-and-channels.md`, `docs/ubiquitous-language.md`, `.interface-design/system.md`, `tasks/todo.md` / **Scope:** S

### Task 101: チャンネルとクエリのYAML書き出し・読み込み

**Description:** チャンネルとクエリの設定をYAMLファイルへ書き出し、読み込めるようにする(バックアップや別のMacへの移行用)。YAMLの解析と生成はYamsに任せる(当初は自前の部分集合で実装したが、ユーザーが依存の追加を承認したため、Yamsに切り替えた。2026-12-08)。Coreに、チャンネル、クエリ、ホスト参照を扱う `SettingsFile`(書き出しの `export`、検証付き読み込みの `decode`)を追加する。`Yams.compose` で行番号付きの `Node` の木を構築して走査し、書き出しも `Node` から生成する。クエリは所属チャンネルの下に入れ子にし、idを書き出して履歴を維持する。ホストはホスト名で参照し、読み込み時に未登録のホストのみを追加する。一般設定に「チャンネルとクエリ」グループを追加し、書き出し(保存パネル)と読み込み(開くパネル、確認ダイアログ)のボタンを配置する。これらのモーダルの表示中にパネルが閉じないよう、`CenteredPanelController` に、モーダル中はキーウィンドウでなくなってもパネルを閉じない仕組みを追加する(設計は plan.md Phase 19を正とする)。

**Acceptance criteria:**
- [x] プリセットを書き出したYAMLが期待する文字列と完全に一致し、読み込み直すとチャンネルとクエリ(id、並び順、フラグ、hostID)が元に戻る
- [x] ホスト名は、github.com がnil、既存のGHESホストがそのidに解決され、未登録のホストは1つだけ追加される(2回参照しても1つ)。不正なホスト名はエラーになる
- [x] idを省略すると新しいUUIDが割り当てられる。重複または不正なid、不明なキー、必須キーの欠落、型の誤り、空の名前、未対応のversion、11件以上のクエリは `SettingsFileError` になる(行に起因するものは行番号付き)
- [x] 書き出しは、ホスト一覧に存在しないホストを参照するクエリがあるとエラーになり、所属チャンネルが存在しないクエリは出力しない
- [x] 書き出したYAMLを実在のYAMLパーサ(PyYAML)で期待どおりの構造に読み込め、PyYAMLが出力したYAMLも読み込める
- [ ] 一般設定の「書き出す…」でYAMLを保存でき、「読み込む…」では確認ダイアログを経てチャンネルとクエリが置き換えられ、次のtickを待たずにサイドバーとメニューバーへ反映される
- [ ] 保存パネル、開くパネル、アラートの表示中も浮遊パネルが閉じず、それらを閉じた後にパネルへ操作が戻る
- [ ] 誤りのあるファイルを読み込むとエラーのアラートが表示され、設定は変更されない

**Verification:**
- [x] Linux上のハーネスでCoreの `swift test` を実行(@MainActorのテストを除く139件がすべて成功。うち設定ファイルのテストは SettingsFileExportTests 8件、SettingsFileRoundTripTests 5件、SettingsFileDecodeTests 21件)。また、書き出しで `represented()` を外して文字列を引用符なしで出力する変更と、不明なキーの検査を外す変更をそれぞれ意図的に加え、該当するテストが失敗することを確認
- [x] Yamsで書き出したYAML(引用符が必要な名前とGHESホストを含む31チャンネル、10クエリ)を `yaml.safe_load` で読み込み、構造と型(文字列、真偽値)が期待と一致することを確認。PyYAMLが `safe_dump` で出力したYAML(単一引用符、`\x80` や絵文字の `\U` エスケープを含む)も、Coreが同じ結果に読み込むことを確認
- [ ] macOSで `cd Core && swift test` がすべて成功する
- [ ] macOSで `make build` が成功し、実アプリで書き出し→(クエリを編集)→読み込みを行って、上記の受け入れ基準のうちUI側の3項目を確認する
- [ ] 同じ手順をパネルを開いた状態で行い、モーダルの前後でパネルが閉じないことを確認する(アプリが非アクティブな状態から開始する場合も含む)

**Dependencies:** None / **Files:** `Core/Package.swift`, `Core/Package.resolved`, `Core/Sources/Core/SettingsFile.swift`, `Core/Sources/Core/Queries.swift`, `Core/Tests/CoreTests/SettingsFileTests.swift`, `App/SettingsView.swift`, `App/AppController.swift`, `App/CenteredPanelController.swift`, `SPEC.md`, `README.md`, `docs/queries-and-channels.md`, `docs/ubiquitous-language.md`, `tasks/plan.md`, `tasks/todo.md` / **Scope:** M
