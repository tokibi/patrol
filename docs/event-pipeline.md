# イベントパイプライン

GitHubから取得したデータが、macOS通知とアクティビティ履歴になるまでの内部処理を説明する。
対象読者は本リポジトリの開発者。
何を作るかは `SPEC.md`、個々の設計判断は `tasks/plan.md` の設計メモを正とし、本書は実装を横断するデータフローの解説に徹する。

## 全体像

イベントの源泉は2系統ある。
フィルタの検索クエリにマッチするPR/issueの現在状態(GraphQL)と、未読通知スレッドの一覧(REST)である。
どちらも `PollingService.tick` が取得し、1枚の `Snapshot`(sections + notifications)に合成する。

イベントは取得結果から直接は作らない。
**前回のスナップショットとの差分**としてだけ作る。
`SnapshotDiff.events(old:new:configs:)` が新旧のスナップショットを比較して `[Event]` を返し、それが3つの出力(macOS通知、アクティビティ履歴、UI表示)の共通の入力になる。

```
GraphQL search(フィルタごとのクエリ)     REST GET /notifications(未読のみ)
        │                                     │
        │ [SectionFetchResult]                │ [NotificationItem]
        │                                     │   └─ enrich: 最新コメントの充填
        ▼                                     ▼
  PollingService.tick(ホスト別に並列取得、エラー分離、前回値補完)
        │
        ▼
     Snapshot ───────────────┐
        │                    │ 前回のSnapshot(ベースライン不一致のセクションは除外)
        ▼                    ▼
      SnapshotDiff.events(old:, new:, configs:)
                  │
                  ▼ [Event]
   ┌──────────────┼─────────────────────┐
   ▼              ▼                     ▼
 Notifier      TimelineEvent.make    AppState.snapshot
 (macOS通知。   (アクティビティ履歴。    (フィード、通知タブの表示。
  トグルで絞る)  トグルと無関係に記録)    イベントを介さない)
```

`Event` は6種類ある(`SnapshotDiff.swift`)。

- **newMatch**：フィルタに新しくマッチしたPR/issue。`SectionConfig` と `WorkItem` を内包する
- **ciFailed / ciRecovered**：既知のPRのCI状態の変化
- **reviewApproved / changesRequested**：既知のPRのレビュー判定の変化
- **newNotification**：新しく未読になった通知スレッド。`NotificationItem` を内包する

前5種がPR/issue差分経由、最後の1種が通知タブ経由の情報から作られる。

## PR/issue系の取得と加工

取得は `GitHubClient.fetchSections(_:)` が行う(`GitHubClient/GitHubClient.swift`)。
全フィルタの検索クエリをエイリアス `s0..sN` と変数 `$q0..$qN` で1本のGraphQLクエリに束ね、ホストごとに毎tick 1リクエストで取る。
各エイリアスは `search(query:, type: ISSUE, first: 30)` で、ページネーションはしない(1フィルタ最大30件)。

取得フィールドは次の通り。

| 対象 | フィールド | 用途 |
|---|---|---|
| PR / issue共通 | `id` `title` `url` `number` `updatedAt` `repository.nameWithOwner` `labels(first: 10)` | 表示と差分の同定(idはGraphQLのnode ID) |
| PRのみ | `isDraft` | 表示 |
| PRのみ | `reviewDecision` | 承認 / 要修正イベントの判定 |
| PRのみ | `commits(last: 1) { statusCheckRollup { state } }` | CIイベントの判定(CI状態はPR直下ではなく最新コミットのrollupにある) |
| PRのみ | `reviewRequests(first: 10)` `latestOpinionatedReviews(first: 10)` | レビュアー表示(イベント判定には使わない) |

デコードは、PRとissueの全フィールドをoptionalで持つ共用ノード1型で受け、`__typename` で `PullRequest` / `Issue` に振り分けて `WorkItem` にする(Discussion等の未対応タイプは捨てる)。
このとき生の文字列を次のように加工する。

- **CIState**：`statusCheckRollup.state` のrawValue対応付け。rollupがない(CI未設定)場合は `.none`
- **isCIFailing**：`ciState == .failure || .error` の導出プロパティ。CIイベントの判定はこのフラグで行う
- **ReviewDecision**：rawValue対応付け。nullは `.none`
- **レビュアーの統合**：レビュー済み(`latestOpinionatedReviews`)と依頼中(`reviewRequests`)を統合する。再依頼された人は両方に現れるため「依頼中」を優先する

GraphQLの部分エラー(あるフィルタのクエリだけ不正など)は、エラーの `path` 先頭のエイリアス名で該当フィルタに対応付け、そのフィルタだけ `SectionFetchResult(items: nil, errorMessage:)` にする。
`items: nil` は「取得失敗」の印であり、後述の前回値補完の対象になる。

## 通知系の取得と加工

取得は `GitHubClient.fetchNotifications(ifModifiedSince:)` が行う(`GitHubClient/Notifications.swift`)。
`GET /notifications` は未読スレッドの一覧だけを返す。
`If-Modified-Since` に前回の `Last-Modified` を渡す条件付きリクエストで、変化がなければ304が返り、レート制限を消費しない(304のtickは前回の通知一覧を保持する)。
レスポンスの `X-Poll-Interval` はホスト別に記憶し、ユーザー設定の間隔との大きい方を次回の取得期限に使う。

スレッド1件から `NotificationItem` を作る際の加工は次の通り。

- **id**：REST thread idをそのまま使わず、`"\(hostID):\(threadID)"` に合成する(GHES併用時のホスト間id衝突の排除。差分検出はこのidで行う)
- **reason**：APIの `reason` 文字列(`mention` / `review_requested` / `assign` / `comment` / `subscribed` など)をそのまま保持する。加工はせず、ラベルやアイコンへの解釈は表示側(App層)に置く
- **webURL**：`subject.url` はAPI URLなので、末尾の数値と `subject.type` からブラウザURLを組み立てる(`PullRequest` → `.../pull/N`、`Issue` → `.../issues/N`)。導出できないtypeはリポジトリトップにフォールバックする
- **latestCommentURL**：`subject.latest_comment_url`。次のenrichの取得元

**enrich**(`PollingService.enrich`)は、取得した通知に最新コメントの詳細を充填する処理である。
`latestCommentURL` から投稿者(`commentAuthor`)、本文(`commentExcerpt`)、コメントアンカー付きURL(`commentWebURL`)を取り、通知に書き込む。
キャッシュは帰属ホスト+URLの複合キーで持ち、未取得分だけを並列取得する。取得に失敗したURLはリトライしない(その通知は詳細なしで表示される)。
コメントAPIへのリクエストは、URLが取得元ホストのHTTPSであることを検証してから送る(侵害されたホストが `latest_comment_url` に任意のURLを入れて、別ホストのトークンを流出させるのを防ぐ)。

enrichは**差分検出の前**に実行される。
そのため `newNotification` イベントに内包される `NotificationItem` にはコメント詳細が載っており、アクティビティは記録時点の投稿者と抜粋をそのままコピーできる。

## tickの進行とエラー分離

`PollingService.tick(configs:hosts:)` は毎tick、次の順で進む(`Polling/PollingService.swift`)。

1. ホスト別の取得対象を選ぶ。レート制限延期中(`deferUntil`)のホストは呼ばず、それ以外は期限が来たホストだけを取る(期限前のホストはスキップして前回値を保持する)
2. 対象ホストを並列に取得する。1ホスト = GraphQL 1本 + REST通知1本。401は該当ホストのトークンをリフレッシュして1回だけリトライする
3. 取得結果を `Snapshot` に合成する。失敗またはスキップしたホストの分は前回値で補完し、失敗中のホストは `hostIssues` として可視化する
4. 前回スナップショットと比較して `[Event]` を作る

差分の健全性は**ベースライン**(`"\(hostID):\(query)"`)で守られる。
各フィルタについて「前回スナップショットのitemsがどのホスト+クエリの取得結果か」を記録しておき、現在の定義と一致しないフィルタは比較対象から除外する。
除外されたフィルタはそのtickではイベントを出さず、変更後に初めて成功した取得結果が次回以降の比較基準になる。
これにより、クエリ変更やホスト付け替えの直後に全アイテムが「新しくマッチした」ことになる通知爆発と、取得失敗で空に落ちたスナップショットを基準にした復帰時の再通知を防いでいる。

通知の既読化(`markNotificationsRead`)はローカルの前回スナップショットから該当通知を除き、該当ホストの `Last-Modified` をリセットする。
リセットしないと、次のtickが304になって既読分が前回値補完で復活してしまう。

## 差分検出の規則

`SnapshotDiff.events(old:new:configs:)` は純関数で、判定規則は次の表に尽きる。
初回(`old == nil`)は空を返す。
発火順はフィルタ順(newMatch → CI → レビュー)、最後に通知である。

| イベント | 判定 | 補足 |
|---|---|---|
| newMatch | newのフィルタにあってoldにないid | oldに存在しないフィルタ(新規、定義変更直後)は判定しない |
| ciFailed | 同一idのPRが 非失敗 → `isCIFailing` | pending → failure も発火する(CI失敗に気づくことが目的) |
| ciRecovered | 失敗 → `ciState == .success` のみ | pending → success は発火しない |
| reviewApproved / changesRequested | `reviewDecision` が変化し、新値がその値 | 新値が `.reviewRequired` / `.none` への変化は発火しない |
| newNotification | newの通知にあってoldにないid | idはホスト+スレッド単位 |

CI / レビューのイベントは「既知のPRの変化」に限る。
newで初めて現れたPRはnewMatchだけを出す(比較する前回値がないため)。

`newNotification` の粒度は**スレッドの未読遷移**である。
通知APIが返すのは未読一覧なので、「未読でないスレッドが未読になった」ことしか検知できない。
未読のまま2つ目のコメントが付いてもidは変わらず、イベントは出ない。
既読化するとローカル一覧から消えるので、その後の新コメントで再びイベントになる。

## イベントの出力

`AppController.apply(_:)` が1tick分の `[Event]` を2つの出力に流す(`App/AppController.swift`)。
UI表示(フィード、通知タブ)はイベントを介さず、`AppState.snapshot` の置き換えで更新される。

**アクティビティ履歴**は `TimelineEvent.make(from:at:)` で変換して `TimelineStore` に永続化する(先頭追加、最大200件、キー `timeline.v1`)。
Notifierの**前段**の生イベントを記録するため、macOS通知のトグルには影響されない。
変換規則は次の通り。

| Event | TimelineEvent.Kind | 写す値 |
|---|---|---|
| newMatch / ciFailed / ciRecovered / reviewApproved / changesRequested | 同名のKind | フィルタ名とアイコン(記録時点の値)、タイトル、リポジトリ、番号、URL |
| newNotification | `.notification` | `reason`、タイトル、リポジトリ、記録時点のコメント詳細(`commentAuthor` / `commentExcerpt`)。フィルタ名と番号はnil |

`.notification` の開き先URLは `commentWebURL ?? webURL` で、両方nilの通知は記録しない(開けない行を残さないため)。
reasonのラベル(「メンション」「レビュアー登録」など)とアイコンへの解釈は表示側(`PopoverView.timelineKindLabel` / `reasonSymbol`)にある。

**macOS通知**は `Notifier.contents(for:newNotificationEnabledHostIDs:)` がトグルで絞り込んで文言化する。

| Event | 通知する条件 |
|---|---|
| newMatch | そのフィルタの `notifyOnNewMatch` |
| ciFailed / ciRecovered | そのフィルタの `notifyOnCIChange` |
| reviewApproved / changesRequested | そのフィルタの `notifyOnReviewDecision` |
| newNotification | 帰属ホストの `notifyOnNewNotification` |

PR/issue系のイベントが `SectionConfig` を内包しているのはこのためで、Notifierは追加の照合なしにトグルを参照できる。

## 2系統の重複

同じ出来事が両系統から別々のイベントになることがある。
たとえばレビュー依頼が来ると、レビュー依頼フィルタの `newMatch` と、reason `review_requested` の `newNotification` が同じtickに並び得る。
これは意図した挙動である(検索結果への出現とGitHubからの通知は別ソースの事実であり、片方だけが起きることもある)。
アクティビティ上の重複がうるさい場合の抑制は、導入時点では見送っている(`tasks/plan.md` のPhase 15設計メモを参照)。
