# フリーズ調査

まれにCPU使用率が100%に張り付き、UIが固まることがある(スクロール中に多い)。
再現のタイミングが読めないため、発生した瞬間のコールスタックを自動で残す仕組みを入れている。

## 自動採取(HangWatchdog)

アプリ内のウォッチドッグ(`App/HangWatchdog.swift`)がメインスレッドへ0.5秒ごとに
pingを送り、2秒以上応答がなければハングとみなして、その場でsample(1)を5秒間実行する。
結果は `~/Library/Logs/GHMenubar/` に残る。

- `hang-<日時>.sample.txt` — 全スレッドのコールスタック(調査の本命)
- `hang-<日時>.threads.txt` — スレッド別CPU使用率(`ps -M`)
- `hang-watchdog.log` — 検知・回復・採取の記録。ハングの継続時間もここに残る

採取はハング1回につき1度、最短30秒間隔。ウォッチドッグは起動時に常時有効になる。

## 補助: CPUスパイク監視(scripts/freeze-monitor.sh)

メインスレッドが応答したままバックグラウンドスレッドだけCPUを使い続けるケースは
ウォッチドッグでは検知できない。その場合は別ターミナルで監視スクリプトを動かしておく。

```
./scripts/freeze-monitor.sh
```

CPU使用率が閾値(デフォルト80%)を2回連続で超えた時点で、同じ形式で
`cpu-spike-<日時>.sample.txt` を採取する。閾値などは環境変数で変えられる
(`THRESHOLD` / `SUSTAIN` / `INTERVAL` / `SAMPLE_DURATION` / `COOLDOWN`)。

## 手動採取

フリーズを目視したタイミングで直接採ることもできる。

```
sample GHMenubar 5 -file /tmp/ghmenubar.sample.txt
```

## レポートの読み方

sample.txtはスレッドごとのコールツリーで、行頭の数値がそのフレームに滞在した
サンプル数(≒時間)。ハング中の採取なら、メインスレッド(先頭のThread、
`com.apple.main-thread`)で最もサンプル数の多い経路が原因箇所になる。
SwiftUIのレイアウトが暴走している場合はAttributeGraph(`AG::`)やViewGraph系の
フレームが大半を占める形になる。threads.txtの`%CPU`列と突き合わせると、
どのスレッドが回っていたかを確認できる。

## 事例: 2026-07-23のフリーズ

UI操作中(スクロール中が多い)にCPUが100%に張り付き、UIが応答しなくなる。
バックグラウンド動作中(ポーリング由来の再描画のみ)では発生しない。

ハング中の採取2回が同一の形状を示した。メインスレッドは
`GraphHost.flushTransactions()`から戻らず、LazyVStackの項目フェーズ更新
(`LazyLayoutViewCache.updateItemPhases`)がグラフのdirtyを再伝播して次の
トランザクションを生み続ける。毎パス、ワークカラム全体の再配置と
ScrollViewの可視領域再計算が走る。暴走していたグラフは中央パネルの
NSHostingView(パネル専用の`PanelContentSizeKey.reduce`がループ内に出現)。

このとき保存されていたペイン幅はすべて端数だった(497.75 / 438.5 / 251.25。
ドラッグ量を丸めずに加算・永続化していたため)ため、まず小数ピクセル境界の
丸め不一致を疑い、ペイン幅の読み込み・ドラッグ適用とパネルのsetFrameを
整数ポイントに揃えた。しかし整数化した状態でも同一形状のフリーズが再発し、
この仮説は棄却された(幅の整数化自体はレイアウト衛生として残している)。

再発時のハング中にlldbで1秒おきに2回、パネルのAppKitビュー階層
(`_subtreeDescription`)をダンプしたところ、全ビューのフレームが完全に同一
だった。つまりジオメトリの振動が実レイヤーに現れているのではなく、
AttributeGraph内部だけでLazyのフェーズ値が書き換わり続け、毎回同じ結果に
収束しながら終了しないlivelockになっている。トリガーはUI操作(採取2回とも
中央パネル表示中)だが、ループを駆動するアプリ側の状態書き換えはサンプル中に
現れない。SwiftUI(macOS 26.5)内部の問題の可能性が高く、アプリ側でできるのは
誘発条件(Lazyコンテンツの構成)を変える回避策になる。

利用者への聞き取りで、フリーズは中央パネルモードでのみ発生し、直前の操作は
一覧のスクロールだった。両モードの差分から、パネル専用ラッパー(PanelRoot)の
ツリー全体を覆うGeometryReader+PreferenceKeyのサイズ計測(採取2回とも
ループ内に出現)を第一容疑としてonGeometryChangeへ置き換えた(2026-07-23)。
しかし同日にスクロールバーのドラッグ中に同一形状で再発し(3回目、
PanelContentSizeKeyはサンプル中に出現ゼロ)、この仮説も棄却された。
残る差分はNSHostingViewを手動ホストするパネル構成そのもの
(第一候補はsizingOptionsのintrinsicContentSize計測。SwiftUI管理の
MenuBarExtraウィンドウでは同一コンテンツで一度も発生していない)。

3回目の再発を受けて、メニューバー吸着モードごとMenuBarExtraを廃止し、
NSStatusItem+浮遊パネル単独の構成へ再構成した(2026-07-23)。合わせて
パネルのNSHostingViewを `sizingOptions = []` にしてintrinsic計測の供給を
停止し、パネルサイズは保存済みペイン幅からの導出+onGeometryChange追従に
変えた。しかし再構成後の4回目のsampleで根本原因が確定した:

サンプルの主経路が `-[NSScroller trackKnob:]` → `nextEventMatchingMask`
(AppKitのモーダルイベント追跡ループ)→ 内側にSwiftUIの `flushObservers`
→ `flushTransactions` → `LazyLayoutViewCache.updateItemPhases` の連鎖。
4148サンプル全てが同一の最深フレームに滞在しており、livelockが
`flushTransactions` の内側でLazyコンテンツの実体化管理を回し続けている
ことが明確に見えた。除外済み仮説(MenuBarExtra / 端数幅 / GeometryReader
Preference / NSHostingViewのintrinsic計測)を経ても残る唯一の共通項は
LazyVStackそのもので、macOS 26.5のLazyVStackがスクローラのknobドラッグ
中に収束しないバグ、と結論した。

対処として、`PopoverView.swift` の3箇所のLazyVStackを通常のVStackへ
置換した(サイドバー・フィード・タイムライン。項目数はどれもVStackで
問題のない規模)。合わせて、失敗仮説だった端数幅の丸めと診断基盤・パネル
単独構成は残す(いずれもレイアウト衛生と回避策の準備として有用)。

ハング中の追加調査にはlldbが使える(Debugビルドはget-task-allowで、
sample同様にsudo不要):

```
lldb -b -p <pid> \
  -o 'expr -l objc -O -- [[NSApplication sharedApplication] windows]' \
  -o 'detach'
```

パネルのビュー階層は `[[(id)<windowAddr> contentView] _subtreeDescription]`
で取れる。2回ダンプしてdiffすると、振動しているフレームの有無が分かる。

## 検証用フック(DEBUGビルド)

分散通知でメインスレッドを4秒間ビジーループさせ、検知から採取までの動作を確認できる。

```
swift -e 'import Foundation; DistributedNotificationCenter.default().postNotificationName(Notification.Name("com.tokibi.GHMenubar.debug.simulateHang"), object: nil, userInfo: nil, deliverImmediately: true)'
```
