# Patrol Design System

macOSメニューバー常駐のGitHub監視ツール。開発の合間に一瞥して「自分が行動すべきものがあるか」を判断するためのトリアージ盤面。

具体値の正は `src/ui/shared/ui/theme.css` であり、本書ではトークン名で参照する。

## Direction & Feel

- **「色は行動が必要なものにだけ灯る」** — これが本プロダクトのシグネチャ。開いた瞬間、彩度のあるピクセルを探せば自分のやることが見つかる。色は表示で終わらせず**行動への入口**にする(クエリ見出しの`×N`カウンタはクリックでCI失敗中の先頭PRへジャンプ)
- macOSネイティブの静けさ。SF Pro(システムフォント)、システムセマンティックカラー、控えめな構造
- 密度は**ゆとり寄り**(ユーザー要望で当初のタイトから変更)。行タイトルは**2行まで**(日本語は文末に要点が来るため1行だと肝心な部分が切れる)。行の区切りは、フィードは余白+行頭グリフとタイトルのリズム(横線はグループ境界に専有させる)、アクティビティはインセットDivider
- **操作アイコンはホバーで現れる** — サイドバー行(⚙/👁)・チャンネル行(+)とも常時表示しない
- UI文言は日本語でハードコードし、相対時刻などロケール依存の文字列も、ルートの `.environment(\.locale, ja_JP)` で日本語に固定する(「レビュー依頼 · last month」のような混在を禁止)

## Color Rules

彩色は以下のみで、それ以外はすべてグレー階層(テキスト・グリフは `Color.textPrimary` / `textSecondary` / `textTertiary` / `textQuaternary` の4段。SwiftUIの `.secondary` / `.tertiary` / `.quaternary`(HierarchicalShapeStyle)はテキストには使わない — システム定義の不透明度で個別に微調整できないため。**構造用の階層**は `Divider()` / `.fill(.quaternary)`(レール・アバター placeholder)のまま):

| 色 | 意味 | 使用箇所 |
|---|---|---|
| `Color.critical` | CI失敗・認証エラー | 失敗CIグリフ `xmark.circle.fill`、クエリ見出しの`×N`カウンタ(クリックで該当PRへ)、authErrorメッセージ |
| `Color.caution` | 要修正・レート制限 | レビュワーアバターの状態リング、rateLimitedメッセージ |
| `Color.positive` | 承認・CI成功(詳細のみ) | レビュワーアバターの状態リング(`Metrics.reviewerRing`)、**展開したcheck一覧のsuccessグリフ**。集約側(行頭CIグリフ・サマリ)には使わない |

- CI成功 = `checkmark.circle` を `.textSecondary`、保留 = `circle.dotted` を `.textSecondary`、CI未実行(rollup無し) = `circle` を `.tertiary`(未実行は集約が「まだ無い」状態のため、保留より一段沈める。空白にするとグリフ列が欠けて行頭の縦揃いが崩れる — 2026-07-31)。issue行グリフはPR成功と同じtextSecondary。**集約側は成功に緑を使わない**(一覧を開く前の盤面では「色=要行動」を守る)
- 個別check(rollupの内訳、展開一覧): 失敗=`xmark.circle.fill` `Color.critical`、**成功=`checkmark.circle` `Color.positive`**(ユーザーが意図して開く詳細ビューのため、状態色を灯す)、実行中=`circle.dotted`・スキップ=`minus.circle`・キャンセル=`stop.circle` はtertiary
- **赤いビーコンは行動対象1つにつき1つ**: 失敗PRの赤は行頭のCIグリフが所有し、checkサマリチップは失敗数も形(`xmark`)+グレーで伝える。赤の物語は「行頭グリフ(この行に問題)→展開→失敗check行の赤(どれか)」の2段で完結させる
- 「承認済み」はグレーのメタテキストで、要修正のみ `Color.caution`
- **ホスト障害(VPN外のGHES到達不能・ホスト別の認証切れ)は灯さない** — アプリ内で行動できない継続状態のため。クエリ行に控えめな警告アイコン(`exclamationmark.triangle`、10pt、tertiary)を表示し、ホバーで注記を示す(サイドバー最上位はチャンネルのみで、ホスト別の見出しは持たない)。行の警告と重複するため、上部バナーには表示しない。**クエリ不正のみ赤テキスト**(`Color.critical`。ユーザーが修正するもの)。CI失敗への赤いジャンプ入口はクエリ見出し末尾の`×N`カウンタが持つ(`Font.annotationStrong`、赤。件数と同じ厚みで並べ、11 と ×3 が「対」として読める)
- アクティビティのイベント種別はグリフの形で伝える(コメント=`bubble.left` textSecondary。PR/issue行のグレー階層と揃える)。旧・通知由来の行のreason別アイコン(mention=`at` 等)は履歴表示専用のレガシー

## Iconography(意味の衝突を避ける)

- **checkmark系はCI成功専用**(`checkmark.circle` tertiary)とし、他の意味には流用しない
- 開く=`arrow.up.right`、編集=`gearshape`、表示切り替え=`eye`/`eye.slash`、クエリ追加=`plus`(チャンネル行ホバー)
- checkの状態: スキップ=`minus.circle`、キャンセル=`stop.circle`(いずれもtertiary。成功・失敗・実行中はCIグリフと同形を12ptで)。スキップに斜線(`slash.circle`)を使わない — 小サイズのグレーでは成功のチェック(同じ斜め軸)と見分けがつかない。一方、横棒は軸が直交するため紛れない

## Typography(`TypeScale.lead` → `TypeScale.support` → `TypeScale.annotation` の3段。基準14・比率1.2。階層はウェイトと不透明度で作る)

| 段 | 用途 | 指定 |
|---|---|---|
| **title(15)** | 行タイトル(PR/issue・アクティビティ)。主役だけleadの半歩上(行間Divider廃止後、行の区切りをタイトルのリズムが担うため。2026-07-31) | `Font.rowTitle`(15/medium)、`textPrimary`(Draftは`textSecondary`)、`lineLimit(2)` |
| | サイドバー見出し「クエリ」・クエリ行の名前・ナビ「設定」 | `Font.sidebarItem`(ナビは内容と対等のためregular)、`lineLimit(1)` + `.help(名前)` で全文提示 |
| | チャンネルバーの選択中チャンネル名 | `Font.channelTitle`、primary(配下の構造見出しの一段上) |
| **support(13)** | クエリ見出し(フィード) | `Font.heading`、**primary**(行タイトル14 medium primaryの縞の中で境界として立たせる。textSecondaryではスクロール中に埋没する — ユーザー指摘) |
| | 役割見出し(アクティビティ見出し・設定見出し・ダイアログ見出し) | `Font.heading`、textSecondary |
| | check名 | `Font.supportText`、textSecondary |
| | 空表示「なし」 | `Font.supportText`、tertiary(アクティビティ列。行テキスト開始位置 `Metrics.textRail` に揃える) |
| | サイドバーのチャンネル行名 | `TypeScale.support` の生サイズ(状態でウェイトを切り替えるためFontトークン化していない。選択時semibold/primary、非選択時medium/textSecondary) |
| **annotation(12)** | メタ行・相対時刻・エラーメッセージ・バナー・コメント抜粋 | `Font.annotation`、textSecondary・tertiary(コメント抜粋はtertiary。投稿者名を特に強調しない)、区切り `·` は quaternary |
| | 件数・チップ・+N・イベント種別ラベル | `Font.annotationStrong`(件数は `monospacedDigit()`) |
| | check一覧の状態見出し | `Font.annotationHeading`(check名の一段下) |

- 開閉シェブロンのランプ(11→10→9): クエリ見出し `Font.sectionChevron` → チャンネル行 `Font.channelChevron` → checkサマリ `Font.summaryChevron`(現在は未使用 — checkサマリの開閉はPR行のホバー時グリフ切り替えに移行。定数は他所参照用に残置)
- 行グリフ(CI・イベント種別): `Font.rowGlyph`、幅 `Metrics.glyphColumnWidth` 固定。Dividerインセットは `Metrics.textRail`
- レビュワーアバター `Metrics.avatarSize`、サイドバー幅 `Metrics.sidebarDefaultWidth`(デフォルト)、コンテンツ高 `Metrics.contentHeight`

## Layout & Spacing

- パネル: **3ペイン**(デフォルト: サイドバー`Metrics.sidebarDefaultWidth` / フィード`Metrics.feedDefaultWidth` / アクティビティ`Metrics.activityDefaultWidth`)、間は `Divider()`、コンテンツ高`Metrics.contentHeight`
  - **各ペインが自分の幅を持ち、ウィンドウ幅は合計から導出**する。右ペインのトグルはウィンドウ幅の増減として現れ、他ペインを圧迫しない(残り幅方式にすると、右ペインを閉じて調整した一覧が再表示で潰れる)
  - **幅はドラッグでリサイズ可**: ペイン境界は `ResizableDivider`(1px見た目のまま±5pxの不可視ハンドル)で**隣接2ペイン間の転送**(ウィンドウ幅不変)、ウィンドウ左右端の`Metrics.edgeHandleWidth`ハンドルは**一覧のみ増減**。クランプ: サイドバー`Metrics.sidebarWidthRange` / 一覧`Metrics.feedMinWidth`以上 / アクティビティ`Metrics.activityWidthRange` / 導出合計の上限`Metrics.maxPanelWidth`。確定時にUserDefaultsへ保存(`sidebarWidth` / `workColumnWidth` / `rightPaneWidth`。キーは旧称のまま)
  - カーソルは**NSTrackingAreaで管理**し、ハンドル上のマウス移動のたびに設定し直す(SwiftUIのonHover + push/popは再描画で矢印に戻り、cursor rectはSwiftUIホスティング下で機能しない)。移動量は**スクリーン座標**で取る(ウィンドウ幅変更中はウィンドウ座標系がずれる)
  - サイドバー: ヘッダ「クエリ」(高さ`Metrics.barHeight`=チャンネルバーと揃える)+ **チャンネルのツリー** + 配下のクエリ行:
    - **チャンネル行**: 開閉シェブロン(`Font.channelChevron`、幅14。クリックで開閉、状態は記憶)+アイコン(`Font.inlineIcon`)+名前(`TypeScale.support`)。**行クリックで選択、フィード・アクティビティをそのチャンネルに絞り込む**。ホバーで右端に「+」(そのチャンネルにクエリ追加。行高に収まるグリフのみ=ガタつき防止)。選択状態は起動間で保持、メニューバーの各チャンネルセグメントのクリックで上書き
    - **ツリーレール**: 展開中はシェブロン中心(x=15)から垂直レールを下ろし配下を束ねる。子テキストは28(レールとの間隔12)
    - **選択の表現は面ではなく線と文字、明暗は行単位ではなくグループ単位**(配下クエリも一緒に沈む/浮く):
      選択中=シェブロン・アイコン・名前primary(名前semibold)+配下クエリ名primary、レールtextSecondary・`Metrics.railWidthSelected` /
      非選択=シェブロン・アイコン・名前textSecondary(名前medium)+配下クエリ名textSecondary、レールquaternary・`Metrics.railWidth`。
      レールは太さが変わっても中心x=15を維持する(overlayのため文字位置に影響しない)。行背景はホバー(`Color.rowHoverFill`)のみ。
      表示OFFのクエリ名はtertiary(グループの明暗より優先)
    - **クエリ行**: 名前+件数(0の場合は非表示)。**クリックはフィード列の該当グループへのスクロール**(選択外チャンネルのクエリは先に選択を切り替える)。ホバーで⚙(設定)/👁(表示ON/OFF)
    - **ドラッグ並び替え**: チャンネル内は順序変更、チャンネル間をまたぐドロップで所属チャンネルが付け替わる。挿入位置は対象行の上半分=前・下半分=後ろ、チャンネル見出しへのドロップ=そのチャンネルの先頭。ドロップ先はアクセント色2pxライン(角丸`Radius.indicator`)
    - **チャンネルが1個の場合も常にチャンネル列を表示する**(構造の一貫性優先)
  - アクティビティ: 発生日で連続する範囲をまとめて**日付見出し**(今日 / 昨日 / 直近6日は曜日 / それ以前はM月D日、年をまたぐ場合は年も表示する)を掲げる。見出しはフィードのクエリ見出しと同じ文法(`Font.heading`+textPrimary+右端までの罫線)で、シェブロン・折りたたみは持たない(履歴は流し読み前提)
  - **列固定ヘッダ**(2026-08-03: 以前は外周chrome上の共有バーだった。ChannelBar→列別固定ヘッダへ): カード内の各列上端に高さ`Metrics.barHeight`の固定ヘッダを敷く。
    - **Feed列: `ChannelNameHeader`** — 選択中チャンネルのアイコン(`Font.barIcon`)+名前(`Font.channelTitle`、primary)+「Nクエリ · M件」のサマリ(`Font.annotation`、textTertiary。itemCountはmenubar badgeと同じユニーク算法)。activity非表示時は右端に開閉トグル
    - **Activity列: `ActivityView.header`** — 「アクティビティ」(`Font.heading`、textSecondary)+ hover時の全消去アクセサリ + 開閉トグル
    - トグルはactivity表示中はActivity側、非表示時はFeed側に表示されるため、どちらの状態でも必ず1箇所に存在する
  - ホスト情報はクエリ行の補助情報として扱う(取得元ホストの障害は該当クエリ行に控えめな警告アイコン、ホバーで注記)。**サイドバー最上位はチャンネル**であり、ホスト別のグルーピング見出しは持たない
  - フィード: 単一スクロールにクエリをグループ表示。グループの始まりは**見出しの罫線**が示す(下記)。見出しクリックで折りたたみ=見出し+罫線のみが残る(`Motion.standard`、状態は `collapsedSections` に記憶。保存キーは旧称「セクション」のまま)。ジャンプは `ScrollViewReader` + `jumpTargetID`(クエリ見出し=uuidString、行=WorkItem.id。レイアウト前スクロールを避けるため1tick遅らせる)。並び替えはこの列では行わない(サイドバーのドラッグに一本化)
  - **空クエリ(0件)は見出しのみ**。「なし」行は表示しない(見出しの件数0で十分。空クエリが一等地を占有しない)
  - 上部バーは持たず、認証エラー・レート制限・ネットワーク断時のみ上部に薄いバナーが現れる(オフラインはグレー、認証=`Color.critical`、レート制限=`Color.caution`)。ホスト単位の障害はバナーではなくサイドバーのクエリ行に表示する
- **横インセットの規律**: 列の見出しテキストは列端から `Metrics.headerInset`、行コンテナは `Metrics.listInset`+行padding(`Metrics.rowPadding`)とし、全列で揃える
- **グループ境界は見出しの罫線で示す**: 見出し(シェブロン+名前+件数+警告)の後ろから行コンテナ右端まで1pxの罫線(`.separator`)を伸ばす。**フィード内の線はこれのみ** — 行間のDividerは廃止し、「線=グループ境界」を一対一にする(行区切りの線が混在すると、スクロール中に境界の線が行の線に紛れる)。アイテムの区切りは**余白と、行頭グリフ(textSecondary)・タイトル(15px)のリズム**が担う(行左端の縦レール切片も試作したが不要と判断し、代わりにグリフと文字を半歩立てた)。**境界の試行錯誤**(2026-07-31): ①グループ間フル幅Divider+余白拡大 ②見出しのprimary昇格(単体) ③チャンネルバーへの現在クエリ追従表示 ④沈んだカンバス+白カード(隣接列からフィードだけ浮く) ⑤ヘアライン枠(線が多すぎる) ⑥見出しの帯 ⑦ツリーレール+字下げ — いずれもユーザー体感で却下。本案はユーザー発案で、境界装置を追加するのではなく**競合する線を引き算**した点が①との違い
- クエリ見出し(フィード): シェブロン`Font.sectionChevron`(幅`Metrics.glyphColumnWidth`固定=行グリフ列と中心を縦に揃える)+名前`Font.heading`(primary)+件数(`Font.annotationStrong`)+**CI失敗カウンタ**(失敗が1件以上ある場合、`xmark` + 件数を`Font.annotationStrong`赤で。クリック可能なButtonで先頭失敗PRへジャンプ。件数(11)と対の形で並ぶため、視覚的に「11のうち3が失敗」と読める)。クエリ自体はアイコンを持たない(アイコンを持つのはチャンネルのみ)。名前・件数・警告の後ろから右端まで罫線を伸ばす(前項)。padding: 横`Metrics.rowPadding`・上14・下4。見出し行自体は `onTapGesture` で折りたたみ(内側の警告Buttonが優先される)
- 行: padding `Metrics.rowPadding`(横縦とも)、hover時 `Color.rowHoverFill` の角丸`Radius.row`(サイドバー行と統一)
- **行内の要素はタイトル行の高さを押し広げない**: アバター列はレイアウト高をタイトル1行(18px)に固定(はみ出しは上下の余白へ)、checkサマリのホバー面padding(縦3)は負のpaddingで相殺。どちらも放置するとラベル無し行でタイトルとメタの間が空き、行のまとまりが崩れる(2026-07-31ユーザー指摘)
- **行区切り**: フィード・アクティビティとも**線なし**。余白と行頭グリフ(textSecondary)・タイトル(15px)のリズムで区切る。フィードは横線をグループ境界の罫線に専有させる文法、アクティビティは単一ストリームのため、もとから境界を必要としない(2026-07-31: PR/issueの調整と揃えるためインセットDividerを廃止)。行間スペースは0
- グリフ列: 幅`Metrics.glyphColumnWidth`固定(アイコンは`Font.rowGlyph`)、テキストとの間隔`Metrics.glyphTextGap`

## Depth Strategy

**外周chrome + 内側カード**の2面構成。影・マテリアルは使わず、色の1段差のみで面を分ける(2026-08-03:
以前の「不透明背景+Dividerのみ、列やグループを面で囲わない」から方針転換。ChannelBarをカードの外へ
出したことで、カードの意味が「フィード+アクティビティ=このチャンネルの中身」に絞られる点が、
以前却下した「沈んだカンバス+白カード(境界の試行錯誤④)」との違い)。

- 外周(root) = `Color.chromeBackground`(NSColor.underPageBackgroundColor。窓・サイドバー・
  ChannelBar帯・カード外側の余白すべて)。**サイドバーは外周に直に乗る**(独自の面や枠は持たない)
- 内側カード = `Color.panelBackground`(NSColor.windowBackgroundColor)+ 角丸`Radius.card`。
  フィード+アクティビティを内包し、右・下・**チャンネルバー下**の3方向に`Metrics.cardInset`のchrome
  余白を持って浮く(leadingはサイドバー|カード境界のchrome帯が既に埋めているため追加余白なし)
- サイドバー|カード境界 = 見えるDividerは置かない(chromeの色差そのものが境界)。`Metrics.cardInset`
  幅のchrome帯にリサイズハンドルを重ねる
- **ChannelBarは外周に含める**: フィード+アクティビティは同じチャンネルにスコープされ、カードが
  「今このチャンネルを見ている中身」を表す。バーはカードの上・外周(chrome)側に置き、名前と
  右ペイン開閉ボタンを掲げる。設定画面ではChannelBarを表示せず、代わりに同じ高さの空chrome帯を
  置いてカードの上端yを揃える
- 常時の色面は他に無い(ラベルチップ・checkサマリのグリフ色等はグレー階層の透過)。
  区切りは標準 `Divider()`(カード内のフィード|アクティビティ境界)。ボーダーの自作はしない
- アバターの重なり縁取りは `Color.panelBackground`・`Metrics.avatarStroke`。**行ホバー中は `Color.rowHoverFill` のstrokeを重ねて**行背景の合成色と一致させる(白い輪の浮きを防ぐ)

## Component Patterns

- **HoverRow** — hover状態を持つ行。contentクロージャに `isHovering: Bool` を渡す(ホバー時のみの操作表示・アバター縁取り補正に使う)。クリックで `NSWorkspace.shared.open(url)`。内側のButton(checkサマリの展開トグルなど)が優先される
- **固定ヘッダ+ScrollViewの列ゾーン** — アクティビティのヘッダ(タイトル+全消去アクセサリ)はスクロール外に固定する。使う列が1つになったため共通関数には切り出さず、ActivityViewが直接持つ
- **PR/Issue行の2行構成**(2026-08-03): タイトルの直下1行にreference(repo#number)とラベルをまとめて詰める(以前は「タイトル / ラベル / メタ(RepoLink)」の3段だった)。
  - **line 1**: `titleText` + 右クラスター(PRのみ)= `CheckSummary`(checkがあれば)+ `ReviewerStack`(reviewerがいれば)
  - **line 2**: `RepoLink` + Draft注記(PR行のみ) + `LabelChips`(あれば)。spacing=8で `RepoLink → Labels` は自然な連なりに
  - Activity行は独立(`[種別 補足]` + Spacer + `[相対時刻]` → タイトル/抜粋 → `RepoLink`)
  - **PR/Issue行に相対時刻は表示しない**(2026-08-03ユーザー判断: 一覧の主内容は「今何をすべきか」で、「いつ動いたか」は行動選択に寄与しないため)
- **Activity行の1行目**: `[種別 補足]` + Spacer + `[相対時刻]`(右寄せ)。種別=動詞(`Font.annotationStrong` textSecondary)+ 補足(`Font.annotation` textTertiary、spacing 6)。補足には「誰が/何件」を表示する — 承認・修正リクエストは`@login`、失敗は`N件`、コメントは`@login`(2026-08-03: 動詞のみでは行動判断できないケースがあるため)。**クエリ名は行には表示しない**(2026-08-03ユーザー判断: どのクエリが検出したかは行動判断に寄与しないため撤去。ただし、複数クエリが同じイベントを検出した際の畳み込みは `TimelineEntry.queryNames` を使って続けている)。メタ行(行の最下)は`RepoLink`のみ
- **kindLabelはNotifier(macOS通知)の文言と揃える**: `チェック失敗`・`チェック回復`・`承認`・`修正リクエスト`・`新しいコメント`・`追加`。「失敗・復旧・コメント」の動詞のみでは何が起きたかが抜け落ちるため、Notifier表記に合わせて情報を補う。**「CI」の枕詞は使わない** — GitHubの日本語UI(「すべてのチェックに失敗しました」)と、アプリ内部でも一貫して使っている check / CheckSummary / CheckList の語彙に揃える。**承認だけは動詞のみ** — 「承認されました」は行内で冗長(右横に`@login`が続く)。右横のkindDetail(@login・N件)が補足情報を担う
- **CheckSummary / check一覧** — checkを持つPR行の**タイトル行右クラスターの内側**に常設するcheckサマリ(**状態グリフ(`Font.summaryGlyph`)+件数(`Font.annotationStrong`、`monospacedDigit()`)の対**を一覧と同じ要行動順に。0件の状態は表示せず、**全てグレー階層のtextSecondary**)。行の解剖はタイトル(+CheckSummary+アバター)→ reference+ラベル(PR行・Issue行とも同順): 展開一覧が**トリガー(タイトル行〜ラベル行)の直下**に開く。「check」等のラベル文字は使わない — 数字の意味は隣のグリフが自己記述し、合計は和として読める。**開閉はPR行全体のクリックで行う**(2026-08-03: RepoLink領域の外部リンク遷移を除く。行ホバー中は**行頭のCIグリフがシェブロンに切り替わって**開閉操作のアフォーダンスを示す。閉=`chevron.right`→開=`chevron.down`、`.rowGlyph`(14pt regular)+textSecondary=CI状態グリフとフォント完全一致(semiboldにすると細線が太って周辺のcircleより大きく見えるため))。サマリ自身はクリック操作を持たず、状態表示のみ(以前は`buttonStyle(.plain)`+ホバー面を持っていたが、開閉が行全体に移ったため撤去)。**展開一覧の包含は縦レールが語る**(展開中のみ。サマリがメタ行に入ったため閉時の置き場はない): quaternary・`Metrics.railWidth`・角丸`Radius.rail`・上下インセット3のレールをテキスト・Dividerと同じ`Metrics.textRail`レールに載せ、一覧はその右へ退避(check行の左端46、グリフ52。レール右端とcheck行の間隔6。サイドバーのツリーレールと同じ包含の言語)。行本文から一覧までの間隔は4(タイトル→ラベルの行間3と同じ密度圏)。一覧は要行動順(失敗→実行中→キャンセル→成功→スキップ)で、**状態ごとの塊にグループ見出し**(`Font.annotationHeading` — check行の名前`Font.supportText`の一段下。tertiaryは間隙の中で埋没して読めない。行内容の左端=グリフ列に揃え、塊の間は間隙6)。見出し文言は**GitHub公式のステータス名を英語のまま**使う: Failure / Pending / Cancelled / Success / Skipped(Checks APIのconclusion・commit statusのstate。GitHubの用語のため、「UI文言は日本語」の例外として翻訳しない。pendingはqueued/in_progress等を束ねたバケットの代表名)。check行はグリフ(`Font.inlineIcon`)幅14+名前(`Font.supportText`)textSecondary、行内padding(`Metrics.controlPaddingH`・`Metrics.controlPaddingV`)。hoverで行末に`arrow.up.right`。結果ページを持たないcheckはボタンにせずhoverも灯さない。取得上限(100件)超過分は「残りN件をGitHubで表示」行でChecksタブへ
- **取り消せない操作は2段階クリック** — ダイアログの削除(共通部品 `DeleteConfirmButton`: 通常は赤テキストのみ→確認中は `critical.opacity(0.10)` のカプセル面+`criticalStrong`。ラベルの見た目は `DestructiveButtonLabel` で共通化)。1クリック目で確認表示に変わり、4秒で自動キャンセル。**所属クエリがあるチャンネルの削除**は、1クリック目でフッタが「クエリN件の移動先」のメニュー+キャンセル+「移動して削除」に切り替わり、移動先を選ぶまで確定ボタンは無効(選択中は自動キャンセルしない)
- **ActivityRow.reasonSymbol / ActivityRow.kindLabel** — 旧・通知由来の行のreasonアイコン・日本語ラベル(履歴表示専用のレガシー)
- **metaLine([Text])** — `·` 区切りでText連結
- **MenuBarLabel** — 直接HStackを渡すと最初のアイコンしか描画されないため、複数アイコンは `ImageRenderer` で1枚のテンプレート画像に焼く(13px medium・高さ18pt。`isTemplate = true` + `.fixedSize()` 必須)

- **設定画面(GeneralSettingsView)** — grouped Form(一般+APIホストのみ。クエリ・チャンネルの管理はサイドバーとダイアログに一本化)。APIホストは**1つのSection**にまとめ(完全分離はカテゴリのまとまりを失う。ユーザーフィードバック)、ホストごとの区切りは**サブ見出し行(ホスト名 13px/semibold/primary。デフォルト表記はcaption/tertiary、削除はborderless trash 12px)+設定行の textSecondary + `.padding(.leading, 16)` インデント**の階層で示す(ウェイトと色の2軸)。設定行はラベル左・コントロール右のネイティブ配置。**ホスト追加は「+ ホストを追加」ボタン→クリックで入力欄(自動フォーカス)+追加/キャンセルに切り替わる**(入力欄の常設は追加ボタンとの関係に気づきにくい。ユーザーフィードバック)。**フォーム全体は `.frame(maxWidth: 560)` + `.frame(maxWidth: .infinity)` で中央寄せ**(広いウィンドウでラベルとコントロールが離れて間延びするのを防ぐ)

- **パネル内ダイアログ(クエリ設定・チャンネル設定)** — 自前モーダル(共通枠 `PanelView.dialog`: 暗幕+タイトル行+`Radius.dialog`。シートは枠なしパネルごと閉じてしまうため不可)。Formは grouped+`.scrollContentBackground(.hidden)`(規定背景がpanelBackgroundと別色で、ヘッダ・フッタだけ沈む継ぎ目になるため)。**彩色は主ボタン(完了)のみ**: フォーム/検索式のモード切替は条件見出し右端の小さなリンク(TitleLinkと同じホバー下線+ポインタ。セグメントで面と彩度を取らせない)、削除は `DeleteConfirmButton`(所属クエリがあるチャンネルは移動先の選択を挟む)。**書式ヒントはラベルでなくprompt**(ラベルは1語で走査できる長さを保つ)。組み上がった検索式(=ダイアログの成果物)はmono 11+chipFillのチップで**フォーム外・フッタ直上に固定**(スクロールに沈めない。`lineLimit(2)`+`.help`で全文)

## macOS固有の注意(ハマりどころ)

- `MenuBarExtra(.window)` はコンテンツの理想サイズでウィンドウを決めるため、**ScrollViewは固定高さ必須**(maxHeightのみでは高さ0に潰れる)
- LSUIElementアプリのパネルは `.nonactivatingPanel` でパネル単体にキーを取らせる。`NSApp.activate()` はcooperative activation(macOS 14+)で拒否され得て、「キー扱いだが非アクティブ」の宙吊り状態になるとパネル内クリックでdeactivate→キー喪失→誤closeが起きる(2026-07-28実測)
- sticky header(`pinnedViews`)はLazyVStack前提で、LazyVStackはknobドラッグ中のlivelockにより使用不可(docs/freeze-diagnostics.md)。当初の不採用理由「ポップオーバーの背景と合わない」は不透明パネル化で消滅済み。チャンネルバーへの現在クエリ名の追従表示も試作の末に不採用(境界理解に寄与しないというユーザー体感。2026-07-31)
- 旧・通知由来の行のreasonは日本語化テーブル(`ActivityRow.kindLabel`)を通す
