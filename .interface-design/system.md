# gh-menubar Design System

macOSメニューバー常駐のGitHub監視ツール。開発の合間に一瞥して「自分が行動すべきものがあるか」を判断するためのトリアージ盤面。

## Direction & Feel

- **「色は行動が必要なものにだけ灯る」** — これが本プロダクトのシグネチャ。開いた瞬間、彩度のあるピクセルを探せば自分のやることが見つかる。色は表示で終わらせず**行動への入口**にする(列ヘッダの警告三角はクリックでCI失敗中の先頭PRへジャンプ)
- macOSネイティブの静けさ。SF Pro(システムフォント)、システムセマンティックカラー、控えめな構造
- 密度は**ゆとり寄り**(ユーザー要望で当初のタイトから変更)。行タイトルは**2行まで**(日本語は文末に要点が来るため1行だと肝心な部分が切れる)、行の区切りは余白ではなくインセットDividerで示す
- **操作アイコンはホバーで現れる** — サイドバー行(⚙/👁)・通知行(既読・開く)とも常時表示しない。通知行は**右上へのオーバーレイ**で出す(場所を予約するとアイコン分の空白が常時残るため)。下敷きは行のhover背景と同じ合成色(windowBackground + primary 6%)・角丸7(=ボタン角丸5+padding2の同心円則)で、重なった文字を隠す
- UI文言は日本語ハードコード。相対時刻などロケール依存文字列もルートの `.environment(\.locale, ja_JP)` で日本語に固定する(「レビュー依頼 · last month」のような混在を禁止)

## Color Rules

彩色は以下のみ。それ以外はすべて `primary` / `secondary` / `tertiary` / `quaternary` のグレー階層:

| 色 | 意味 | 使用箇所 |
|---|---|---|
| `.red` | CI失敗・認証エラー | 失敗CIグリフ `xmark.circle.fill`、列ヘッダ警告 `exclamationmark.triangle.fill`(クリックで該当PRへ)、authErrorメッセージ |
| `.red`(バッジ) | 未読通知 | 通知レールのベルバッジ。**通知ペインを閉じているときのみ**(開いていれば内容が見えており重複警告になる) |
| `.orange` | 要修正・レート制限 | レビュワーアバターの状態リング、rateLimitedメッセージ |
| `.green` | 承認 | レビュワーアバターの状態リング(1.5px)のみ。**CI成功には使わない** |

- CI成功 = `checkmark.circle` を `.tertiary`、保留 = `circle.dotted` を `.tertiary`。**成功に緑を使わない**
- 「承認済み」はグレーのメタテキスト。要修正だけ橙
- **ホスト障害(VPN外のGHES到達不能・ホスト別の認証切れ)は灯さない** — アプリ内で行動できない継続状態のため。サイドバーのホスト見出しに `· 接続エラー` のグレー注記(常設)、セクション内の注記は `.tertiary` 12px・アイコンなし(leading 38で行テキストに揃える)。上部バナーには出さない(見出し注記と重複するため)。**クエリ不正だけは赤テキスト**(ユーザーが直すもの)。赤三角アイコンはCIジャンプ専用なのでエラー表示に流用しない
- 通知は種類アイコン(`.secondary`)で示す: mention=`at` / review_requested=`eye` / comment=`bubble.left` / assign=`person.badge.plus` / ci_activity=`gearshape` / state_change=`arrow.triangle.branch` / その他=`bell`。未読は通知列の性質上自明なので色を使わない

## Iconography(意味の衝突を避ける)

- **checkmark系はCI成功専用**(`checkmark.circle` tertiary)。他の意味に流用しない
- **既読操作は `envelope.open`**(行の既読・全既読とも同じシンボル=同じ意味)
- 開く=`arrow.up.right`、編集=`gearshape`、表示切り替え=`eye`/`eye.slash`

## Typography(基準14px・比率1.2の3段スケール。階層はウェイトと不透明度で作る)

| 段 | 用途 | 指定 |
|---|---|---|
| **主役 14** | 行タイトル | 14px / medium / primary(Draftは secondary)、`lineLimit(2)` |
| | サイドバーのセクション名・ナビ | 14px / regular(ナビは内容と対等)、`lineLimit(1)` + `.help(名前)` で全文提示 |
| **副 13** | コメント抜粋 | 13px / secondary(投稿者は medium) |
| | 構造見出し(セクション/列/設定/ダイアログ) | 13px / semibold / secondary、アイコン12px、シェブロン11px |
| | 空表示「なし」 | 13px / tertiary(通知列のみ。行テキスト開始位置 leading 38 に揃える) |
| **注釈 12** | メタ行・相対時刻 | 12px / secondary・tertiary、区切り `·` は quaternary |
| | 件数・チップ・+N・バナー・小操作アイコン | 12px(件数は `monospacedDigit()`) |

- 行グリフ(CI・通知種別): 14px、幅18固定。Dividerインセットは38
- レビュワーアバター20px、サイドバー幅200(デフォルト)、通知レール幅40、コンテンツ高600

## Layout & Spacing

- ポップオーバー: **3ペイン**(デフォルト: サイドバー200 / アイテム一覧390 / 通知390)+右端に通知レール40、間は `Divider()`、コンテンツ高600
  - **各ペインが自分の幅を持ち、ウィンドウ幅は合計から導出**する。通知列のトグルはウィンドウ幅の増減として現れ、他ペインを圧迫しない(残り幅方式にすると、通知列を閉じて調整した一覧が再表示で潰れる)
  - **幅はドラッグでリサイズ可**: ペイン境界は `ResizableDivider`(1px見た目のまま±5pxの不可視ハンドル)で**隣接2ペイン間の転送**(ウィンドウ幅不変)、ウィンドウ左右端の8pxハンドルは**一覧のみ増減**。クランプ: サイドバー160〜400 / 一覧300以上 / 通知260〜700 / 導出合計の上限1680。確定時にUserDefaultsへ保存(`sidebarWidth` / `workColumnWidth` / `notificationColumnWidth`)
  - カーソルは**NSTrackingAreaで管理**し、ハンドル上のマウス移動のたびに設定し直す(SwiftUIのonHover + push/popは再描画で矢印に戻り、cursor rectはSwiftUIホスティング下で機能しない)。移動量は**スクリーン座標**で取る(ウィンドウ幅変更中はウィンドウ座標系がずれる)
  - サイドバー: ヘッダ「セクション」+右端に+ボタン。行はアイコン+名前+件数、**クリックで一覧の該当セクションへジャンプ**(非表示セクションは表示に切り替えてから。折りたたみは展開)、ホバーで⚙/👁
  - **ホスト2つ以上のときはホスト別グループ表示**: サイドバーにホスト見出し(11px medium tertiary、leading 8=列端から14、初回上4/以降上12・下3)。障害中は `hostname · 接続エラー` のグレー注記。一覧ペインも同じホスト順(`hostGroups` → `orderedConfigs`)。**並び替えは同一ホスト内に制限**(またぐドロップはno-op)。**セクションを持たないホストは出さない**(サイドバーはセクションの一覧)。セクションが1ホストに集中している場合も見出しなし(ホスト1つと同様、従来と同じ見た目)
  - アイテム一覧: 単一スクロールに表示ONセクションをグループ表示。見出しクリックで折りたたみ(150ms ease-out、状態は `collapsedSections` に記憶)、ドラッグで並び替え(ドロップ先はアクセント色2pxライン)。ジャンプは `ScrollViewReader` + `jumpTargetID`(セクション=uuidString、行=WorkItem.id。レイアウト前スクロールを避けるため1tick遅らせる)
  - **空セクション(0件)は見出しのみ**。「なし」行は出さない(見出しの件数0で十分。空セクションが一等地を占有しない)
  - 上部バーは持たない。認証エラー・レート制限・ネットワーク断時のみ上部に薄いバナーが現れる(オフラインはグレー、認証=赤、レート制限=橙)。ホスト単位の障害はバナーではなくサイドバーのホスト見出しに出す
- **横インセットの規律**: 列の見出しテキストは列端から**14px**、行コンテナは6px+行padding。全列で揃える
- セクション見出し(一覧): シェブロン11px(**幅18固定=行グリフ列と中心を縦に揃える**)+アイコン12px+名前13px semibold+件数+警告(クリック可能なButton)。padding: 横10(行と同じ)・上14・下6。見出し行自体は `onTapGesture` で折りたたみ(内側の警告Buttonが優先される)
- 行: padding 横10・縦10、hover時 `Color.primary.opacity(0.06)` の**角丸6px**(サイドバー行と統一)
- **行区切りはインセットDivider**(`.padding(.leading, 38)` でテキスト先頭に揃える)。行間スペースは0
- グリフ列: 幅18固定(アイコン14px)、テキストとの間隔10

## Depth Strategy

**不透明背景 + Dividerのみ**。影・マテリアル・色違いサーフェスは使わない。

- ルートに `.background(Color(nsColor: .windowBackgroundColor))`(壁紙の透過を殺す。ユーザー要望)
- 区切りはすべて標準 `Divider()`。ボーダーの自作はしない
- アバターの重なり縁取りは `windowBackgroundColor` 3px。**行ホバー中は `primary.opacity(0.06)` のstrokeを重ねて**行背景の合成色と一致させる(白い輪の浮きを防ぐ)

## Component Patterns

- **ItemRow / HoverRow** — hover状態を持つ行。contentクロージャに `isHovering: Bool` を渡す(ホバー時のみの操作表示・アバター縁取り補正に使う)。クリックで `NSWorkspace.shared.open(url)` / 展開トグル。内側のButtonが優先される
- **zone(title:symbolName:countText:accessory:content:)** — 固定ヘッダ+ScrollViewの列ゾーン。件数は文字列(キャップ表記のため)、右端はaccessoryビルダー
- **cappedCountText** — 通知APIはページングなし(1ページ=最大50件)のため、**50件は「50+」と表示**(ヘッダ件数・レールバッジ共通)
- **markAllReadAccessory** — 全既読は取り消せない操作なので**2段階クリック**。1クリック目で「N件を既読にする」カプセルボタンに変わり、4秒で自動キャンセル
- **reasonSymbol / localizedReason** — 通知reasonのアイコン・日本語化テーブル(両方併記する)
- **metaLine([Text])** — `·` 区切りでText連結
- **MenuBarLabel** — 複数アイコンは `ImageRenderer` で1枚のテンプレート画像に焼く(13px medium・高さ18pt)(`isTemplate = true` + `.fixedSize()` 必須。直接HStackを渡すと最初のアイコンしか描画されない)

- **設定画面(GeneralSettingsView)** — grouped Form。APIホストは**1つのSection**にまとめ(完全分離はカテゴリのまとまりを失う。ユーザーフィードバック)、ホストごとの区切りは**サブ見出し行(ホスト名 13px/semibold/primary。デフォルト表記はcaption/tertiary、削除はborderless trash 12px)+設定行の secondary + `.padding(.leading, 16)` インデント**の階層で示す(ウェイトと色の2軸)。設定行はラベル左・コントロール右のネイティブ配置。**ホスト追加は「+ ホストを追加」ボタン→クリックで入力欄(自動フォーカス)+追加/キャンセルに切り替わる**(入力欄の常設は追加ボタンとの関係に気づきにくい。ユーザーフィードバック)。**フォーム全体は `.frame(maxWidth: 560)` + `.frame(maxWidth: .infinity)` で中央寄せ**(広いウィンドウでラベルとコントロールが離れて間延びするのを防ぐ)

## macOS固有の注意(ハマりどころ)

- `MenuBarExtra(.window)` はコンテンツの理想サイズでウィンドウを決める。**ScrollViewは固定高さ必須**(maxHeightだけだと高さ0に潰れる)
- LSUIElementアプリはウィンドウを開く前に `NSApp.activate(ignoringOtherApps: true)` しないと背面に開く
- sticky header(`pinnedViews`)は背景がポップオーバーの色と合わず視覚事故になる。固定ゾーン方式を使う
- 通知reasonは日本語化テーブル(`PopoverView.localizedReason`)を通す
