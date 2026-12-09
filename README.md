# Patrol

Patrolは、GitHubのPull RequestとIssueを監視するmacOSアプリです。
ユーザーが定義した検索条件ごとに項目をまとめ、CI、レビュー、コメントの変化をmacOS通知とアプリ内のアクティビティへ表示します。

## 主な特徴

- **カスタムクエリ**：GitHubの検索式（フォーム入力・直書きの両対応）で監視対象を自由に定義できます
- **チャンネルによる出口管理**：複数クエリをチャンネルに束ね、メニューバー表示とmacOS通知の条件をチャンネル単位で制御できます
- **設定のYAML書き出し・読み込み**：チャンネルとクエリの設定をYAMLファイルに書き出し、バックアップや別のMacへの移行に利用できます
- **差分イベントとアクティビティ**：新規マッチ、CI失敗・回復、承認・修正リクエスト、新規コメントを自動検知し、通知と未読・アーカイブ管理付きの履歴へ記録します
- **GitHub Enterprise Server対応**：`github.com` に加え、任意のGHESホストをホスト別のポーリング間隔で並列監視できます
- **監視専用**：書き込み操作は行いません。認証トークンはGitHub CLIから取得し、メモリ内だけで保持します

## 必要環境

- macOS 14 Sonoma以上（Apple Silicon、Intelの両方に対応）
- [GitHub CLI](https://cli.github.com/)がインストールされ、監視対象のホストへログイン済みであること

GitHub CLIをHomebrewで導入する場合は、次のコマンドを実行します。

```sh
brew install gh
gh auth login
```

GitHub Enterprise Serverを使う場合は、対象ホストも認証します。

```sh
gh auth login --hostname github.example.com
```

PatrolはGitHub CLIからトークンを取得します。
トークンはメモリ内だけで保持し、取得元以外のホストへ送信しません。

## インストール

PatrolはApp Storeでは配布していません。
リポジトリをcloneしてビルドするか、GitHub Releaseからビルド済みのアプリを入手します。

### ソースからビルドする

ビルドには次のツールが必要です。

- Xcode 26.4以上
- [XcodeGen](https://github.com/yonaskolb/XcodeGen)

XcodeGenはHomebrewで導入できます。

```sh
brew install xcodegen
```

Xcodeを初めて使う場合は、一度Xcodeを起動して追加コンポーネントのインストールを済ませます。
`xcode-select -p` が `/Applications/Xcode.app/Contents/Developer` 以外を返す場合は、Xcode本体を使うように切り替えます。

```sh
sudo xcode-select --switch /Applications/Xcode.app
```

リポジトリをcloneし、アプリをビルドして配置します。

```sh
git clone https://github.com/tokibi/patrol.git
cd patrol
make install
```

`make install` はReleaseビルドを作成し、`/Applications/Patrol.app` へ配置して起動します。
起動中のPatrolがあれば、終了してから置き換えます。
Dockには表示されず、メニューバーにアイコンが現れます。

配置先を変える場合は `INSTALL_DIR` を指定します。

```sh
make install INSTALL_DIR="$HOME/Applications"
```

手元でビルドしたアプリには、ダウンロードしたファイルに付くquarantine属性（`com.apple.quarantine`）が付きません。
そのため、ビルド済みのアプリのような初回起動時の警告は表示されません。

更新するときは、最新の変更を取り込んでから同じコマンドを実行します。

```sh
git pull
make install
```

### ビルド済みのアプリを使う

1. [最新のGitHub Release](../../releases/latest)から `Patrol-VERSION-macOS.zip` と同名の `.sha256` ファイルをダウンロードします。
2. ターミナルでダウンロード先を開き、チェックサムを検証します。

   ```sh
   cd ~/Downloads
   shasum -a 256 -c Patrol-VERSION-macOS.zip.sha256
   ```

3. zipを展開し、`Patrol.app` を「アプリケーション」フォルダへ移動します。
4. `Patrol.app` を開きます。Dockには表示されず、メニューバーにアイコンが現れます。

#### 初回起動時の警告

配布物はApple Developer IDで署名されておらず、公証も受けていません。
そのため、macOSは初回起動をブロックします。

配布元とチェックサムを確認したうえで開く場合は、一度アプリを開いて警告を表示してから、次の操作を行います。

1. Appleメニューから「システム設定」を開きます。
2. 「プライバシーとセキュリティ」を選びます。
3. 「セキュリティ」までスクロールし、Patrolについて「このまま開く」を選びます。
4. ログインパスワードを入力し、確認ダイアログでも「開く」を選びます。

「このまま開く」は、最初に起動を試してから約1時間表示されます。
この操作はPatrolを例外として保存するため、次回からは通常どおり開けます。
詳しい手順と注意点は[Appleの案内](https://support.apple.com/guide/mac-help/open-a-mac-app-from-an-unknown-developer-mh40616/mac)を参照してください。

## 開発

ビルドに必要なツールは[ソースからビルドする](#ソースからビルドする)場合と同じです。

```sh
# Coreのテスト
make test

# Xcodeプロジェクトの生成とDebugビルド
make gen
make build

# アプリの再起動
make restart
```

## ドキュメント

| 文書 | 内容 |
|---|---|
| [SPEC.md](SPEC.md) | 動作要件、技術構成、プロジェクト構成、開発規約 |
| [docs/ubiquitous-language.md](docs/ubiquitous-language.md) | ドメイン概念・UI部位の用語とコンポーネント対応表 |
| [docs/queries-and-channels.md](docs/queries-and-channels.md) | クエリとチャンネルの責務分割、ルーティング、重複排除 |
| [docs/event-pipeline.md](docs/event-pipeline.md) | データ取得、差分検出、通知・アクティビティ出力の流れ |
| [docs/freeze-diagnostics.md](docs/freeze-diagnostics.md) | フリーズ診断ツールの使い方と過去の調査事例 |
| [tasks/plan.md](tasks/plan.md) | 実装計画と主要コントラクト |

## リリース

ローカルで配布物を検証する場合は、3要素のバージョンと正のビルド番号を指定します。

```sh
make package VERSION=1.0.0 BUILD_NUMBER=1
```

このコマンドはUniversalなReleaseアプリをアドホック署名し、`dist/`へzipとSHA-256チェックサムを生成します。
アプリ内のバージョン、arm64とx86_64、署名、zip、チェックサムも同じ処理で検証します。

GitHub Releaseは `vMAJOR.MINOR.PATCH` タグのpushで自動作成されます。

```sh
git tag -a v1.0.0 -m "Release 1.0.0"
git push origin v1.0.0
```

GitHub ActionsはCoreのテストと配布物の検証が通った場合だけ、zipとチェックサムを公開します。
リリースノートはGitHubがタグ間の変更から生成します。
公開済みタグは動かさず、修正が必要な場合は新しいパッチバージョンを作成します。
