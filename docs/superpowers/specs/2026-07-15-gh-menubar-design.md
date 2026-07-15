# gh-menubar 設計ドキュメント

作成日: 2026-07-15

## 概要

GitHubのPR・issue・通知をMacのメニューバーから監視するための常駐アプリ。監視と通知が主目的であり、マージやコメントなどの操作は行わない。各項目のクリックでブラウザの該当ページを開く。

## 要件

- **監視対象**(4種):
  - 自分にレビュー依頼されているPR
  - 自分が作成したPRの状態(CI結果、レビュー状態)
  - 自分にアサインされているissue
  - GitHubの未読通知(メンション、コメント返信など)
- **通知**: メニューバーアイコンのバッジ表示に加え、重要イベントをmacOS通知センターにプッシュする。イベント種別ごとにON/OFFを設定できる。
- **認証**: ローカルの `gh` CLIの認証情報(`gh auth token`)を流用する。
- **対象環境**: github.com。APIエンドポイントを設定可能にし、将来のGHES対応に備える。
- **利用者**: 当面は作者本人のみ。コード署名・Notarizationは不要。

## 技術スタック

- Swift / SwiftUI、macOS 14+
- `MenuBarExtra`(`.window` スタイル)によるメニューバー常駐。`LSUIElement` でDockアイコン非表示
- GitHub GraphQL API(PR・issue取得)+ REST API(通知取得)のハイブリッド

### 採用理由と却下した代替案

- **RESTのみ**: Search APIはCI結果やレビュー状態を返さないため、PRごとに追加リクエストが必要になりレート制限(Search: 30req/分)に当たりやすい。却下。
- **gh CLIのサブプロセス実行**: プロセス起動のオーバーヘッドと出力形式への依存が脆く、常駐ポーリングに不向き。却下(トークン取得のみに限定して使用)。

## プロジェクト構成

```
gh-menubar/
├── GHMenubar.xcodeproj          # アプリ本体(薄いUI層)
│   └── Sources/                 # MenuBarExtra、ポップオーバーUI、設定画面
└── Core/                        # ローカルSwift Package(ロジック全部)
    ├── Sources/Core/
    │   ├── GitHubClient/        # GraphQL + RESTクライアント
    │   ├── Models/              # PullRequest, Issue, Notification等
    │   ├── Polling/             # ポーリングと差分検出
    │   └── Auth/                # gh auth token の取得
    └── Tests/
```

ロジックをローカルSwift Packageに寄せることで、`swift test` によりXcodeを開かずにテストを実行でき、UIとロジックの境界が強制される。アプリターゲットはCoreが公開するObservableな状態を表示するだけに保つ。

## コンポーネント

| コンポーネント | 責務 |
|---|---|
| `TokenProvider` | 起動時に `gh auth token` をサブプロセス実行してトークンをメモリ保持。認証エラー時に再取得 |
| `GitHubClient` | GraphQL(PR/issue)とREST(通知)の実行。エンドポイントはinitで注入 |
| `PollingService` | 設定間隔(デフォルト60秒)で監視対象を取得し、前回スナップショットとの差分イベントを算出 |
| `AppState` | `@Observable` なアプリ全体の状態。各セクションのデータ、最終更新時刻、エラー状態 |
| `Notifier` | 差分イベントを設定に従って `UNUserNotificationCenter` の通知に変換 |

## データフロー

### 起動時(1回)

1. `TokenProvider` が `gh auth token` を実行してトークンを取得。失敗時はポップオーバーにセットアップ案内(ghのインストール / `gh auth login`)を表示。
2. GraphQL `viewer { login }` で自分のログイン名を取得。

### ポーリング(毎tick、デフォルト60秒)

リクエストは毎回2本。

**1本目: GraphQL。** エイリアスで3つの検索を1クエリに束ねる:

```graphql
query {
  reviewRequested: search(query: "is:open is:pr review-requested:@me", type: ISSUE, first: 30) { ... }
  myPRs:           search(query: "is:open is:pr author:@me",           type: ISSUE, first: 30) { ... }
  assignedIssues:  search(query: "is:open is:issue assignee:@me",      type: ISSUE, first: 30) { ... }
}
```

PRノードから取得するフィールド: `title`、`url`、リポジトリ名、`number`、`updatedAt`、`reviewDecision`、`statusCheckRollup.state`、`isDraft`。issueノードは `title`、`url`、リポジトリ名、`number`、`updatedAt`。

各セクションの表示件数は最大30件(`first: 30`)。ページネーションは行わない。

**2本目: REST `GET /notifications`(未読のみ)。** `Last-Modified` / `If-Modified-Since` による条件付きリクエストを使い、変化がなければ304でレート制限を消費しない。レスポンスの `X-Poll-Interval` が指定する最低間隔を尊重する(設定値と `X-Poll-Interval` の大きい方を採用)。

### 差分検出と通知

`PollingService` が新旧スナップショットを比較して検出するイベント:

- 新しいレビュー依頼が来た
- 自分のPRのCI状態が変化した(成功→失敗、失敗→成功)
- 自分のPRが承認された / 要修正(CHANGES_REQUESTED)になった
- 新しい未読通知が来た

各イベント種別はユーザー設定でON/OFF可能。ONのイベントのみ `Notifier` がmacOS通知に流す。通知クリックで該当ページをブラウザで開く。初回取得時(前回スナップショットが存在しない場合)は通知を発火しない。

### 状態反映とUI

- 取得結果は `AppState` にMainActorで反映。
- ポップオーバーは4セクション(レビュー依頼 / 自分のPR / issue / 通知)。各行にタイトル、リポジトリ名、CI・レビュー状態アイコン(PRのみ)を表示。行クリックでブラウザを開く。
- メニューバーアイコンのバッジ件数 = レビュー依頼数 + 未読通知数。自分のPRにCI失敗があるときはアイコンを警告表示に変える。

### レート制限の見積もり

GraphQLは5000ポイント/時に対して毎分1クエリ(数ポイント)で余裕。REST通知は条件付きリクエストにより304は制限を消費しない。

## エラー処理

原則: 常駐アプリとして「落ちない・騒がない・状態が見える」。

- **ネットワークエラー / タイムアウト**: 前回の取得結果を表示したまま、ポップオーバー上部に「最終更新: N分前 ⚠︎」を表示。次のtickで自動リトライ。macOS通知は出さない。
- **認証エラー (401)**: ポーリングを停止し、`gh auth token` の再取得を1回試行。失敗したらアイコンを警告状態にし、ポップオーバーに再ログイン手順を表示。
- **レート制限 (403/429)**: `X-RateLimit-Reset` の時刻まで次のポーリングを延期。
- **GraphQL部分エラー**: 取得できたセクションのみ更新し、失敗したセクションは前回値を保持。

## 設定

UserDefaultsに永続化し、設定ウィンドウから変更する。

- ポーリング間隔: 30秒 / 1分(デフォルト) / 5分
- 通知ON/OFF(イベント種別ごと): レビュー依頼 / CI失敗 / 承認・要修正 / 新着通知
- APIエンドポイント: デフォルト `https://api.github.com`(GraphQLは `https://api.github.com/graphql`)。GHES対応の布石
- ログイン時の自動起動: `SMAppService` を使用

## テスト方針

Coreパッケージに対して `swift test` でユニットテストを実行する。

- **GitHubClient**: `URLProtocol` スタブでHTTP層をモックし、GraphQL/RESTレスポンスのデコード、条件付きリクエスト(304)の挙動を検証
- **PollingServiceの差分検出**: 「旧スナップショット + 新スナップショット → 期待イベント列」のテーブル駆動テスト。アプリの核なので最も厚くする
- **TokenProvider**: プロセス実行を抽象化し、`gh` コマンドの成功 / 失敗 / 未インストールの各ケースを検証
- **UI層**: テスト対象外(手動確認)

## スコープ外

- PRのマージ・Approve・コメントなどの書き込み操作
- 複数アカウントの同時監視
- GHESの実対応(エンドポイント設定可能にするまでが今回のスコープ)
- コード署名・Notarization・配布
