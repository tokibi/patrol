# Patrol

[English](README.md) | 日本語

Patrolは、GitHubのPull RequestとIssueを検索条件で監視し、CI・レビュー・コメントなどの変化を検知してアクティビティとして記録するmacOSアプリです。
検索条件に一致する件数はメニューバーに表示し、指定した種類の変化だけをmacOS通知で知らせます。

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/panel-ja-dark.webp" />
  <source media="(prefers-color-scheme: light)" srcset="docs/images/panel-ja-light.webp" />
  <img alt="メニューバーと、Patrolの画面。左のサイドバーにチャンネルとクエリ、中央に検索式にマッチしたPull Request、右にアクティビティが並ぶ" src="docs/images/panel-ja-light.webp" />
</picture>

## 主な特徴

- **カスタムクエリ**：GitHubの検索式（フォーム入力・直接記述の両対応）で監視対象を自由に定義できます
- **チャンネルによる出口管理**：複数クエリをチャンネルに束ね、メニューバー表示とmacOS通知の条件をチャンネル単位で制御できます
- **設定のYAML書き出し・読み込み**：チャンネルとクエリの設定をYAMLファイルに書き出し、バックアップや別のMacへの移行に利用できます
- **差分イベントとアクティビティ**：新規マッチ、CI失敗・回復、承認・修正リクエスト、新規コメントを自動検知し、通知と未読・アーカイブ管理付きの履歴へ記録します
- **GitHub Enterprise Server対応**：`github.com` に加え、任意のGHESホストをホスト別のポーリング間隔で並列監視できます
- **監視専用**：書き込み操作は行いません。認証トークンはGitHub CLIから取得し、メモリ内でのみ保持します
- **英語と日本語**：画面と通知はmacOSの言語設定に従います。設定画面で切り替えることもできます

## 仕組み（クエリとチャンネル）

Patrolでは、監視対象を決める**クエリ**と、表示や通知の出し方を決める**チャンネル**の2つに分けて管理します。

### クエリとチャンネルの関係

すべてのクエリは必ず1つのチャンネルに所属します。複数のクエリを1つのチャンネルに束ねることで、同じアイコンや通知ルールでまとめて扱えます。メニューバーにも通知にも出さずアプリ内だけで確認したいクエリは、「通知なし」のようなチャンネルに置きます。

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/queries-and-channels-ja-dark.svg" />
  <source media="(prefers-color-scheme: light)" srcset="docs/images/queries-and-channels-ja-light.svg" />
  <img alt="クエリとチャンネルの関係" src="docs/images/queries-and-channels-ja-light.svg" />
</picture>

### メニューバー表示と通知の違い

クエリの取得結果からは、**いま一致しているPR / Issue（現在の状態）**と**前回からの変化（差分）**の2つがそれぞれ別の出口へ流れます。

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/state-and-diff-ja-dark.svg" />
  <source media="(prefers-color-scheme: light)" srcset="docs/images/state-and-diff-ja-light.svg" />
  <img alt="メニューバー表示と通知の違い" src="docs/images/state-and-diff-ja-light.svg" />
</picture>

- **メニューバーに表示されるのは「現在の件数」**：メニューバー表示をオンにしたチャンネルごとに、いまクエリに一致しているPull RequestとIssueの件数がアイコンとセットで並びます（未読の通知件数ではありません）。同じチャンネル内の複数クエリに同じ項目が重複して一致しても、件数は1件として数えます。各アイコンをクリックすると、そのチャンネルを選んだ状態でアプリの画面が開きます
- **通知されるのは「アクティビティに記録された差分」**：新規マッチ、CI失敗・回復、承認・修正リクエスト、新規コメントといった前回からの変化は、通知設定にかかわらずすべてアクティビティ履歴に記録されます。そのうち、所属チャンネルで通知をオンにしている種類だけがmacOS通知として届きます。同じチャンネル内の複数クエリで同じ項目の同じ変化が重なった場合も、通知は1回にまとまります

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

PatrolはGitHub CLIから取得したトークンをメモリ内でのみ保持し、取得元以外のホストへは送信しません。

## インストール

PatrolはApp Storeでは配布していないため、GitHub Releaseからビルド済みのアプリを入手するか、ソースからビルドしてインストールします。

### ビルド済みのアプリを使う

1. [最新のGitHub Release](../../releases/latest)から `Patrol-VERSION-macOS.zip` と同名の `.sha256` ファイルをダウンロードします。
2. ターミナルでダウンロード先を開き、チェックサムを検証します。

   ```sh
   cd ~/Downloads
   shasum -a 256 -c Patrol-VERSION-macOS.zip.sha256
   ```

3. zipを展開し、`Patrol.app` を「アプリケーション」フォルダへ移動します。
4. `Patrol.app` を開きます。Dockには表示されず、メニューバーにアイコンが現れます。

### ソースからビルドする

必要なツール：

- Node.js 24以上と、`package.json` の `packageManager` に書かれたバージョンの[pnpm](https://pnpm.io/)
- [rustup](https://rustup.rs/)（必要なツールチェーンは初回ビルド時に自動でインストールされます）
- Xcode Command Line Tools（`xcode-select --install`）

ビルドして `/Applications/Patrol.app` に配置・起動します（起動中のPatrolがあれば終了して置き換えます）：

```sh
git clone https://github.com/tokibi/patrol.git
cd patrol
pnpm install
make install
```

配置先を変更する場合は `INSTALL_DIR` を指定します。

```sh
make install INSTALL_DIR="$HOME/Applications"
```

更新する場合は、最新の変更を取り込んでから同じコマンドを実行します。

```sh
git pull
pnpm install
make install
```
