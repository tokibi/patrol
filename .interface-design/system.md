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
| `.orange` | 要修正・レート制限 | レビュワーアバターの状態リング、rateLimitedメッセージ |
| `.green` | 承認 | レビュワーアバターの状態リング(1.5px)のみ。**CI成功には使わない** |

- CI成功 = `checkmark.circle` を `.tertiary`、保留 = `circle.dotted` を `.tertiary`。**成功に緑を使わない**
- 「承認済み」はグレーのメタテキスト。要修正だけ橙
- 通知は種類アイコン(`.secondary`)で示す: mention=`at` / review_requested=`eye` / comment=`bubble.left` / assign=`person.badge.plus` / ci_activity=`gearshape` / state_change=`arrow.triangle.branch` / その他=`bell`。未読は通知列の性質上自明なので色を使わない

## Typography(基準14px・比率1.2の3段スケール。階層はウェイトと不透明度で作る)

| 段 | 用途 | 指定 |
|---|---|---|
| **主役 14** | 行タイトル | 14px / medium / primary(Draftは secondary)、`lineLimit(1)` |
| | サイドバーのセクション名・ナビ | 14px / regular(ナビは内容と対等) |
| **副 13** | コメント抜粋 | 13px / secondary(投稿者は medium) |
| | 構造見出し(セクション/列/設定/ダイアログ) | 13px / semibold / secondary、アイコン12px、シェブロン11px |
| | 空表示「なし」 | 13px / tertiary |
| **注釈 12** | メタ行・相対時刻 | 12px / secondary・tertiary、区切り `·` は quaternary |
| | 件数・チップ・+N・バナー・小操作アイコン | 12px(件数は `monospacedDigit()`) |

- 行グリフ(CI・通知種別): 14px、幅18固定。Dividerインセットは38
- レビュワーアバター20px、サイドバー幅200、通知レール幅40、コンテンツ高600

## Layout & Spacing

- ポップオーバー: **幅1024 × コンテンツ高560** 固定。**3ペイン**(サイドバー180 / アイテム一覧と通知は**等幅の可変** ≈420ずつ)、間は `Divider()`
  - サイドバー: ヘッダ「セクション」+右端に+ボタン。行はアイコン+名前+件数、ホバーで⚙/👁
  - アイテム一覧: 単一スクロールに表示ONセクションをグループ表示。見出しクリックで折りたたみ(150ms ease-out、状態は `collapsedSections` に記憶)、ドラッグで並び替え(ドロップ先はアクセント色2pxライン)
  - 上部バーは持たない。最終更新はフッタ中央(11px tertiary)、認証エラー・レート制限時のみ上部に薄いバナーが現れる
- **横インセットの規律**: 列の見出しテキストは列端から**14px**、行コンテナは6px+行padding。全列で揃える
- セクション見出し(一覧): シェブロン9px+アイコン10px+名前11px semibold+件数+警告。padding: 横8(スクロール6と合わせ14)・上14・下6
- 行: padding 横10・縦9、hover時 `Color.primary.opacity(0.06)` の**角丸6px**(サイドバー行と統一)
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
- **MenuBarLabel** — 複数アイコンは `ImageRenderer` で1枚のテンプレート画像に焼く(13px medium・高さ18pt)(`isTemplate = true` + `.fixedSize()` 必須。直接HStackを渡すと最初のアイコンしか描画されない)

## macOS固有の注意(ハマりどころ)

- `MenuBarExtra(.window)` はコンテンツの理想サイズでウィンドウを決める。**ScrollViewは固定高さ必須**(maxHeightだけだと高さ0に潰れる)
- LSUIElementアプリはウィンドウを開く前に `NSApp.activate(ignoringOtherApps: true)` しないと背面に開く
- sticky header(`pinnedViews`)は背景がポップオーバーの色と合わず視覚事故になる。固定ゾーン方式を使う
- 通知reasonは日本語化テーブル(`PopoverView.localizedReason`)を通す
