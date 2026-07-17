# Spec: gh-menubar

GitHubのPR・issue・通知をMacのメニューバーから監視する常駐アプリ。

実装計画は `tasks/plan.md`、タスクリストは `tasks/todo.md` を参照。

## Objective

GitHubの以下4対象をメニューバーから常時監視し、重要イベントをmacOS通知センターにプッシュする。**監視専用**であり、マージ・コメント等の書き込み操作は行わない。各項目のクリックでブラウザの該当ページを開く。

監視対象:

1. **ユーザー定義セクション** — GitHub検索クエリにマッチするPR/issueの一覧。チームごとの運用(例: `need_review` ラベルが付いてはじめてレビュー待ちとみなす)に合わせて、ユーザーが自分で条件を定義できる。初回起動時のプリセットは「レビュー依頼」「自分のPR」「アサインissue」の3つ
2. GitHubの未読通知(メンション、コメント返信など)

利用者は当面作者本人のみ。コード署名・Notarization・配布はスコープ外。

### 動作要件

- **カスタムセクション**: PR/issue一覧はユーザー定義のセクションで構成する
  - セクション = 名前 + アイコン(SF Symbol、プリセットのパレットから選択)+ 条件 + 通知設定 + メニューバーバッジ設定。サイドバーから追加・編集・削除・並び替えでき、エディタを閉じると**即座にポーリングして反映**される(再起動不要)
  - 並び替えはポップオーバー内でもセクション見出しのドラッグ&ドロップででき、即時反映される
  - 条件は2モード: **フォーム**(種別 PR/issue、対象: レビュー依頼/自分が作成/アサイン、ラベル含む・除く、リポジトリ/org)と**詳細モード**(GitHub検索クエリ直書き)。フォームは内部的に検索クエリ文字列を生成し、**保存形式はクエリ文字列に統一**する(フォームで表現できない条件は詳細モードで書く)
  - 初回起動時のプリセット: レビュー依頼(`is:open is:pr review-requested:@me`)/ 自分のPR(`is:open is:pr author:@me`)/ アサインissue(`is:open is:issue assignee:@me`)。従来の通知設定に相当するトグルを引き継ぐ
  - セクション数の上限は10(全セクションをGraphQL 1クエリにエイリアスで束ねてレート制限を維持するため)
  - クエリが不正(GraphQLエラー)なセクションはそのセクションだけエラー表示し、他は動作を続ける
- **表示**: 4ペイン構成 — **サイドバー**(セクション一覧)/ アイテム一覧(表示ONのセクションを設定順にグループ表示、単一スクロール)/ **タイムライン** / 通知。右端のアイコンレール(ベル+未読件数、その下に時計アイコン)で通知・タイムラインの各ペインを**独立に**開閉でき、同時表示もできる。状態はそれぞれ記憶される
  - サイドバーの各セクション行から1クリックで: ⚙(そのセクションの設定を開く)/ 👁(表示・非表示の切り替え)。下部の「追加」で新規セクションを作成して即エディタを開く。ドラッグで並び替え
  - 非表示(`isVisible = false`)は**表示専用**のフラグ: 一覧から消えるが、ポーリング・通知・メニューバーバッジは従来通り動く
  - アイテム一覧のセクション見出しはクリックで折りたたみでき、状態は記憶される。見出しには件数・警告を常に表示
  - サイドバー・アイテム一覧・タイムライン列・通知列は各自の幅を持ち、ウィンドウ幅は合計から導出される。ペイン境界のドラッグは隣接2ペイン間で幅を移し(ウィンドウ幅不変)、ウィンドウ左右端のドラッグはアイテム一覧の幅を増減する。タイムライン列・通知列の表示切り替えはウィンドウ幅の増減として現れ、他ペインの幅は変わらない。幅は記憶される
- **メニューバー表示**: 「バッジに含める」トグルがONのセクションを**それぞれのアイコン+件数で個別に**表示(設定順、0件も「0」と表示)+ 未読通知数(ベルアイコン)。CI通知がONのセクション内にCI失敗PRがあるときは警告アイコン
- **通知(macOS)**: セクションごとに3トグル — ①新しくセクションにマッチした ②CI失敗・回復 ③承認・要修正。通知列(未読通知)の新着は独立トグル。初回取得時と**セクション定義の変更直後の1tick**は発火しない(クエリ変更による通知爆発の防止)
- **認証**: ローカル `gh` CLIの `gh auth token --hostname <ホスト名>` を流用し、ホスト別にトークンを取得する。トークンはメモリ保持のみで、取得先ホスト以外へは送らない(コメントURLの同一ホスト検証・リダイレクト不追従)
- **ポーリング**: 設定間隔(30秒/1分/5分、デフォルト1分)。毎tick、ホストごとに2リクエスト(GraphQL 1本 + REST通知1本)を並列に行う
- **通知の詳細**: 通知行に最新コメントの投稿者と本文抜粋(2行まで)を表示する。`latest_comment_url` を帰属ホスト+コメントURL単位でキャッシュし、新規・更新された通知の分だけ追加取得する(取得失敗した通知は従来表示のまま・リトライしない)
- **通知の既読化**: 行の✓で1件ずつ、通知列ヘッダの✓で全件を既読にできる(`PATCH /notifications/threads/{id}` / `PUT /notifications`)。成功時はローカルから即時除去し、条件付きリクエストをリセットしてサーバ状態と同期する
- **変更タイムライン**: ポーリング差分で検知したPR/issue系イベント(新規マッチ / CI失敗 / CI回復 / 承認 / 要修正)を新しい順に一覧表示する専用ペイン。新規通知イベントは通知ペインと重複するため対象外
  - macOS通知のセクション別トグルとは**独立に**、対象イベントをすべて記録する(通知OFFのセクションのイベントもタイムラインには残る)
  - 記録の抑制ルールはmacOS通知と共通(`SnapshotDiff` の発火ルールに従う): 初回取得時・セクション定義変更直後の1tick・ホスト障害からの復帰時は記録しない
  - 各行はイベント種別のアイコン+ラベル、アイテムのタイトル・リポジトリ・番号、セクション名、検知時刻(相対表示)を表示する。セクション名は**記録時点の値**を保持し、後からセクションを改名・削除しても過去の行の表示は変わらない
  - 行クリックで該当PR/issueをブラウザで開く。ペインヘッダのボタンで履歴を全件クリアできる
  - 履歴は最大200件をUserDefaultsに永続化し、再起動後も保持する。超過分は古いものから自動削除する
- **エラー時**: 落ちない・騒がない・状態が見える。ネットワーク断は前回結果を表示したまま「最終更新: N分前 ⚠︎」、認証エラーは再ログイン手順表示、レート制限はリセット時刻まで待機
- **APIホスト(GHES対応)**: github.comに加えて任意のGHESをホスト名で追加できる。エンドポイントURLはホスト名から規約で導出する(`https://<ホスト名>/api/graphql` / `/api/v3`。HTTPS固定・個別URL入力なし)。セクションごとに取得先ホストを選べる(未指定はgithub.com)。ホスト単位の失敗(認証・障害・レート制限)はそのホストのセクション・通知に閉じ、他ホストはポーリングを続ける。2ホスト以上のときサイドバーはホスト別にグループ表示し、障害中のホストには見出しに注記を出す
- **設定**: セクション管理はサイドバー、一般設定(ポーリング間隔 / APIホスト / 自動起動 / ショートカットキー)はサイドバーの「設定」から右ペインに表示する(独立ウィンドウなし)
- **グローバルショートカット**: 設定で指定したショートカットキーで、どのアプリを使用中でもポップオーバーをトグルする(閉じていれば開いてキーフォーカスを移し、開いていれば閉じる)
  - デフォルトは**未設定**。一般設定のキー録画欄(`KeyboardShortcuts.Recorder`)でユーザーが登録して初めて有効になる。録画欄から解除も可能
  - `MenuBarExtra` をプログラムから開く公式APIは存在しないため、自アプリの `NSStatusBarWindow` からステータスアイテムのボタンを見つけて `performClick` する回避策を使う(右クリックメニューと同系統)。ボタンが見つからない場合は何もしない(既存動作に影響を与えない)
- **終了**: メニューバーアイコンの右クリックメニュー、またはポップオーバー内で ⌘Q。フッタは持たない

## Tech Stack

- Swift 6.3(Swift 6言語モード、strict concurrency)/ SwiftUI / macOS 14+(`@Observable` 使用のため)
- `MenuBarExtra`(`.window` スタイル)+ `LSUIElement` でメニューバー常駐
- GitHub GraphQL API(PR/issue)+ REST API(通知)のハイブリッド
- 外部依存はApp層の [KeyboardShortcuts](https://github.com/sindresorhus/KeyboardShortcuts)(グローバルホットキー登録+キー録画UI)のみ。**CoreはFoundationのみを維持**する。ビルドツールにXcodeGen(`project.yml` の `packages:` にSPM依存を定義)
- テストはXCTest

## Commands

```sh
# Coreのテスト(開発の基本ループ)
cd Core && swift test

# Xcodeプロジェクト生成(project.ymlから。xcodeprojはgit管理外)
xcodegen generate

# アプリのビルド(要Xcode本体)
xcodebuild -project GHMenubar.xcodeproj -scheme GHMenubar \
  -configuration Debug -derivedDataPath build build

# アプリの起動(手動確認用)
open build/Build/Products/Debug/GHMenubar.app
```

## Project Structure

```
gh-menubar/
├── SPEC.md                  # 本ファイル(何を作るか)
├── tasks/                   # 実装計画とタスクリスト(どう作るか)
│   ├── plan.md
│   └── todo.md
├── project.yml              # XcodeGen定義(xcodeprojは生成物)
├── Core/                    # ローカルSwift Package(ロジック全部)
│   ├── Package.swift
│   ├── Sources/Core/
│   │   ├── Models.swift             # PullRequest, Issue, NotificationItem, Snapshot
│   │   ├── Hosts.swift              # GitHubHost, HostStore(GHESマルチホスト)
│   │   ├── Auth/                    # CommandRunner, TokenProvider
│   │   ├── GitHubClient/            # GraphQL + REST クライアント
│   │   ├── Polling/                 # SnapshotDiff, PollingService
│   │   ├── Timeline.swift           # TimelineEvent, TimelineStore(イベント履歴の永続化)
│   │   ├── Notifier.swift           # Event → NotificationContent 変換
│   │   └── AppState.swift           # @Observable なアプリ状態
│   └── Tests/CoreTests/             # 各Sourceファイルに対応するテスト
└── App/                     # アプリターゲット(薄いUI層、テストなし)
    ├── GHMenubarApp.swift           # @main, MenuBarExtra, Settings scene
    ├── AppController.swift          # 起動処理・ポーリングループ・通知発火
    ├── MenuBarLabel.swift / PopoverView.swift / SettingsView.swift
    └── UserNotificationPresenter.swift
```

原則: ロジックはすべてCoreに置き、`swift test` で検証可能にする。App層はCoreの `@Observable` 状態を表示するだけに保つ。

## Code Style

公開コントラクトは `tasks/plan.md` の「主要コントラクト」を正とする。スタイルの例:

```swift
public enum TickError: Error, Equatable { case network; case auth; case rateLimited(until: Date?) }

public actor PollingService {
    public init(client: any GitHubFetching,
                refreshToken: @escaping @Sendable () async throws -> Void = {},
                now: @escaping @Sendable () -> Date = { Date() })
    public func tick() async -> TickOutcome
}
```

規約:

- Coreの公開型は `public` + `Sendable`、値型は `Equatable` を付ける
- 依存(エンドポイント、トークン取得、時刻、プロセス実行、HTTP層)はすべてinitで注入する。テストではプロトコル/クロージャ差し替えでモックする
- 状態を持つ非同期コンポーネントは `actor`、UI状態は `@Observable @MainActor final class`
- エラーは列挙型で表現し、呼び出し側が分岐できる形にする(`GitHubClientError`, `TokenError` 等)
- GraphQL列挙値はrawValueで対応付ける(`case failure = "FAILURE"`)

## Testing Strategy

- フレームワーク: XCTest。テストは `Core/Tests/CoreTests/` に、Sourceファイル1つに対しテストファイル1つ
- 実行: `cd Core && swift test`(Xcode不要)
- TDDで進める: テストを書き失敗を確認 → 実装 → 全テスト通過 → コミット
- HTTP層は `URLProtocol` スタブ、プロセス実行はプロトコルモックで差し替える
- 差分検出(`SnapshotDiff`)はアプリの核なのでテーブル駆動テストで最も厚くする
- App層(UI)はテスト対象外。`tasks/todo.md` の各タスクの手動確認手順で検証する

## Boundaries

- **Always(常に行う)**
  - コミット前に `cd Core && swift test` を実行し全テスト通過を確認する
  - `tasks/todo.md` のタスク単位でコミットし、完了チェックを更新する
  - 新しいロジックはCoreに置き、テストを先に書く
  - APIエンドポイント・トークン取得・時刻などの依存はinitで注入する
- **Ask first(事前に確認する)**
  - 外部依存パッケージの追加
  - `tasks/plan.md` の主要コントラクトからの逸脱
  - GraphQLクエリの取得フィールド・件数上限(first: 30)の変更
  - 対象OSバージョン・Swiftバージョンの変更
  - project.yml の署名・Info.plist設定の変更
- **Never(決して行わない)**
  - トークン・秘密情報のコミット、ログ出力、ディスク保存
  - GitHubへの書き込み操作(マージ・Approve・コメント等)の実装。ただし**通知の既読化はスコープ内**(コード・レビュー状態を変えない通知状態の操作のため)
  - 失敗するテストの削除・無効化による回避
  - 生成物(`GHMenubar.xcodeproj/`, `build/`, `.build/`)のコミット

## Success Criteria

- `cd Core && swift test` が全件パスする
- `xcodegen generate` + `xcodebuild` でアプリがビルドでき、起動するとDockに出ずメニューバーに常駐する
- 実アカウントで定義済みセクションと通知が表示され、行クリックでブラウザが開く
- ポップオーバーを開いた直後、スクロールせずに全セクションの件数と警告状態(CI失敗など)が確認できる
- メニューバーの表示だけでバッジ対象セクションごとの件数・未読通知数・CI失敗の有無が分かる
- セクションの追加・編集・削除・並び替えが設定画面からでき、次のtickから反映される
- 具体例(チーム運用): `is:open is:pr review-requested:@me label:need_review` のセクションを作ると、レビュー依頼済みPRに `need_review` ラベルが付いた瞬間に「新しくセクションにマッチした」通知が届く。`-label:need_review` の準備中セクションを並べて作ることもできる
- レビュー依頼・CI失敗などの差分イベントでmacOS通知が届き、クリックで該当ページが開く。設定でイベント種別ごとにOFFにできる
- タイムラインペインを開くと、ポーリングで検知したPR/issue系の変更イベント(例: CI失敗)が新しい順に並び、行クリックで該当ページが開く。macOS通知をOFFにしたセクションのイベントも記録される
- アプリを再起動してもタイムラインの履歴が保持されており、全クリアボタンで空にできる
- ネットワーク断で落ちずに「最終更新: N分前 ⚠︎」表示となり、復帰で自動回復する。`gh auth logout` 状態では再ログイン手順を表示する
- 一般設定でショートカットキー(例: ⌃⇧G)を登録すると、他アプリの使用中でもそのキーでポップオーバーが開き、もう一度押すと閉じる。録画欄で解除すると反応しなくなる。未設定のままなら従来動作と完全に同一

## Open Questions

なし。スコープ外: 書き込み操作 / 複数アカウント(同一ホストに対する複数アカウントの意。ホストが異なれば `gh` のホスト別ログインで対応済み)/ 署名・配布。
