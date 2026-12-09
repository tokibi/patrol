# ユビキタス言語

このアプリに登場する概念とUI要素の呼び名を定める。
仕様書・解説文書・デザインシステム・コード・会話は、ここで定めた語を使う。
この文書は用語とコード上の名前の対応表を兼ねるため、例外的に実装名(型名)を記載する。
コンポーネントを改名した場合は、この表を同時に更新する。

用語は2層に分かれる。
**ドメインの語彙**は監視の仕組みを構成する概念で、UIの形が変わっても残る。
一方、**パネルの語彙**はUIの部位の名前で、ドメインの語彙を画面上の領域と部品に対応付ける。
SwiftUIコンポーネントの型名は、パネルの語彙の英語名に一致させる。

## ドメインの語彙

概念どうしの関係は解説文書が受け持つ(クエリとチャンネルの関係は[クエリとチャンネル](queries-and-channels.md)、イベントの生成は[イベントパイプライン](event-pipeline.md))。
ここでは名前と、その名前が指し示す範囲のみを定める。

| 用語 | 英語名 | 定義 | 実装 |
|---|---|---|---|
| クエリ | Query | GitHubの検索式でPR/issueを選び出す監視の単位。名前+条件+所属チャンネル | `QueryConfig` / `QuerySnapshot` |
| チャンネル | Channel | メニューバー表示とmacOS通知の出口の単位。サイドバーの最上位ナビゲーション | `ChannelConfig` |
| ルーティング | Routing | クエリのマッチ結果(アイテムとイベント)を所属チャンネルへ送ること | (概念のみ) |
| アイテム | Work Item | クエリにマッチしたPRまたはissue | `WorkItem` / `PullRequest` / `Issue` |
| check | Check | PRの個々のCI実行(GitHub ActionsのCheckRun、外部CIのcommit status)。状態は5値に正規化する | `PullRequest.Check` |
| レビュワー | Reviewer | PRのレビュー依頼相手とそのレビュー状態 | `PullRequest.Reviewer` |
| ラベル | Label | PR/issueに付いたGitHubのラベル | `LabelTag` |
| ホスト | Host | 取得先のGitHub API(github.com / GHES) | `GitHubHost` |
| スナップショット | Snapshot | 1回のポーリングで写し取った全クエリの状態。差分検出の入力 | `Snapshot` |
| tick | Tick | ポーリングの1周期 | `PollingService.tick` |
| イベント | Event | 新旧スナップショットの差分から再構成した出来事(新規マッチ / CI失敗 / CI回復 / 承認 / 修正リクエスト / 新規コメント) | `TimelineEvent`(旧称由来) |
| アクティビティ | Activity | 検知したイベントの履歴。パネルでは右ペインに表示される | `TimelineEntry` / `TimelineStore`(旧称由来) |
| セグメント | Segment | メニューバーに並ぶチャンネルのアイコン+件数の組 | `AppState.BadgeSegment` / `MenuBarLabel` |
| 設定ファイル | Settings File | チャンネルとクエリの設定を書き出し、読み込むためのYAMLファイル。ホストはホスト名で参照する | `SettingsFile` / `ImportedSettings` |

## パネルの解剖

パネルは3ペインで構成される。
フィードとアクティビティは選択中チャンネルにスコープされ、各列の上部にそれぞれ固定見出し(フィードは選択中チャンネル名、アクティビティはタブと操作)を持つ。

```mermaid
flowchart TB
    menubar["メニューバー(セグメントの列)"] -->|クリックで開く| panel
    subgraph panel["パネル"]
        direction TB
        banner["ステータスバナー(異常時のみ)"]
        subgraph columns["3ペイン"]
            direction LR
            sidebar["サイドバー<br/>(チャンネルツリー+設定ナビ)"]
            subgraph scoped["選択中チャンネルの領域"]
                direction LR
                feed["フィード<br/>(チャンネル見出し+クエリグループの列)"]
                activity["アクティビティ<br/>(見出し+イベント履歴)"]
            end
        end
    end
```

### 領域

| 用語 | 英語名 | 定義 | 実装 |
|---|---|---|---|
| パネル | Panel | 浮遊するアプリ唯一のウィンドウ | `PanelView` / `CenteredPanelController` |
| ステータスバナー | Status Banner | 認証エラー・レート制限・ネットワーク断の場合のみ上部に現れる帯 | `StatusBanner` |
| サイドバー | Sidebar | 左ペイン。チャンネルツリーと設定ナビ | `SidebarView` |
| チャンネル見出し | Channel Name Header | フィード列の固定見出し。選択中チャンネルのアイコン・名前・件数と、アクティビティ非表示時のみ開閉ボタンを持つ | `ChannelNameHeader` |
| フィード | Feed | 中央ペイン。選択中チャンネル配下の全クエリ結果を単一スクロールで表示する | `FeedView` |
| アクティビティ(右ペイン) | Activity | 右ペイン。選択中チャンネルのイベント履歴と、タブ・アーカイブ・開閉ボタンを持つ固定見出し | `ActivityView` |
| 設定 | Settings | サイドバーの「設定」から右側全域に表示する一般設定 | `GeneralSettingsView` |
| クエリエディタ | Query Editor | クエリの条件・所属チャンネルを編集するパネル内モーダル | `QueryEditorDialog` / `QueryEditorView` |

### 行と部品

| 用語 | 英語名 | 定義 | 実装 |
|---|---|---|---|
| チャンネル行 | Channel Row | サイドバー最上位の行。クリックで選択、ホバーで「+」(クエリ追加)と開閉シェブロン | `SidebarChannelRow` |
| クエリ行 | Query Row | チャンネル配下の行。クリックでフィードの該当クエリグループへジャンプ | `SidebarQueryRow` |
| ツリーレール | Tree Rail | 包含を示す垂直レール。サイドバーのチャンネルツリーとcheck一覧の展開部で同じ言語 | (`SidebarView` 内のオーバーレイ) |
| ナビ行 | Nav Row | サイドバー下部の設定への入口 | `SidebarNavRow` |
| クエリグループ | Query Group | フィード内の1クエリ分のまとまり(クエリ見出し+アイテム行の束)。見出しクリックで折りたたみ | `QueryGroup` |
| PR行 / Issue行 | Pull Request Row / Issue Row | アイテム1件の行。タイトルとリポジトリリンクのクリックでブラウザを開き、checkを持つPRは行全体のクリックでcheck一覧を展開する | `PullRequestRow` / `IssueRow` |
| ホバー行 | Hover Row | hover背景を持つ行コンポーネントの基底 | `HoverRow` |
| グリフ | Glyph | 行頭の状態アイコン列(CI状態・イベント種別。checkを持つPR行はホバー時に開閉シェブロンへ切り替わる) | `rowGlyph` |
| メタ行 | Meta Line | リポジトリ#番号・相対時刻などを `·` で連結した注釈行 | `metaLine` |
| ラベルチップ | Label Chips | ラベルの一覧。色はドットで示す | `LabelChips` |
| レビュワースタック | Reviewer Stack | レビュワーのアバターを重ねた列。状態はリング色で示す | `ReviewerStack` |
| checkサマリ | Check Summary | PR行のメタ行右端に常設する、状態グリフ+件数の対の列(クリック操作は持たず、展開はPR行全体のクリックで行う) | `CheckSummary` |
| check一覧 | Check List | checkサマリの直下に展開される内訳。要行動順に状態ごとの塊で並ぶ | `CheckList` / `CheckRow` |
| アクティビティ行 | Activity Row | 未読またはアーカイブ済みのイベント1件の行。種別ラベル+タイトル+メタ行 | `ActivityRow` |

### 挙動

- **選択**:チャンネル行のクリック。フィードとアクティビティをそのチャンネルにスコープする
- **ジャンプ**:クエリ行やクエリ見出しの警告のクリックで、フィードの該当位置へスクロールすること
- **折りたたみ**:チャンネルツリー・クエリグループの開閉。状態は起動間で保持される
- **展開**:checkを持つPR行のクリックでcheck一覧を開くこと。状態はセッション内のみ保持される
- **2段階クリック**:破壊的操作(クエリやチャンネルの削除)を、1回目で武装・2回目で確定するインライン確認で実行すること(`DeleteConfirmButton`)。所属クエリがあるチャンネルの削除は、1回目で移動先の選択を開き、移動先を選んでから「移動して削除」で確定する
- **アーカイブ**:選択中チャンネルの未読アクティビティを履歴に残したまま、アーカイブタブへ移すこと

## 旧称

改名済みの用語。保存キーとCore層の型名は既存データとの互換のため旧名のまま残っており、改名の対象にしない。
新しいコード・文書・UI文言では現行の用語のみを使う。

| 旧称 | 現行 | 旧名が残る場所 |
|---|---|---|
| セクション → フィルタ | クエリ | 保存キー `sections.v1` / `collapsedSections` |
| 変更タイムライン | アクティビティ | `Timeline*` の型名・保存キー `timeline.v1` |
| 未読通知(REST系統) | 廃止(2026-07) | アクティビティ行のreason別アイコン(履歴表示専用) |
| 作業列(work column) | フィード | 保存キー `workColumnWidth` |
| 通知列・右ペイン各種 | アクティビティ | 保存キー `rightPane*` / `notificationColumnWidth` |
| ポップオーバー | パネル | 保存キー `popoverWidth`(幅移行の読み出し専用) |

「右ペイン」は位置を指す呼称としては引き続き使ってよい(仕様書の「右ペイン(アクティビティ)」など)。
ただし、コンポーネント名と機能の説明には「アクティビティ」を使う。

## 命名の規則

- 用語の新設・改名では、日本語名と英語名を対で決める。コンポーネント名とコード識別子は英語名から導く
- GitHub側の既存用語との衝突を日英の両方で確認する。GitHub公式の用語(Draft、check、Failure/Pendingなどのステータス名)は翻訳せずそのまま使う
- 保存キーは互換のため改名しないが、UIコンポーネントの型名は用語の変更に追従させる
