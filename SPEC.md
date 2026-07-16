# Spec: gh-menubar

GitHubのPR・issue・通知をMacのメニューバーから監視する常駐アプリ。

実装計画は `tasks/plan.md`、タスクリストは `tasks/todo.md` を参照。

## Objective

GitHubの以下4対象をメニューバーから常時監視し、重要イベントをmacOS通知センターにプッシュする。**監視専用**であり、マージ・コメント等の書き込み操作は行わない。各項目のクリックでブラウザの該当ページを開く。

監視対象:

1. 自分にレビュー依頼されているPR
2. 自分が作成したPRの状態(CI結果・レビュー状態)
3. 自分にアサインされているissue
4. GitHubの未読通知(メンション、コメント返信など)

利用者は当面作者本人のみ。コード署名・Notarization・配布はスコープ外。

### 動作要件

- **表示**: ポップオーバーに4セクション(レビュー依頼 / 自分のPR / issue / 通知)を表示する
- **一覧性**: ポップオーバーを開いた瞬間、スクロールせずに全セクションの存在と状態が分かること
  - 3列のマルチカラムレイアウト: PR列(レビュー依頼+自分のPRを縦積み)/ issue列 / 通知列。各列は独立してスクロールする
  - 各セクションのヘッダに件数と警告状態(自分のPRのCI失敗・要修正)を表示。中身は折りたたまず全件表示
  - ポップオーバーは幅760・高さ520程度の固定サイズ
- **メニューバー表示**: セクション別のアイコン+数値で、ポップオーバーを開かなくても状態が分かるようにする
  - レビュー依頼件数 / 未読通知件数をそれぞれアイコン+数値で表示(0件の項目は数値を出さない)
  - 自分のPRにCI失敗があるときは警告アイコンを表示
- **通知**: 差分イベント(新レビュー依頼 / CI失敗・回復 / 承認・要修正 / 新着通知)をmacOS通知に流す。イベント種別ごとにON/OFF設定可能。初回取得時は通知しない
- **認証**: ローカル `gh` CLIの `gh auth token` を流用。トークンはメモリ保持のみ
- **ポーリング**: 設定間隔(30秒/1分/5分、デフォルト1分)。毎tick 2リクエスト(GraphQL 1本 + REST通知1本)
- **エラー時**: 落ちない・騒がない・状態が見える。ネットワーク断は前回結果を表示したまま「最終更新: N分前 ⚠︎」、認証エラーは再ログイン手順表示、レート制限はリセット時刻まで待機
- **エンドポイント**: 設定可能(デフォルト github.com)。将来のGHES対応の布石
- **設定**: ポーリング間隔 / 通知トグル4種 / エンドポイント / ログイン時自動起動(`SMAppService`)

## Tech Stack

- Swift 6.3(Swift 6言語モード、strict concurrency)/ SwiftUI / macOS 14+(`@Observable` 使用のため)
- `MenuBarExtra`(`.window` スタイル)+ `LSUIElement` でメニューバー常駐
- GitHub GraphQL API(PR/issue)+ REST API(通知)のハイブリッド
- 外部依存パッケージなし(CoreはFoundationのみ)。ビルドツールにXcodeGen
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
│   │   ├── Auth/                    # CommandRunner, TokenProvider
│   │   ├── GitHubClient/            # GraphQL + REST クライアント
│   │   ├── Polling/                 # SnapshotDiff, PollingService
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
  - GitHubへの書き込み操作(マージ・Approve・コメント等)の実装
  - 失敗するテストの削除・無効化による回避
  - 生成物(`GHMenubar.xcodeproj/`, `build/`, `.build/`)のコミット

## Success Criteria

- `cd Core && swift test` が全件パスする
- `xcodegen generate` + `xcodebuild` でアプリがビルドでき、起動するとDockに出ずメニューバーに常駐する
- 実アカウントで4セクション(レビュー依頼 / 自分のPR / issue / 通知)が表示され、行クリックでブラウザが開く
- ポップオーバーを開いた直後、スクロールせずに3列で4セクション全ての件数と警告状態(CI失敗など)が確認できる
- メニューバーの表示だけでレビュー依頼数・未読通知数・CI失敗の有無が分かる
- レビュー依頼・CI失敗などの差分イベントでmacOS通知が届き、クリックで該当ページが開く。設定でイベント種別ごとにOFFにできる
- ネットワーク断で落ちずに「最終更新: N分前 ⚠︎」表示となり、復帰で自動回復する。`gh auth logout` 状態では再ログイン手順を表示する

## Open Questions

なし。スコープ外: 書き込み操作 / 複数アカウント / GHESの実対応(エンドポイント設定可能にするまで)/ 署名・配布。
