# Patrol

Patrolは、GitHubのPull RequestとIssueを監視するmacOSのメニューバーアプリです。
コアをRustで書き、UIをReactで描画するTauriアプリです。
ユーザーが定義した検索条件ごとに項目をまとめ、CI、レビュー、コメントの変化をmacOS通知とアプリ内のアクティビティへ表示します。

## 主な特徴

- **カスタムクエリ**：GitHubの検索式（フォーム入力・直接記述の両対応）で監視対象を自由に定義できます
- **チャンネルによる出口管理**：複数クエリをチャンネルに束ね、メニューバー表示とmacOS通知の条件をチャンネル単位で制御できます
- **設定のYAML書き出し・読み込み**：チャンネルとクエリの設定をYAMLファイルに書き出し、バックアップや別のMacへの移行に利用できます
- **差分イベントとアクティビティ**：新規マッチ、CI失敗・回復、承認・修正リクエスト、新規コメントを自動検知し、通知と未読・アーカイブ管理付きの履歴へ記録します
- **GitHub Enterprise Server対応**：`github.com` に加え、任意のGHESホストをホスト別のポーリング間隔で並列監視できます
- **監視専用**：書き込み操作は行いません。認証トークンはGitHub CLIから取得し、メモリ内でのみ保持します

## 必要環境

- macOS 13 Ventura以上（Apple Silicon、Intelの両方に対応）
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

PatrolはGitHub CLIから取得したトークンをメモリ内でのみ保持し、取得元以外のホストへは送信しません。

## インストール

PatrolはApp Storeでは配布していないため、リポジトリをcloneしてビルドするか、GitHub Releaseからビルド済みのアプリを入手します。

### ソースからビルドする

ビルドには次のツールが必要です。

- Node.js 24以上と、`package.json` の `packageManager` に書かれたバージョンの[pnpm](https://pnpm.io/)
- [rustup](https://rustup.rs/)（RustのバージョンはリポジトリのRust toolchain設定が固定し、初回のビルドで自動的にインストールされます）
- Xcode Command Line Tools（`xcode-select --install`）

リポジトリをcloneし、依存を入れてから、アプリをビルドして配置します。

```sh
git clone https://github.com/tokibi/patrol.git
cd patrol
pnpm install
make install
```

`make install` はReleaseビルドを作成し、`/Applications/Patrol.app` へ配置して起動します。
起動中のPatrolがあれば、終了してから置き換えます。
Dockには表示されず、メニューバーにアイコンが現れます。

配置先を変更する場合は `INSTALL_DIR` を指定します。

```sh
make install INSTALL_DIR="$HOME/Applications"
```

手元でビルドしたアプリには、ダウンロードしたファイルに付与されるquarantine属性（`com.apple.quarantine`）が付かないため、ビルド済みのアプリのような初回起動時の警告は表示されません。

更新する場合は、最新の変更を取り込んでから同じコマンドを実行します。

```sh
git pull
pnpm install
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

配布物はApple Developer IDで署名されておらず、公証も受けていないため、macOSは初回起動をブロックします。

配布元とチェックサムを確認したうえで開く場合は、一度アプリを開いて警告を表示してから、次の操作を行います。

1. Appleメニューから「システム設定」を開きます。
2. 「プライバシーとセキュリティ」を選びます。
3. 「セキュリティ」までスクロールし、Patrolについて「このまま開く」を選びます。
4. ログインパスワードを入力し、確認ダイアログでも「開く」を選びます。

「このまま開く」は、最初に起動を試してから約1時間表示されます。
この操作はPatrolを例外として保存するため、次回からは通常どおり開けます。
詳しい手順と注意点は[Appleの案内](https://support.apple.com/guide/mac-help/open-a-mac-app-from-an-unknown-developer-mh40616/mac)を参照してください。

## Swift版からの移行

PatrolはもともとSwiftで書かれたアプリでした。Swift版の設定と履歴は、Tauri版が初回の起動で引き継ぎます。
Swift版を使っていたMacでTauri版を初めて起動すると、Swift版のUserDefaults（`com.tokibi.Patrol`）から、チャンネル、クエリ、ホスト、アクティビティの履歴、パネルの幅などを読み取り、Tauri版の保存先へコピーします。

- 取り込みは初回の起動で一度だけ実行します。Tauri版にすでにデータがある場合は、上書きしません
- Swift版のデータは読み取るだけで、書き換えも削除もしません
- グローバルショートカットも、Swift版が保存した値を読み取って登録します
- ログイン時に起動する設定は、ログイン項目がアプリごとに登録されるため、設定画面でTauri版に対してもう一度オンにします

`make install` は `/Applications/Patrol.app` を置き換えるため、Swift版を同じ場所に入れている場合は、Swift版を終了して上書きします。

## 開発

```sh
# 開発サーバーでアプリを起動（UIのホットリロード付き）
make dev

# Debugビルドの作成と、起動中のアプリの入れ替え
make build
make restart

# コミット前の検証（リント、フォーマット、型、テスト、ビルド）
make verify

# パネルのe2eテスト（初回のみ pnpm exec playwright install webkit）
make e2e
```

`make dev` と `make build` が作るアプリは、リリース版とは別の識別子（`com.tokibi.Patrol.dev`）と保存先を使います。
インストール済みのPatrolの設定や通知の許可には影響しません。
`make help` で、すべてのターゲットを確認できます。

コードの構造と開発の規約は[AGENTS.md](AGENTS.md)にまとめています。

## ドキュメント

| 文書 | 内容 |
|---|---|
| [SPEC.md](SPEC.md) | 動作要件、技術構成、プロジェクト構成、開発規約 |
| [AGENTS.md](AGENTS.md) | コードの構造、コアとUIの役割分担、検証の手順 |
| [docs/ubiquitous-language.md](docs/ubiquitous-language.md) | ドメイン概念・UI部位の用語とコンポーネント対応表 |
| [docs/queries-and-channels.md](docs/queries-and-channels.md) | クエリとチャンネルの責務分割、ルーティング、重複排除 |
| [docs/event-pipeline.md](docs/event-pipeline.md) | データ取得、差分検出、通知・アクティビティ出力の流れ |

## リリース

ローカルで配布物を検証する場合は、3要素のバージョンと正のビルド番号を指定します。

```sh
make package VERSION=1.0.0 BUILD_NUMBER=1
```

このコマンドはUniversalなReleaseアプリをアドホック署名し、`dist/`へzipとSHA-256チェックサムを生成します。
アプリ内の識別子、バージョン、Dockに表示しない設定、arm64とx86_64、署名、zip、チェックサムも同じ処理で検証します。
ビルドには `aarch64-apple-darwin` と `x86_64-apple-darwin` のRustターゲットが必要で、スクリプトが `rustup target add` で追加します。

GitHub Releaseは `vMAJOR.MINOR.PATCH` タグのpushで自動作成されます。

```sh
git tag -a v1.0.0 -m "Release 1.0.0"
git push origin v1.0.0
```

GitHub Actionsは `pnpm verify` と配布物の検証が通った場合のみ、zipとチェックサムを公開します。
リリースノートはGitHubがタグ間の変更から生成します。
公開済みタグは動かさず、修正が必要な場合は新しいパッチバージョンを作成します。
