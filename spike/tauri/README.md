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

Rust（stable）とNode.jsが必要です。

```sh
cd spike/tauri
npm ci
npx tauri dev      # 開発モード
npx tauri build    # macOSは .app、WindowsはNSISインストーラーを作成
```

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
