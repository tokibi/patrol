# GHMenubar

GHMenubarは、GitHubのPull RequestとIssueをmacOSのメニューバーから監視するアプリです。
ユーザーが定義した検索条件ごとに項目をまとめ、CI、レビュー、コメントの変化をmacOS通知とアプリ内のアクティビティへ表示します。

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

GHMenubarはGitHub CLIからトークンを取得します。
トークンはメモリ内だけで保持し、取得元以外のホストへ送信しません。

## インストール

1. [最新のGitHub Release](../../releases/latest)から `GHMenubar-VERSION-macOS.zip` と同名の `.sha256` ファイルをダウンロードします。
2. ターミナルでダウンロード先を開き、チェックサムを検証します。

   ```sh
   cd ~/Downloads
   shasum -a 256 -c GHMenubar-VERSION-macOS.zip.sha256
   ```

3. zipを展開し、`GHMenubar.app` を「アプリケーション」フォルダへ移動します。
4. `GHMenubar.app` を開きます。Dockには表示されず、メニューバーにアイコンが現れます。

### 初回起動時の警告

配布物はApple Developer IDで署名されておらず、公証も受けていません。
そのため、macOSは初回起動をブロックします。

配布元とチェックサムを確認したうえで開く場合は、一度アプリを開いて警告を表示してから、次の操作を行います。

1. Appleメニューから「システム設定」を開きます。
2. 「プライバシーとセキュリティ」を選びます。
3. 「セキュリティ」までスクロールし、GHMenubarについて「このまま開く」を選びます。
4. ログインパスワードを入力し、確認ダイアログでも「開く」を選びます。

「このまま開く」は、最初に起動を試してから約1時間表示されます。
この操作はGHMenubarを例外として保存するため、次回からは通常どおり開けます。
詳しい手順と注意点は[Appleの案内](https://support.apple.com/guide/mac-help/open-a-mac-app-from-an-unknown-developer-mh40616/mac)を参照してください。

## 開発

ビルドにはXcode、[XcodeGen](https://github.com/yonaskolb/XcodeGen)、Swift 6が必要です。

```sh
# Coreのテスト
make test

# Xcodeプロジェクトの生成とDebugビルド
make gen
make build

# アプリの再起動
make restart
```

仕様は[SPEC.md](SPEC.md)、実装計画は[tasks/plan.md](tasks/plan.md)を参照してください。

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
