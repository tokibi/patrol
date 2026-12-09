# フリーズ調査

まれにCPU使用率が100%に張り付き、UIが応答しなくなることがある(スクロール中に多い)。
再現のタイミングを予測できないため、発生した瞬間のコールスタックを自動で記録する仕組みを導入している。

## 診断ツールの使い方

### 自動採取(HangWatchdog)

アプリ内のウォッチドッグ(`App/HangWatchdog.swift`)が起動時から常時有効になっており、メインスレッドへ0.5秒ごとにpingを送信する。
2秒以上応答がない場合はハングとみなし、その場で `sample(1)` を5秒間実行する(ハング1回につき1度、最短30秒間隔)。

出力先は `~/Library/Logs/Patrol/` である。

| ファイル | 内容 |
|---|---|
| `hang-<日時>.sample.txt` | 全スレッドのコールスタック(調査の主な対象) |
| `hang-<日時>.threads.txt` | スレッド別CPU使用率(`ps -M`) |
| `hang-watchdog.log` | 検知・回復・採取の記録とハング継続時間 |

### 補助: CPUスパイク監視(scripts/freeze-monitor.sh)

メインスレッドが応答したままバックグラウンドスレッドのみがCPUを使い続けるケースはウォッチドッグでは検知できないため、その場合は別ターミナルで監視スクリプトを実行しておく(`make monitor` でも起動できる)。

```sh
./scripts/freeze-monitor.sh
```

CPU使用率が閾値(デフォルト80%)を2回連続で超えた時点で、同じ形式で `cpu-spike-<日時>.sample.txt` を採取する。
閾値や間隔は環境変数(`THRESHOLD` / `SUSTAIN` / `INTERVAL` / `SAMPLE_DURATION` / `COOLDOWN`)で変更できる。

### 手動採取

フリーズを目視したタイミングで直接採取することもできる。

```sh
sample Patrol 5 -file /tmp/patrol.sample.txt
```

### レポートの読み方

`sample.txt` はスレッドごとのコールツリーで、行頭の数値がそのフレームに滞在したサンプル数(≒時間)を表す。
ハング中に採取した場合は、メインスレッド(先頭のThread、`com.apple.main-thread`)で最もサンプル数の多い経路が原因箇所になる。

- SwiftUIのレイアウトが暴走している場合は、AttributeGraph(`AG::`)やViewGraph系のフレームが大半を占める
- `threads.txt` の `%CPU` 列と突き合わせると、どのスレッドがCPUを消費していたかを確認できる

### lldbでのビュー階層ダンプ

ハング中の追加調査には `lldb` を利用できる(Debugビルドは `get-task-allow` 付きのため、`sample` と同様に `sudo` は不要)。

```sh
lldb -b -p <pid> \
  -o 'expr -l objc -O -- [[NSApplication sharedApplication] windows]' \
  -o 'detach'
```

パネルのビュー階層は `[[(id)<windowAddr> contentView] _subtreeDescription]` で取得できる。
1秒おきに2回ダンプしてdiffを取ると、フレームが振動しているかどうかを確認できる。

### 検証用フック(DEBUGビルド)

分散通知でメインスレッドを4秒間ビジーループさせ、ウォッチドッグの検知から採取までの動作を確認できる。

```sh
swift -e 'import Foundation; DistributedNotificationCenter.default().postNotificationName(Notification.Name("com.tokibi.Patrol.debug.simulateHang"), object: nil, userInfo: nil, deliverImmediately: true)'
```

## 事例: 2026-07-23のフリーズ

### 結論(原因と対処)

- **症状**：パネル上のスクロール操作中(特にスクロールバーのknobドラッグ中)にCPUが100%に張り付き、UIが応答しなくなる。バックグラウンドのポーリング再描画のみでは発生しない
- **根本原因**：macOS 26.5のSwiftUIにおける `LazyVStack` のバグ。AppKitのモーダルイベント追跡ループ(`-[NSScroller trackKnob:]` → `nextEventMatchingMask`)の内側でSwiftUIの `flushObservers` → `flushTransactions` → `LazyLayoutViewCache.updateItemPhases` が収束せず、livelockに陥っていた
- **対処**：サイドバー、フィード、アクティビティの3箇所の `LazyVStack` を通常の `VStack` へ置換した(当時の `PopoverView.swift`。現在は `SidebarView.swift` / `FeedView.swift` / `ActivityView.swift` に分割済み。項目数はどれも `VStack` で問題ない規模)
- **残した副産物**：レイアウト衛生と構成の簡潔さのため、調査過程で導入したペイン幅の整数化、診断基盤(`HangWatchdog`)、`NSStatusItem` + 浮遊パネル単独構成(`sizingOptions = []`)はそのまま維持している

### 調査と仮説検証の経緯

4回の採取とlldbダンプを経て、候補を順に絞り込んだ。

| 仮説 | 疑った根拠 | 実施した対策・検証 | 結果と判定 |
|---|---|---|---|
| 保存ペイン幅の端数による丸め不一致 | 保存されていたペイン幅がすべて端数だった(497.75 / 438.5 / 251.25。ドラッグ量を丸めずに加算・永続化していた) | ペイン幅の読み込み・ドラッグ適用と `setFrame` を整数ポイントに統一 | 整数化後も同一形状で再発したため棄却 |
| 実レイヤーのジオメトリ振動 | 毎パス、フィード列全体の再配置とScrollViewの可視領域再計算が実行されていた | ハング中にlldbで1秒おきに2回 `_subtreeDescription` をダンプ | 全ビューのフレームが完全に同一だったため、AttributeGraph内部のlivelockと判明 |
| パネル全体の `GeometryReader` + `PreferenceKey` サイズ計測 | 利用者への聞き取りで、フリーズは中央パネルでのみ発生し(`MenuBarExtra` では一度も発生していない)、直前の操作はスクロールだった。また、1回目と2回目の採取でパネル専用の `PanelContentSizeKey.reduce` がループ内に出現していた | `onGeometryChange` へ置換 | 同日にスクロールバーのドラッグ中に再発した(`PanelContentSizeKey` はサンプルに一度も出現しなかった)ため棄却 |
| `MenuBarExtra` と `NSHostingView` の `intrinsicContentSize` 計測 | `PreferenceKey` 除去後も再発し、同一コンテンツで未発生だった `MenuBarExtra` との残る差分が `NSHostingView` 手動ホスト構成(特に `sizingOptions` のintrinsic計測)だった | `MenuBarExtra`(メニューバー吸着モード)を廃止し、`NSStatusItem` + 浮遊パネル単独構成(`sizingOptions = []`)へ再構成 | 再構成後の4回目の採取で再発したため棄却 |
| `LazyVStack` の項目フェーズ更新のlivelock | 上記の仮説をすべて除外しても残る唯一の共通項であり、4回目の採取で4148サンプルすべてが `-[NSScroller trackKnob:]` → `nextEventMatchingMask` → `flushObservers` → `flushTransactions` → `LazyLayoutViewCache.updateItemPhases` に滞在していた | 3箇所の `LazyVStack` を通常の `VStack` へ置換 | 根本原因として確定・解消 |
