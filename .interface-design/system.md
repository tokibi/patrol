# gh-menubar Design System

macOSメニューバー常駐のGitHub監視ツール。開発の合間に一瞥して「自分が行動すべきものがあるか」を判断するためのトリアージ盤面。

## Direction & Feel

- **「色は行動が必要なものにだけ灯る」** — これが本プロダクトのシグネチャ。開いた瞬間、彩度のあるピクセルを探せば自分のやることが見つかる
- macOSネイティブの静けさ。SF Pro(システムフォント)、システムセマンティックカラー、控えめな構造
- 密度は**ゆとり寄り**(ユーザー要望で当初のタイトから変更)。タイトルは1行に揃え、行の区切りは余白ではなくインセットDividerで示す

## Color Rules

彩色は以下のみ。それ以外はすべて `primary` / `secondary` / `tertiary` / `quaternary` のグレー階層:

| 色 | 意味 | 使用箇所 |
|---|---|---|
| `.red` | CI失敗・認証エラー | 失敗CIグリフ `xmark.circle.fill`、列ヘッダ警告 `exclamationmark.triangle.fill`、authErrorメッセージ |
| `.orange` | 要修正・レート制限 | 「要修正」メタタグ、rateLimitedメッセージ |

- CI成功 = `checkmark.circle` を `.tertiary`、保留 = `circle.dotted` を `.tertiary`。**成功に緑を使わない**
- 「承認済み」はグレーのメタテキスト。要修正だけ橙
- 通知は種類アイコン(`.secondary`)で示す: mention=`at` / review_requested=`eye` / comment=`bubble.left` / assign=`person.badge.plus` / ci_activity=`gearshape` / state_change=`arrow.triangle.branch` / その他=`bell`。未読は通知列の性質上自明なので色を使わない

## Typography(階層はウェイトと不透明度で作る)

| 用途 | 指定 |
|---|---|
| 行タイトル | 13px / medium / primary(Draftは secondary)、`lineLimit(1)`(行高を揃える) |
| メタ行 | 11px / regular / secondary、区切り `·` は quaternary、`lineLimit(1)` + `truncationMode(.middle)` |
| 相対時刻 | 11px / regular / tertiary、`.relative(presentation: .named)` |
| 列ヘッダ | 11px / semibold / secondary + 件数 11px / medium / tertiary / `monospacedDigit()` |
| ステータス行(topBar) | 11px / secondary |

## Layout & Spacing

- ポップオーバー: **幅920 × コンテンツ高560** 固定。**2列構成**、列間は `Divider()`
  - 左列(可変幅 ≈580): **単一スクロール**にユーザー定義セクションを設定順にグループ表示
  - 右列(**340固定**): 通知(固定ヘッダゾーン、padding: 横18・上14・下8)
- セクション見出し(左列): シェブロン+アイコン+名前+件数+警告。クリックで折りたたみ(状態は `collapsedSections` に記憶)、**ドラッグで並び替え**(`.draggable`/`.dropDestination`、ドロップ先はアクセント色の2pxライン)。padding: 横8・上14・下6
- 行: padding 横10・縦9、hover時 `Color.primary.opacity(0.06)` の角丸7px
- **行区切りはインセットDivider**(`.padding(.leading, 34)` でテキスト先頭に揃える)。行間スペースは0
- グリフ列: 幅14固定(アイコン12px)、テキストとの間隔10。空セクションは「なし」12px / tertiary

## Depth Strategy

**不透明背景 + Dividerのみ**。影・マテリアル・色違いサーフェスは使わない。

- ルートに `.background(Color(nsColor: .windowBackgroundColor))`(壁紙の透過を殺す。ユーザー要望)
- 区切りはすべて標準 `Divider()`。ボーダーの自作はしない

## Component Patterns

- **ItemRow** — hover状態を持つ行ボタン。クリックで `NSWorkspace.shared.open(url)`。`contentShape(RoundedRectangle(cornerRadius: 6))` でヒット領域を確保
- **zone(title:count:showWarning:)** — 固定ヘッダ+ScrollViewの列ゾーン。件数・警告はここに集約
- **reasonSymbol / localizedReason** — 通知reasonのアイコン・日本語化テーブル(両方併記する)
- **metaLine([Text])** — `·` 区切りでText連結。要修正のみ橙
- **MenuBarLabel** — 複数アイコンは `ImageRenderer` で1枚のテンプレート画像に焼く(`isTemplate = true` + `.fixedSize()` 必須。直接HStackを渡すと最初のアイコンしか描画されない)

## macOS固有の注意(ハマりどころ)

- `MenuBarExtra(.window)` はコンテンツの理想サイズでウィンドウを決める。**ScrollViewは固定高さ必須**(maxHeightだけだと高さ0に潰れる)
- LSUIElementアプリはウィンドウを開く前に `NSApp.activate(ignoringOtherApps: true)` しないと背面に開く
- sticky header(`pinnedViews`)は背景がポップオーバーの色と合わず視覚事故になる。固定ゾーン方式を使う
- 通知reasonは日本語化テーブル(`PopoverView.localizedReason`)を通す
