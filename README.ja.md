# <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/logo-dark.png" /><img src="docs/images/logo-light.png" alt="" height="39" align="absmiddle" /></picture> Patrol

[English](README.md) | 日本語

Patrolは、設定した検索式でGitHubのPull RequestとIssueを監視し、変化を記録するmacOSアプリです。
一致する件数をメニューバーに表示し、指定した種類の変化だけを通知します。

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/panel-ja-dark.webp" />
  <source media="(prefers-color-scheme: light)" srcset="docs/images/panel-ja-light.webp" />
  <img alt="メニューバーと、Patrolの画面。左のサイドバーにチャンネルとクエリ、中央に検索式に一致したPull Request、右にアクティビティが並ぶ" src="docs/images/panel-ja-light.webp" />
</picture>

## 主な特徴

- **カスタムクエリ**：GitHubの検索式(フォーム入力 / 直接記述の両対応)で監視対象を自由に定義できます
- **チャンネルごとの表示と通知**：複数のクエリをチャンネルにまとめ、メニューバーへの表示やmacOS通知の条件をチャンネル単位で設定できます
- **設定のYAML編集**：チャンネルとクエリを設定画面でYAMLとして編集したり、コピーしたYAMLを貼り付けたりできます。YAMLファイルの書き出し / 読み込みもでき、バックアップや別のMacへの移行に使えます
- **差分イベントとアクティビティ**：新規マッチ、CI失敗 / 回復、承認 / 修正リクエスト、新規コメントを自動検知して履歴に記録し、指定した種類は通知します。履歴は未読 / アーカイブで管理できます
- **GitHub Enterprise Server対応**：`github.com` に加えて複数のGHESホストを、各ホストのポーリング間隔で並行して監視できます
- **監視専用**：GitHubへの書き込みは行いません。認証トークンはGitHub CLIから取得し、メモリ内でのみ保持します

## 仕組み

Patrolの設定は、監視対象を決める**クエリ**と、表示や通知の出し方を決める**チャンネル**の2つに分かれています。

### クエリとチャンネルの関係

すべてのクエリは必ず1つのチャンネルに所属します。複数のクエリを1つのチャンネルにまとめると、アイコン、メニューバーの件数、通知ルールを共有できます。メニューバーにも通知にも出さずアプリ内だけで確認したいクエリは、「通知なし」のようなチャンネルに置きます。

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/queries-and-channels-ja-dark.svg" />
  <source media="(prefers-color-scheme: light)" srcset="docs/images/queries-and-channels-ja-light.svg" />
  <img alt="クエリとチャンネルの関係" src="docs/images/queries-and-channels-ja-light.svg" />
</picture>

### メニューバー表示と通知の違い

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/state-and-diff-ja-dark.svg" />
  <source media="(prefers-color-scheme: light)" srcset="docs/images/state-and-diff-ja-light.svg" />
  <img alt="メニューバー表示と通知の違い" src="docs/images/state-and-diff-ja-light.svg" />
</picture>

- **メニューバーに表示されるのは「現在の件数」**
  - メニューバー表示をオンにしたチャンネルごとに、クエリに一致するPull RequestとIssueの件数がアイコンとセットで並びます(未読の通知件数ではありません)
  - 同じチャンネル内の複数クエリに同じ項目が一致しても、件数は1件として数えます
  - 各アイコンをクリックすると、そのチャンネルを選んだ状態でアプリの画面が開きます
- **通知されるのは「アクティビティに記録された差分」**
  - 前回からの変化(新規マッチ、CI失敗 / 回復、承認 / 修正リクエスト、新規コメント)は、通知設定にかかわらずすべてアクティビティ履歴に記録されます
  - そのうち、所属チャンネルで通知をオンにしている種類だけをmacOS通知で知らせます
  - 同じチャンネル内の複数クエリで重複して検知された変化も、通知は1回にまとまります

## 必要環境

- macOS 14 Sonoma以上(Apple Silicon、Intelの両方に対応)
- [GitHub CLI](https://cli.github.com/)がインストールされ、監視対象のホストへログイン済みであること

GitHub CLIをHomebrewで導入する場合は、次のコマンドを実行します。

```sh
brew install gh
gh auth login
```

GitHub Enterprise Serverを使う場合は、対象ホストもあらかじめ認証済みにしておく必要があります。

```sh
gh auth login --hostname github.example.com
```

PatrolはGitHub CLIから取得したトークンをメモリ内でのみ保持し、各トークンは発行元のホストにだけ送信します。

## インストール

PatrolはApp Storeでは配布していないため、Homebrewを使うか、GitHub Releaseからビルド済みのアプリを入手するか、ソースからビルドしてインストールします。

### Homebrewでインストールする

```sh
brew install --cask tokibi/tap/patrol
```

PatrolはAppleの公証を受けていないため、caskがインストール時に隔離属性を外します。インストール後はそのまま開けます。

### ビルド済みのアプリを使う

1. [最新のGitHub Release](../../releases/latest)から `Patrol-VERSION-macOS.zip` と対応する `.sha256` ファイルをダウンロードします。
2. ターミナルでダウンロード先を開き、チェックサムを検証します。

   ```sh
   cd ~/Downloads
   shasum -a 256 -c Patrol-VERSION-macOS.zip.sha256
   ```

3. zipを展開し、`Patrol.app` を「アプリケーション」フォルダへ移動します。
4. PatrolはAppleの公証を受けていないため、そのままではmacOSが起動をブロックします。ターミナルで隔離属性を外します。

   ```sh
   xattr -d com.apple.quarantine /Applications/Patrol.app
   ```

5. `Patrol.app` を開きます。Dockには表示されず、メニューバーにアイコンが現れます。

### ソースからビルドする

必要なツール：

- Node.js 24以上と、`package.json` の `packageManager` に書かれたバージョンの[pnpm](https://pnpm.io/)
- [rustup](https://rustup.rs/)(必要なツールチェーンは初回ビルド時に自動でインストールされます)
- Xcode Command Line Tools(`xcode-select --install`)

次のコマンドでビルドし、`/Applications/Patrol.app` に配置して起動します。起動中のPatrolがあれば、終了してから置き換えます。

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
