# Tauri試作（使い捨て）

PatrolをTauri v2でmacOSとWindowsに対応させた場合に、OSとの連携部分を再現できるかを確かめるための試作です。
本番のコードではありません。判断が済んだら、このディレクトリと `.github/workflows/spike-tauri.yml` を削除してください。

## 確かめること

パネル右側の「スパイク検証」欄で、次の項目を操作して確かめます。

| 項目 | Patrolでの現状 | この試作での実装 |
|---|---|---|
| トレイの左クリックでパネルを開閉 | `NSStatusItem` | `TrayIconBuilder` の `on_tray_icon_event` |
| トレイの右クリックメニュー（同期・終了） | `NSMenu` | `Menu` |
| マウスがある画面の横中央、上から1/4の位置に表示 | `CenteredPanelController` | `cursor_position` と `monitor_from_point`、`work_area` |
| フォーカスを失ったら閉じる | `windowDidResignKey` | `WindowEvent::Focused(false)`（NSPanel方式では `window_did_resign_key`） |
| トレイの再クリックで閉じる（再び開かない） | AppKitが処理 | フォーカス喪失で閉じてから400ms以内のクリックを「閉じる」として扱う |
| Escで閉じる | `cancelOperation` | フロントエンドの `keydown` |
| グローバルショートカット | KeyboardShortcuts | `tauri-plugin-global-shortcut`（既定は `CommandOrControl+Alt+P`。欄で変更可） |
| 通知のクリックでURLを開く | `UNUserNotificationCenter` | A: `tauri-plugin-notification`、B: `user-notify` |
| メニューバーに件数を表示 | チャンネルごとのアイコンと件数を画像に描画 | 文字（`set_title`）、またはアイコンにバッジを描画 |
| Dockに表示しない | `LSUIElement` | `ActivationPolicy::Accessory` |
| すべてのSpace・フルスクリーンアプリの上に表示 | `NSPanel`（nonactivating） | 通常ウィンドウ方式とNSPanel方式（`tauri-nspanel`）を切り替えて比較（macOSのみ・再起動あり） |
| `gh auth token` の実行 | `/usr/bin/env gh` | `Command::new("gh")`。macOSではHomebrewのパスを補う |

## 動かし方

Rust 1.92以降とNode.jsが必要です。
macOS 27.2では、Rust 1.92でビルドしたproc-macroをOSが読み込めなかったため、1.100.1を使いました。

```sh
cd spike/tauri
npm ci
scripts/render-symbols.sh   # macOSのみ。パネルのSF Symbolsを ui/symbols/ に書き出す
npx tauri dev      # 開発モード
npx tauri build    # macOSは .app、WindowsはNSISインストーラーを作成
```

パネルには、既定では架空のデータ（`ui/demo-fixture.json`）が表示されます。
手元のPatrolと同じデータを表示するには、PatrolのUserDefaultsを書き出して、環境変数 `PATROL_SPIKE_FIXTURE` で渡します。
書き出したファイルには自分のリポジトリやユーザー名が含まれるので、コミットしないでください（既定の書き出し先の `.private/` はGitの管理外です）。

```sh
scripts/export-fixture.sh
PATROL_SPIKE_FIXTURE=.private/patrol-fixture.json \
  "src-tauri/target/release/bundle/macos/Patrol Spike.app/Contents/MacOS/patrol-spike"
```

検証パネル（ショートカット、通知、件数、`gh`、macOSのパネル方式、ログ）は、パネル上で⌘⇧Lを押すと開きます。

通知は、インストールしたアプリから出したときだけ本来の動作になります。
macOSでは `.app` から起動しないと `user-notify` が無効になり、Windowsではインストールしないと通知の送り主がPowerShellになります。

GitHub Actionsの `Spike (Tauri)` ワークフローは、macOSとWindowsでビルドし、自動の動作確認（`PATROL_SPIKE_SELFTEST=1`）を実行します。
成果物として、ログ、スクリーンショット、ビルドしたアプリ（macOSは `.app` のzip、Windowsはインストーラー）をアップロードします。

## 結果（2026-12-09、GitHub Actionsのランナーと手元のMacで確認）

| 項目 | macOS | Windows |
|---|---|---|
| ビルド | ○（`.app`、約1分） | ○（NSISインストーラー、約10分） |
| ショートカットで開閉 | ○ | ○ |
| 横中央・上から1/4に表示 | ○ | ○（外枠を含むサイズは1016×609で、設定より大きい） |
| 他のアプリを使うと閉じる | ○ | ○ |
| Dockに表示しない | ○ | 対象外 |
| メニューバー・トレイに件数 | ○（文字で表示） | 文字は出せない。バッジ画像で代替。新しいアイコンはオーバーフローに隠れる |
| フルスクリーンアプリの上に表示 | 通常ウィンドウ方式は✕、NSPanel方式は○ | 対象外 |
| アプリをアクティブにせずにキー入力を受け取る | NSPanel方式で○ | 未確認 |
| `gh` の検出 | ○ | ○ |
| 通知の表示とクリック | B（user-notify）は○。Aは✕（下記） | 未確認（ランナーの通知が無効） |
| トレイのクリックで開閉 | ○（開いた状態でのクリックは閉じたままになる） | 未確認 |

macOSの通知とトレイのクリックは、手元のMac（macOS 27.2）で確認しました。

- Aの通知は、macOSが毎回拒否した（`You can't mix modern clients with legacy clients`）。Aは古いAPI（NSUserNotificationCenter）を使い、同じアプリでBが新しいAPI（UNUserNotificationCenter）を使っているため。プラグインは拒否されても送信成功を返す。
- Bの通知は、集中モード中はバナーが出ず、通知センターに入るだけだった。集中モードをオフにするとバナーが出て、クリックでURLが開いた。

Linux（Xvfb）でも、表示位置、ショートカット、フォーカス喪失で閉じる動作、通知の表示を確認しました。
Linuxで見つかった次の2点は修正済みです。

- 一度も表示していないウィンドウのサイズが0×0になり、最初の表示位置がずれる。設定上のサイズで代用して解消した。
- `user-notify` の送信がLinuxでは完了しない。自動テストでは完了を待たないようにした。

## 画面の再現（2026-12-09、手元のMacで確認）

SwiftUIで作った今のパネルを、Tauri（WebView）でどこまで同じ見た目にできるかを確認しました。
範囲はメインのパネルで、サイドバー、フィード、チェック一覧、アクティビティ欄、ペインの幅の変更を含みます。
設定ウィンドウ、クエリの編集画面、サイドバーの並べ替えは範囲外です。

Patrolの開発版とTauri版に同じデータを表示し、パネルのウィンドウを撮影して画素を比較しました。
差がある画素は、パネル全体で1.39%です（サイドバー0.11%、フィード1.29%、アクティビティ欄2.22%）。
残っている差は、文字のサブピクセル単位の位置、アバター画像の縮小方法、後述するPatrol側の相対時刻の更新漏れです。

WebViewの既定のままでは一致せず、次の対応が必要でした。

| 項目 | SwiftUI | WebViewの既定 | 対応 |
|---|---|---|---|
| 色 | NSColorとSwiftUIのセマンティックカラー | なし | NSColorの実際の値をライトとダークで測り、CSS変数にした |
| 行の高さ | フォントのメトリクスから決まる | `line-height: normal` で高さが変わる | 12pt→15px、13pt→16px、14pt→17pxを明示した |
| アイコン | SF Symbols | 使えない | Macで画像に書き出し、CSSのマスクで表示した。ライセンス上Gitには入れない。Windowsでは別のアイコンが必要 |
| スクロールバー | システムの設定どおりオーバーレイ表示 | WKWebViewはオーバーレイの設定でも、従来型のスクロールバー用に17pxを確保する | ネイティブのスクロールバーを隠し、スクロール中だけ出るつまみを自前で描画した |
| 日本語の改行 | Core Textは最後の行が1文字だけになる改行を避ける（`pushOut`） | 1文字だけの行ができる | 最後の2文字を改行させない処理をJSで追加した。`text-wrap: pretty` は行全体を均すので一致しない |
| 中略 | `truncationMode(.middle)` | CSSにない | JSで実装した |
| 1行のテキスト | `lineLimit(1)` は改行以降を「…」で省略する | 改行を空白にして続ける | 最初の行だけを表示するようにした |
| テキストの幅 | ピクセル単位に切り上げる | 小数のまま | JSで `min-width` を切り上げた |
| フォーカスリング | 既定の設定ではボタンはフォーカスを受けない | 最初のボタンにフォーカスリングが出る | ボタンのフォーカスリングを消した |
| 相対時刻 | `.relative(presentation: .named)`（「3 時間前」「昨日」「先週」） | `Intl.RelativeTimeFormat` は表記が異なる | Appleの出力をJSで再現した。39,810件で一致 |

比較の途中で、Patrol側の問題が1つ見つかりました。
アクティビティ欄の相対時刻は、行を描画した時点の値のまま更新されません（`Text(date, format: .relative(...))` は自動では更新されない）。
比較したときのPatrolは、4時間前のイベントを「今」と表示していました。

まだ確認していないことは次のとおりです。

- ダークモードの実画面での比較。システムの外観を切り替える必要があるため撮影していない。SwiftUIのビューを画面外で描画した画像との比較では、差がある画素は1.86%だった。
- ホバーと選択の状態の比較。
- Windowsでの表示。SF Symbolsがないため、Windowsのビルドではアイコンが表示されない。

