import AppKit
import SwiftUI

/// デザイントークン。値の正はこのファイルで、`.interface-design/system.md` はトークン名で参照する。
/// トークン化するのはスケールを持つ値(タイプスケール・状態色・面・角丸・標準の余白・ペイン寸法・アニメーション)とし、
/// 部品固有の位置合わせ(レール中心x=15など)は各コンポーネントの実測値として残す。

// MARK: - タイプスケール(基準14・比率1.2の3段。階層はウェイトと不透明度で作る)

/// ウェイトを状態で切り替える箇所(チャンネル行など)が使う生のサイズ。
/// 一方、固定の組み合わせには `Font` のトークンを使う。
enum TypeScale {
    /// 主役: 行タイトル・サイドバーの名前
    static let lead: CGFloat = 14
    /// 副: 抜粋・構造見出し・チャンネル行の名前
    static let support: CGFloat = 13
    /// 注釈: メタ行・件数・チップ
    static let annotation: CGFloat = 12
}

extension Font {
    /// 行タイトル(PR/issue・アクティビティ)。lead サイズで medium(サイドバー名は
    /// regular、チャンネル名は semibold と重みで差別化)。
    /// 2026-08-03: 以前は 15pt(leadより半歩上げて行区切りを担わせていた)だったが、
    /// インセットレイアウトの導入でカードとchromeの色差が境界を担うようになったため、
    /// タイトル側は密度優先に戻した
    static let rowTitle = Font.system(size: TypeScale.lead, weight: .medium)

    // 主役 14
    /// サイドバーの名前・ナビ(内容と対等のためregular)
    static let sidebarItem = Font.system(size: TypeScale.lead)
    /// チャンネルバーの選択中チャンネル名(配下の構造見出しの一段上)
    static let channelTitle = Font.system(size: TypeScale.lead, weight: .semibold)

    // 副 13
    /// 構造見出し(クエリ見出し・列見出し・ダイアログ見出し・設定見出し)
    static let heading = Font.system(size: TypeScale.support, weight: .semibold)
    /// 副の本文(check名・空表示「なし」)
    static let supportText = Font.system(size: TypeScale.support)

    // 注釈 12
    /// メタ行・相対時刻・エラーメッセージ・バナー
    static let annotation = Font.system(size: TypeScale.annotation)
    /// 件数・チップ・+N・イベント種別ラベル(件数は呼び出し側で `monospacedDigit()`)
    static let annotationStrong = Font.system(size: TypeScale.annotation, weight: .medium)
    /// check一覧の状態見出し(check名13pxの一段下)
    static let annotationHeading = Font.system(size: TypeScale.annotation, weight: .semibold)
}

// MARK: - グリフ(アイコンのサイズ段階)

extension Font {
    /// 行頭グリフ(CI状態・イベント種別)。全シンボル一律14pt
    static let rowGlyph = Font.system(size: 14)
    /// バー・列見出しのアイコン(チャンネルバー13pt・右ペイン開閉ボタン)
    static let barIcon = Font.system(size: 13)
    /// 見出し・行内の小アイコン(セクションアイコン・⚙・👁・+・check行グリフ)
    static let inlineIcon = Font.system(size: 12)
    /// 小操作ボタンのアイコン(ゴミ箱など。regularより半歩立てる)
    static let controlIcon = Font.system(size: 12, weight: .medium)
    /// 開閉シェブロンのランプ: クエリ見出し11 → チャンネル行10 → checkサマリ9
    static let sectionChevron = Font.system(size: 11, weight: .semibold)
    static let channelChevron = Font.system(size: 10, weight: .semibold)
    static let summaryChevron = Font.system(size: 9, weight: .semibold)
    /// checkサマリの状態グリフ(件数12pxと対になる)
    static let summaryGlyph = Font.system(size: 9, weight: .medium)
    /// hover時に行末へ表示する `arrow.up.right`
    static let linkOutGlyph = Font.system(size: 10, weight: .semibold)
}

// MARK: - グリフ名(意味を持つSFシンボル。同じ意味は同じ名前で参照する)
// トークン化するのは意味が複数箇所で再利用される状態・種別グリフのみとし、設定画面の
// pencil・trash・gearshapeのような一回きりのUI操作アイコンは各所の実測値として残す。

enum Glyph {
    /// CI/checkの状態(行頭CIグリフ・check一覧・ciFailedアクティビティで共通)。
    /// 意味を持つ色は失敗の赤のみ、他はグレー階層に沈める(色=要行動の原則)
    enum CI {
        static let failure = "xmark.circle.fill"
        static let success = "checkmark.circle"
        static let pending = "circle.dotted"
        static let cancelled = "stop.circle"
        static let skipped = "minus.circle"
        /// CI未実行(空円)。空白だとグリフ列が欠けて行の頭が揃わない
        static let notRun = "circle"
    }
    /// checkサマリの短形。件数と対で密度を稼ぐため、failure/successは円なし。
    /// pending/cancelled/skippedは`CI`と同じ形を再利用する
    enum CISummary {
        static let failure = "xmark"
        static let success = "checkmark"
    }
    /// 開閉シェブロン(閉=右向き→開=下向き。クエリ見出し・PR行の展開で共通の言語)
    enum Chevron {
        static let closed = "chevron.right"
        static let open = "chevron.down"
    }
    /// アクティビティのイベント種別
    enum Event {
        static let newMatch = "plus.circle"
        static let reviewApproved = "checkmark.seal"
        static let changesRequested = "exclamationmark.bubble"
        static let newComment = "bubble.left"
    }
    /// アイテム種別: Issue(PRは行の情報構造で示すため、グリフは持たない)
    static let issue = "smallcircle.filled.circle"
    /// 外部リンクを開く合図(行末hoverで表示される)
    static let externalLink = "arrow.up.right"
}

// MARK: - 色(彩色は「色=要行動」の3色のみ。ほかはグレー階層とホバー面)

extension Color {
    /// 赤: CI失敗・認証エラー・検索式不正(ユーザーが修正するもの)。
    /// `Color.red`(systemRed)は彩度が高く一覧の中で刺さりすぎるため、
    /// 半歩くすませた赤に(2026-08-03ユーザー要望)。dark/lightで別値を用意し、
    /// どちらのモードでも面から浮き上がりつつ「柔らかい」印象に収める
    static let critical = Color(nsColor: NSColor(name: nil, dynamicProvider: { appearance in
        let isDark = appearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua
        return isDark
            ? NSColor(red: 0.98, green: 0.58, blue: 0.58, alpha: 1.0)  // #fa9494 相当
            : NSColor(red: 0.86, green: 0.44, blue: 0.44, alpha: 1.0)  // #db7070 相当
    }))
    /// `Color.critical`より一段濃い赤。ペアで面と記号を分けるバッジの記号側に使い、
    /// 面(critical.opacity(x))との明度差で「バッジ上の×」が読めるようにする
    /// (2026-08-03: paletteレンダのCI失敗バッジで×が面に紛れるため導入)
    static let criticalStrong = Color(nsColor: NSColor(name: nil, dynamicProvider: { appearance in
        let isDark = appearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua
        return isDark
            ? NSColor(red: 1.00, green: 0.62, blue: 0.62, alpha: 1.0)  // #ff9e9e 相当
            : NSColor(red: 0.62, green: 0.18, blue: 0.18, alpha: 1.0)  // #9e2e2e 相当
    }))
    /// 橙: 要修正・レート制限
    static let caution = Color.orange
    /// 緑: 承認・CI成功(ユーザーが意図して開く詳細ビューのみ。集約側には使わない)
    static let positive = Color.green

    /// 行のホバー面(サイドバー行・アイテム行・行内ボタンで共通)
    static let rowHoverFill = Color.primary.opacity(0.06)
    /// 小さな操作対象のホバー面(checkサマリ・小操作ボタン。行より半歩濃い)
    static let controlHoverFill = Color.primary.opacity(0.08)
    /// ナビ行の選択面(サイドバー「設定」)
    static let navSelectedFill = Color.primary.opacity(0.09)
    /// ラベルチップ・確認カプセルの常時面
    static let chipFill = Color.primary.opacity(0.05)
    /// 確認カプセルの面
    static let capsuleFill = Color.primary.opacity(0.08)

    /// メインコンテンツ(フィード+アクティビティの内側カード)の不透明背景。
    /// アバターの重なり縁取りにも使う(この色を敷いた面の上で走るため)
    static let panelBackground = Color(nsColor: .windowBackgroundColor)
    /// 外周(サイドバー・チャンネルバー帯・カード外側の余白)。カードとの差は薄いグレー1段。
    /// underPageBackgroundColorは環境によって透過を持ち壁紙が透けるため、
    /// alpha=1固定のdynamic NSColorで明示する(2026-08-03: インセットレイアウト。
    /// 当初underPageBackgroundColorだったが透けと濃さで刷新)
    static let chromeBackground = Color(nsColor: NSColor(name: nil, dynamicProvider: { appearance in
        let isDark = appearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua
        // カードとの対比は最小限にし、chromeを「近くて薄い一段」に留める。
        // light 0.965≈246 / dark 0.20≈51(いずれもカードの反対側にごく薄く寄せる)
        return isDark
            ? NSColor(white: 0.20, alpha: 1.0)
            : NSColor(white: 0.965, alpha: 1.0)
    }))

    // テキスト・グリフの階層色。SwiftUIの `.secondary` / `.tertiary` / `.quaternary`
    // (HierarchicalShapeStyle)はシステム定義の不透明度で個別に微調整できないが、この4つは
    // 各段に明示した個別opacityのため、独立に濃度を上下できる(2026-07-31ユーザー要望で
    // 半歩濃くした。system色より濃いが「ほぼ黒に薄く沈んだ段」に収まる)
    /// 主役(primary相当)。行タイトル・チャンネル名など。真っ黒(=`Color.primary`)は
    /// 一覧に対して重すぎるため、半歩落とす(2026-08-03ユーザー要望)
    static let textPrimary = Color.primary.opacity(0.94)
    /// 副(secondary相当)。構造見出し・グリフのsuccess/pending・メタの一部・チップ本文
    static let textSecondary = Color.primary.opacity(0.72)
    /// 注釈(tertiary相当)。CI未実行グリフ・相対時刻・コメント抜粋
    static let textTertiary = Color.primary.opacity(0.5)
    /// 微(quaternary相当)。メタ行の `·` 区切り・空表示のごく薄い注記
    static let textQuaternary = Color.primary.opacity(0.28)
}

// MARK: - 寸法

enum Metrics {
    // パネル
    /// コンテンツ高(バナー分は表示後に追従)
    static let contentHeight: CGFloat = 600
    /// サイドバー見出し・チャンネルバーの高さ(上端の帯を1本に揃える)
    static let barHeight: CGFloat = 38
    /// 導出される全体幅の上限
    static let maxPanelWidth: CGFloat = 1680
    /// ウィンドウ左右端の不可視リサイズハンドル幅
    static let edgeHandleWidth: CGFloat = 8

    // ペイン幅(各ペインが自分の幅を持ち、全体幅は合計から導出)
    static let sidebarDefaultWidth: CGFloat = 200
    static let sidebarWidthRange: ClosedRange<CGFloat> = 160...400
    static let feedDefaultWidth: CGFloat = 390
    static let feedMinWidth: CGFloat = 300
    static let activityDefaultWidth: CGFloat = 390
    static let activityWidthRange: ClosedRange<CGFloat> = 260...700

    // 行の解剖
    /// 行頭グリフ列の幅(開閉シェブロンと中心を縦に揃える)
    static let glyphColumnWidth: CGFloat = 18
    /// グリフ列とテキストの間隔
    static let glyphTextGap: CGFloat = 10
    /// 行テキストの開始位置 = Dividerのインセット = 空文言の左端
    static let textRail: CGFloat = 38
    /// 行コンテナのpadding(縦横とも)
    static let rowPadding: CGFloat = 10
    /// 一覧コンテナのインセット(行コンテナの外側)
    static let listInset: CGFloat = 6

    /// 列見出しテキストの列端からのインセット
    static let headerInset: CGFloat = 14
    /// 行内の小さな操作対象のpadding(checkサマリ・check行)
    static let controlPaddingH: CGFloat = 6
    static let controlPaddingV: CGFloat = 3

    // インセットカード(フィード+アクティビティを外周から浮かせる)
    /// カード外周のchrome色帯の幅(sidebarの右・card上・right・bottom)。
    /// 対称に敷いて「浮いている」印象を作る
    static let cardInset: CGFloat = 8

    // 部品
    /// レビュワーアバターの直径
    static let avatarSize: CGFloat = 20
    /// アバターの重なり縁取り
    static let avatarStroke: CGFloat = 3
    /// レビュー状態リング
    static let reviewerRing: CGFloat = 1.5
    /// 包含レール(ツリーレール・check展開レール)。選択中チャンネルは半歩太い
    static let railWidth: CGFloat = 2
    static let railWidthSelected: CGFloat = 3
}

// MARK: - 角丸

enum Radius {
    /// 行のホバー面(サイドバー行・アイテム行)・クエリ見出しの帯
    static let row: CGFloat = 6
    /// 小操作ボタン
    static let control: CGFloat = 5
    /// 行内の小さな面(チップ・checkサマリ・check行)
    static let inline: CGFloat = 4
    /// 包含レール
    static let rail: CGFloat = 1.5
    /// ドロップ挿入線
    static let indicator: CGFloat = 1
    /// パネル内ダイアログ
    static let dialog: CGFloat = 10
    /// メインコンテンツカード(フィード+アクティビティ)
    static let card: CGFloat = 8
}

// MARK: - アニメーション

enum Motion {
    /// 開閉・折りたたみ・ダイアログの標準(150ms ease-out)
    static let standard = Animation.easeOut(duration: 0.15)
    /// ジャンプスクロールの初動
    static let scroll = Animation.easeOut(duration: 0.2)
}
