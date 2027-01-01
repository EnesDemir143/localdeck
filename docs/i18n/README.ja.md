<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="../images/logo-dark.svg"><img src="../images/logo-light.svg" width="112" alt="LocalDeck"></picture>
</p>

<h1 align="center">LocalDeck</h1>

<p align="center">
  <b>このマシンで動いているプロジェクトを、まとめて確認して操作できます。</b><br>
  ばらばらのプロセスとポートをプロジェクトに整理するデスクトップアプリです。
</p>

<p align="center">
  <img src="https://img.shields.io/badge/macOS%20%7C%20Linux-0F172A" alt="macOS | Linux">
  <a href="https://v2.tauri.app"><img src="https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&amp;logoColor=white" alt="Tauri 2"></a>
  <img src="https://img.shields.io/badge/Rust-stable-B7410E?logo=rust&amp;logoColor=white" alt="Rust">
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-MIT-green" alt="MIT"></a>
</p>

<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="README.tr.md">Türkçe</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.pt-BR.md">Português (Brasil)</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <b>日本語</b> ·
  <a href="README.ko.md">한국어</a>
</p>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="../images/hero-dark.png"><img src="../images/hero-light.png" width="840" alt="LocalDeck のウィンドウ。サイドバーに実行中と停止中のプロジェクトが並び、右側にプロジェクトの CPU、メモリ、アドレス、ポート、コンポーネントが表示されている"></picture>
</p>

<p align="center">
  <a href="#機能">機能</a> ·
  <a href="#インストール">インストール</a> ·
  <a href="#ショートカット">ショートカット</a> ·
  <a href="#認識できるもの">認識できるもの</a> ·
  <a href="#プライバシー">プライバシー</a> ·
  <a href="#制限">制限</a> ·
  <a href="#ドキュメント">ドキュメント</a>
</p>

開発サーバーを起動すると、LocalDeck が見つけます。関連するプロセスとポートを 1 つのプロジェクトにまとめ、使っているリソースを表示し、停止したあともプロジェクトを覚えておきます。目的のターミナルタブを探さなくても、開く、起動する、再起動する、停止するといった操作ができます。

誰かに見せたいときは、ポートにリンクを付けられます。自分の Tailscale ネットワーク内だけの非公開リンクか、Cloudflare 経由の公開リンクです。開いているトンネルは一か所で確認できます。

サーバーで動いているプロジェクトもありますか。SSH でサーバーを追加すれば、別のデバイスに切り替える感覚で表示できます。許可すれば、コーディングエージェントも、どこで何が動いているかを推測せずに LocalDeck に問い合わせられます。

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="../images/how-it-works-dark.svg"><img src="../images/how-it-works-light.svg" width="840" alt="関係のわからない 7 つのプロセスが、Web、API、Worker のコンポーネントを持つ 1 つのプロジェクトになり、PostgreSQL は未割り当てのまま残る"></picture>
</p>

システムが知っているのは PID とソケットだけです。LocalDeck は、プロセスツリー、作業フォルダー、プロジェクト自身のファイルから、どのプロジェクトのものかを判断します。根拠がないときは、そのまま伝えます。すべてのプロジェクトが使う PostgreSQL サーバーは、未割り当てのままです。

<table>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/ports-dark.png"><img src="../images/ports-light.png" width="420" alt="Ports ページには、待ち受け中のポートがプロジェクト、コンポーネント、プロセスとともに並ぶ"></picture><br><sub><b>ポート:</b> 3000 番を使っているプロジェクトがわかる</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/palette-dark.png"><img src="../images/palette-light.png" width="420" alt="コマンドパレットでプロジェクトと、それに対する操作を検索できる"></picture><br><sub><b>⌘K:</b> プロジェクト、ポート、操作を検索する</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/profiles-dark.png"><img src="../images/profiles-light.png" width="420" alt="Restart メニューには、メインのコマンド、2 つの起動プロファイル、空きポートの選択肢がある"></picture><br><sub><b>起動プロファイル:</b> 1 つでも複数でも、まとめて再起動する</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/tray-dark.png"><img src="../images/tray-light.png" width="420" alt="メニューバーのパネルで、実行中のプロジェクト、ポート、トンネルを検索できる"></picture><br><sub><b>メニューバー:</b> エディターから離れずに、開く、再起動する、停止する</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/tunnels-dark.png"><img src="../images/tunnels-light.png" width="420" alt="Tunnels ページには、各トンネルのアドレス、開ける人、QR コード、ログが並ぶ"></picture><br><sub><b>トンネル:</b> すべてのアドレスと、開ける人</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/share-dark.png"><img src="../images/share-light.png" width="420" alt="共有ダイアログでは Cloudflare Quick Tunnel、Tailscale Serve、Tailscale Funnel を選べる"></picture><br><sub><b>共有:</b> ポートに非公開または公開のリンクを付ける</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/remotes-dark.png"><img src="../images/remotes-light.png" width="420" alt="サイドバーの上にあるデバイスの切り替えメニューに、この Mac と 2 台のサーバーが並ぶ。その横に、サーバー上のプロジェクトがアドレス、コンテナ、プロセスとともに表示されている"></picture><br><sub><b>リモート:</b> サーバー上のプロジェクトもワンクリックで表示</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/agents-dark.png"><img src="../images/agents-light.png" width="420" alt="Agent access の設定。Off、Read、Control の選択肢と、Claude Code を接続するコマンドがある"></picture><br><sub><b>エージェントのアクセス:</b> コーディングエージェントに許可する操作を決める</sub></td>
  </tr>
</table>

<p align="center"><sub>画像は実際のアプリの画面で、表示されているプロジェクトは架空のものです。アプリの表示は英語です。</sub></p>

## 機能

- **プロジェクトを自動で見つける:** 設定は不要です。ウィンドウが見えている間は約 2 秒ごとに、バックグラウンドではより低い頻度で、ローカルのプロセスと待ち受けポートを確認します
- **4 つのプロセスではなく 1 つのコンポーネント:** `bun → sh → vite → esbuild` は、CPU、メモリ、ポートとともに 1 行で表示されます
- **3000 番ポートの持ち主がわかる:** Ports ページに、待ち受け中のすべての TCP ポートがプロジェクト、コンポーネント、プロセスとともに並びます
- **起動、再起動、停止:** プロジェクトのページ、コマンドパレット、トレイから操作できます。Stop は必ず通常の終了を求めます。Force Stop は別の操作で、先に確認します
- **起動プロファイル:** Web アプリ、API、worker をまとめて起動します。1 つでも起動できなければ、どれも起動しません
- **空きポート:** ポートが使われているときは、次の空きポートでプロジェクトを起動できます
- **ポートをリンクで共有する:** 自分の Tailscale ネットワーク内だけに、または Cloudflare か Tailscale を通して誰にでも公開できます。Cloudflare のリンクは、招待したメールアドレスだけに限ることもできます。共有ごとにアドレス、QR コード、ログがあり、LocalDeck を終了すると共有も終わります
- **すでにあるトンネルを動かす:** Cloudflare の名前付きトンネル（named tunnel）を見つけて、起動と停止ができます。LocalDeck の外で起動したトンネルも一覧に出て、停止する前に確認します
- **サーバーの中も見える:** SSH の設定から Linux サーバーを追加し、サイドバーの上部で切り替えます。サーバーのプロジェクト、コンテナ、ポート、Tailscale のアドレスと、どこにもつながらないアドレスがわかります。サーバーに何かをインストールしたり、変更を加えたりすることはありません
- **コーディングエージェントに答える:** [MCP サーバー](#コーディングエージェントとの連携)が、このマシンとサーバーのどのポートをどのプロジェクトが使っているかを Claude Code などに伝えます。許可すれば、エージェントがプロジェクトを起動、再起動、停止することもできます
- **メニューバーから使える:** macOS では、ウィンドウを開かなくても、パネルからプロジェクト、ポート、トンネルを探して操作できます
- **必要なものを開く:** プロジェクトのアドレス、フォルダー、エディター、ターミナルを開きます。プロジェクトごとにも全体でも選べます
- **問題が起きたら知らせる:** クラッシュ、ポートの競合、消えたコンポーネントを通知します。自動再起動も選べて、5 回失敗するとあきらめます
- **覚えておく:** 停止したプロジェクト、ピン留め、付けた名前、直近 500 件のイベント

## インストール

[最新リリース](https://github.com/EnesDemir143/localdeck/releases/latest)から macOS 版の LocalDeck をダウンロードします。

| システム | ファイル | 状況 |
| --- | --- | --- |
| macOS | `.dmg` | Apple Silicon でビルドし、使用しています。Intel でも動くはずですが、試していません |
| Linux（X11 または Wayland） | – | 下の手順でソースからビルドします。実際のデスクトップではまだ使っていません |
| Windows | – | 非対応 |

このフォークが公開するパッケージは macOS 用だけです。[aliyilmazco/localdeck のパッケージ](https://github.com/aliyilmazco/localdeck/releases)には Linux 用もありますが、トンネル機能はありません。

Apple の公証を受けていないため、macOS は最初の起動をブロックします。一度開いてから、**システム設定 → プライバシーとセキュリティ → このまま開く** を選んでください。

自分でビルドするには、[Bun](https://bun.sh) 1.2 以降、安定版の [Rust](https://rustup.rs)、[Tauri に必要なシステムパッケージ](https://v2.tauri.app/start/prerequisites/)が必要です。

```bash
git clone https://github.com/EnesDemir143/localdeck.git
cd localdeck
bun install
bun run tauri build
```

アプリは `src-tauri/target/release/bundle/` に作られます。最初のビルドには数分かかります。パッケージにせずに試すには、`bun run tauri dev` を実行します。

### 共有に必要なもの

共有には、自分でインストールしたコマンドラインツールを使います。どちらも必須ではありません。LocalDeck が何かをインストールしたり、サインインしたりすることはありません。ツールがない、またはサインインしていないときは、そう表示します。

| ツール | 用途 |
| --- | --- |
| [`cloudflared`](https://developers.cloudflare.com/tunnel/downloads/) | アカウントなしで使える公開リンク（Quick Tunnel）、招待したメールアドレスだけのリンク（2026.9.2 以降）、すでにある名前付きトンネル |
| [`tailscale`](https://tailscale.com/download) | 自分の Tailscale ネットワークからだけ開けるリンク（Serve）と公開リンク（Funnel） |

### リモートに必要なもの

`ssh` と鍵ですでに接続できる、Linux のサーバーが必要です。サイドバー上部のメニューで **Add remote…** を選び、SSH の設定からホストを選ぶか、`user@host` を入力します。新しいサーバーを信頼するかどうかなど、`ssh` が確認を求める場合は、先にターミナルで一度接続しておいてください。

LocalDeck は、サーバーを表示している間だけ、接続に使うユーザーの権限で情報を読み取ります。ほかのユーザーのプロセスなど、そのユーザーに見えないものは表示されません。コンテナは Docker または Podman から、アドレスは Tailscale の Serve と Funnel から見つけます。

## コーディングエージェントとの連携

LocalDeck には [MCP](https://modelcontextprotocol.io) サーバーが組み込まれています。**Settings → Agent access** でオンにするまでは無効です。エージェントに合わせたコマンドも同じ場所にあります。macOS の Claude Code では、次のようにします。

```bash
claude mcp add localdeck -- /Applications/LocalDeck.app/Contents/MacOS/localdeck mcp
```

| アクセス | エージェントができること |
| --- | --- |
| Off | 何もできません |
| Read | プロジェクト、ポート、トンネル、リモートの確認、空きポートの検索、LocalDeck から起動したプロジェクトの出力の読み取り |
| Control | 上記に加えて、このマシンのプロジェクトの起動、再起動、停止 |

エージェントがプロセスを強制終了したり、トンネルを開いたり、設定を変えたり、独自のコマンドを実行したり、サーバーに変更を加えたりすることは決してできません。接続するには LocalDeck が起動している必要があり、接続できるのは自分のユーザーアカウントのプログラムだけです。

## ショートカット

| 操作 | macOS | Linux |
| --- | --- | --- |
| プロジェクト、ポート、操作を検索する | `⌘K` | `Ctrl+K` |
| サイドバーを検索する（ポートを開いているときはポートを検索） | `⌘F` | `Ctrl+F` |
| 先頭から 9 つのプロジェクトのどれかを開く | `⌘1` – `⌘9` | `Ctrl+1` – `Ctrl+9` |
| 設定を開く | `⌘,` | `Ctrl+,` |

設定では、どのアプリからでもコマンドパレットを開けるシステム全体のショートカットも選べます。

## 認識できるもの

プロジェクトとは、実行中のプロセスから上にたどって最も近い Git ルート、ワークスペースのルート、またはマニフェストのことです。設定ファイルは必要ありません。

| | |
| --- | --- |
| **技術** | Next.js、Nuxt、Astro、Remix、SvelteKit、React、Vue、Svelte、Vite、NestJS、Laravel、Django、FastAPI、Flask、Tauri、Bun、Node.js、Deno、TypeScript、Rust、PHP、Python、Go、Docker |
| **起動コマンド** | `package.json` のスクリプト（Bun、pnpm、Yarn、npm）、Makefile、justfile、Composer、Cargo、Docker Compose、Python のスクリプト（uv、Poetry） |
| **エディター** | VS Code、Cursor、Zed、WebStorm、IntelliJ IDEA、PhpStorm、PyCharm、RustRover、GoLand |
| **ターミナル** | macOS では Terminal、iTerm2、Warp、Ghostty、kitty、Alacritty、WezTerm、Linux では一般的なもの |

## プライバシー

- アカウントもテレメトリも LocalDeck のサーバーもありません。LocalDeck が自分からリクエストを送る先は、自分のマシンですでに開いているポートだけで、HTTP に応答するかどうかを確かめるためのものです。
- ポートを共有すると、その通信は Cloudflare または Tailscale を通ります。自分で共有を始めたときだけです。公開リンクは、リンクを知っている人なら誰でも開けます。
- 名前付きトンネルを Cloudflare に問い合わせるのは、Tunnels ページを開いている間だけです。
- 追加したサーバーに接続するのは、そのサーバーを表示している間か、エージェントが問い合わせたときだけです。LocalDeck は自分の `ssh` と鍵を使い、保存するのはサーバーのアドレスと名前だけです。
- 接続したエージェントは、アクセスレベルで許可された情報を見て、それを自身の AI サービスに渡します。プロセスのコマンドラインが含まれることはありません。
- プロジェクト、設定、サーバー、履歴は、自分のコンピューターの SQLite ファイルに保存されます。CPU、メモリ、プロセスのデータがディスクに書き込まれることはありません。
- LocalDeck から起動したプロジェクトの出力は、自分だけが読めるファイルに、次に起動するまで保存されます。5 MB を超えた分は切り詰められます。
- コマンドはプロジェクト自身のファイルから取得し、シェルを通さずに実行します。読み込んだバックアップがコマンドを追加することはできません。

## 制限

- ほかのユーザーのプロセスについては、システムが一部の情報を隠します。LocalDeck はアクセス制限ありと表示し、推測はしません。
- Stop は各コンポーネントに終了を求めます。残ったものを強制終了するかどうかは、あなたが決めます。
- LocalDeck から起動したプロジェクトは、アプリを終了しても動き続けます。共有とトンネルは終わります。LocalDeck が強制終了された場合は残ることがあり、次の起動時に、LocalDeck の外で起動したものとして一覧に出ます。
- Cloudflare の Quick Tunnel には稼働の保証がありません。server-sent events は使えず、同時に処理できるリクエストは 200 件までです。
- Tailscale の Serve と Funnel による共有は、実際の Tailscale ネットワークではまだ試していません。
- リモートに対応しているのは Linux サーバーだけで、できるのは表示だけです。リモートで何かを起動したり停止したりすることはできません。
- Linux のトレイアイコンはデスクトップ環境に左右されます。トレイがない場合、ウィンドウを閉じるとアプリが終了します。
- LocalDeck は Docker の管理ツールでも、サーバーの管理パネルでも、ターミナルでもありません。表示するログは、LocalDeck が起動したトンネルのものだけです。

## ドキュメント

| ガイド（英語） | 内容 |
| --- | --- |
| [開発](../development.md) | 準備、テスト、プロジェクトの構成、仕組み |
| [製品のビジョン](../product/01-product-vision.md) | 解決する問題、利用者、原則 |
| [検出の仕組み](../engine/01-discovery-and-classification.md) | プロジェクト、コンポーネント、ポートの判断方法 |
| [アーキテクチャ](../architecture/01-system-architecture.md) | Rust が受け持つ部分と React が表示する部分 |
| [セキュリティとパフォーマンス](../quality/02-security-and-performance.md) | プロセスの安全性、確認リクエストの規則、リソースの上限 |

## クレジット

LocalDeck は [Ogün Baysal](https://github.com/ogunbaysal/localdeck) が始め、[aliyilmazco](https://github.com/aliyilmazco/localdeck) がフォークで開発を続けたプロジェクトです。このリポジトリはそのフォークをさらにフォークしたもので、トンネル機能を加えています。

`cloudflared` の設定と出力の読み取り、およびメニューバーのパネルのレイアウトは、[PortKiller](https://github.com/productdevbook/port-killer) をもとにしています。

## ライセンス

[MIT](../../LICENSE)。第三者の成果物に関する表示は [THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md) にあります。
