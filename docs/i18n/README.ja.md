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
  <a href="#更新">更新</a> ·
  <a href="#ショートカット">ショートカット</a> ·
  <a href="#認識できるもの">認識できるもの</a> ·
  <a href="#プライバシー">プライバシー</a> ·
  <a href="#制限">制限</a> ·
  <a href="#ドキュメント">ドキュメント</a>
</p>

開発サーバーを起動すると、LocalDeck が見つけます。関連するプロセスとポートを 1 つのプロジェクトにまとめ、使っているリソースを表示し、停止したあともプロジェクトを覚えておきます。目的のターミナルタブを探さなくても、開く、起動する、再起動する、停止するといった操作ができます。

誰かに見せたいときは、ポートにリンクを付けられます。自分の Tailscale ネットワーク内だけの非公開リンク、Cloudflare 経由の公開リンク、または Cloudflare Access の背後にある自分のドメイン上のアドレスです。開いているトンネルは一か所で確認できます。

サーバーで動いているプロジェクトもありますか。SSH でサーバーを追加すれば、別のデバイスに切り替える感覚で表示できます。サーバーが許可する範囲で起動、停止、再起動を行い、ログを読み、ポートを共有できます。許可すれば、コーディングエージェントも、どこで何が動いているかを推測せずに LocalDeck に問い合わせられます。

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
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/share-dark.png"><img src="../images/share-light.png" width="420" alt="共有ダイアログでは Cloudflare Quick Tunnel、自分のドメイン上のアドレス、Tailscale Serve、Tailscale Funnel を選べる"></picture><br><sub><b>共有:</b> ポートに非公開または公開のリンクを付ける</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/remotes-dark.png"><img src="../images/remotes-light.png" width="420" alt="studio というサーバー上の Storefront プロジェクトのページ。アドレス、サービス、状態、CPU、メモリと、再起動、停止、共有、ログを読む操作が並ぶ"></picture><br><sub><b>リモート:</b> サーバー上のプロジェクトもワンクリックで表示</sub></td>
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
- **ポートをリンクで共有する:** 自分の Tailscale ネットワーク内だけ、Cloudflare か Tailscale を通した公開、または Cloudflare Access の背後にある自分のドメイン上のアドレスとして共有できます。Cloudflare のリンクは、招待したメールアドレスだけに限ることもできます。共有ごとにアドレス、QR コード、ログがあります。このマシンでの共有は LocalDeck を終了すると終わります。サーバー上では、停止するまで Serve と Funnel が残ります
- **すでにあるトンネルを動かす:** Cloudflare の名前付きトンネル（named tunnel）を見つけて、起動と停止ができます。LocalDeck の外で起動したトンネルも一覧に出て、停止する前に確認します。サーバーに設定済みの名前付きトンネルは、そのサーバーで起動できます
- **サーバーでも動く:** SSH の設定から Linux サーバーを追加し、サイドバーの上部で切り替えます。サーバーのプロジェクト、コンテナ、ポート、アドレスがわかり、アカウントが許可する範囲で起動、停止、再起動を行い、ログを読み、何が行われたかも確認できます。サーバーに何かをインストールすることはなく、LocalDeck は `sudo` を決して使いません
- **自動で更新する:** 新しいバージョンがあると知らせ、同意したあとでインストールします。macOS と AppImage は自分自身を置き換えます。`.deb` はリリースページを開きます
- **Linux のサービスとコンテナを操作する:** Linux では、Services ページに systemd のサービスと Docker、Podman のコンテナが並び、アカウントが許可する範囲で起動、停止、再起動ができます。macOS にはありません
- **コーディングエージェントに答える:** [MCP サーバー](#コーディングエージェントとの連携)が、このマシンとサーバーのどのポートをどのプロジェクトが使っているかを Claude Code などに伝えます。許可すれば、エージェントがプロジェクトを起動、再起動、停止することもでき、サーバー上では、そのサーバーで有効にしたことだけを行えます
- **メニューバーから使える:** macOS では、ウィンドウを開かなくても、パネルからプロジェクト、ポート、トンネルを探して操作できます
- **必要なものを開く:** プロジェクトのアドレス、フォルダー、エディター、ターミナルを開きます。プロジェクトごとにも全体でも選べます
- **問題が起きたら知らせる:** クラッシュ、ポートの競合、消えたコンポーネントを通知します。自動再起動も選べて、5 回失敗するとあきらめます
- **覚えておく:** 停止したプロジェクト、ピン留め、付けた名前、直近 500 件のイベント

## インストール

[最新リリース](https://github.com/EnesDemir143/localdeck/releases/latest)から macOS 版と Linux 版の LocalDeck をダウンロードします。

| システム | ファイル | 状況 |
| --- | --- | --- |
| macOS（Apple Silicon と Intel） | `.dmg` | 1 つのユニバーサル版。Apple Silicon で使用しています。Intel は試していません |
| Linux（x86-64） | `.deb`、`.AppImage` | どちらもリリースのワークフローで Ubuntu 22.04 上で開いて確認しています。ほかのディストリビューションと Wayland は試していません |
| Windows | – | 非対応 |

`.deb` は Debian と Ubuntu 向けです。AppImage はほかのディストリビューション向けで、FUSE が必要です。`--appimage-extract-and-run` を付けて実行することもできます。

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

共有には、自分でインストールしたコマンドラインツールを使います。どちらも必須ではありません。LocalDeck がどちらかをインストールすることはありません。ツールがない、またはサインインしていないときは、そう表示します。サインインできるときは、クリックするとブラウザーでツール自身のサインインページを開き、完了するか取り消すまで待ちます。

| ツール | 用途 |
| --- | --- |
| [`cloudflared`](https://developers.cloudflare.com/tunnel/downloads/) | アカウントなしで使える公開リンク（Quick Tunnel）、招待したメールアドレスだけのリンク（2026.9.2 以降）、すでにある名前付きトンネル、Cloudflare アカウントにある自分のドメイン上のアドレス |
| [`tailscale`](https://tailscale.com/download) | 自分の Tailscale ネットワークからだけ開けるリンク（Serve）と公開リンク（Funnel） |

### リモートに必要なもの

`ssh` と、パスフレーズを求められない鍵ですでに接続できる Linux サーバーが必要です。サイドバーの上部で **Add remote…** を選び、SSH の設定からホストを選ぶか、`user@host` を入力します。新しいサーバーを信頼するかどうかなど、`ssh` が確認を求める場合は、先にターミナルで一度接続しておいてください。

LocalDeck は自分のアカウントで接続し、`sudo` を決して使わず、サーバーに何もインストールしません。アカウントが見られない情報は伏せたままにし、操作できないものは理由と、あればサーバー上で実行するコマンドとともに表示します。操作には、すでにインストールされているツールを使います。systemd とそのジャーナル、Docker または Podman、Tailscale、`cloudflared` です。プロジェクトの起動には、ログアウト後も残る systemd のユーザーサービス管理が必要です（`loginctl enable-linger <user>`）。Tailscale Serve と Funnel には `tailscale set --operator=<user>` が必要です。手動で起動したプロジェクトは表示だけになります。

## 更新

LocalDeck は 1 日に 1 度、GitHub に新しいバージョンがあるかを問い合わせます。**Settings → About** でこの確認をオフにし、手動で確認し、現在のバージョンを見られます。新しいバージョンが提示されると、Settings の上に項目が表示され、その説明が開きます。Update を選ぶまで、何もダウンロードもインストールもされません。ダウンロードはインストール前に LocalDeck の署名で検証され、同意するとアプリが再起動します。

macOS と AppImage では、LocalDeck が自分自身を置き換えます。`.deb` のインストールとソースからのビルドは、アプリが変更することはありません。新しいバージョンを表示し、そのリリースページを開きます。LocalDeck は管理者パスワードを求めません。アプリは書き込める場所に置いてください。自分を置き換えられない場合は、そのように表示します。0.3.0 にはアップデーターがなかったため、0.4.0 は一度だけ手動でインストールします。その後は更新がアプリの中で届きます。

macOS 版アプリは Apple の開発者証明書で署名されていません。更新後、macOS がフォルダーへのアクセスを再び尋ねることがあります。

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

サーバー上でプロジェクト、ポート、サービス、トンネルを見たり、空きポートを調べたりするのは Read のままです。ログを読む、何かを起動または停止する、SSH でこのマシンにポートを開く、トンネルを動かすには、**Settings → Agent access** が Control で、**Remote settings → Agent permissions** の対応するスイッチがオンの必要があります。スイッチは既定ですべてオフです: Read logs、Start, stop and restart、SSH port forwarding、Private tunnels、Public exposure。Public exposure をオンにすると一度確認します。

エージェントは、プロセスを強制終了したり、設定を変えたり、独自のコマンドを実行したり、このマシンでトンネルを開いたりすることは決してできません。サーバー上では、そこで有効にしたことのうち、アカウントが許可するものだけを行えます。接続するには LocalDeck が起動している必要があり、接続できるのは自分のユーザーアカウントのプログラムだけです。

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

- アカウントもテレメトリも LocalDeck のサーバーもありません。LocalDeck が自分からリクエストを送る先は、自分のマシンですでに開いているポートだけで、HTTP に応答するかどうかを確かめるためのものです。自動確認がオンの間は、1 日に 1 度 GitHub に新しいバージョンがあるかを問い合わせます。
- 更新のダウンロードは同意したときだけ、このリポジトリの GitHub のリリースページから行い、インストール前に LocalDeck の署名で検証します。`.deb` では代わりにリリースページを開きます。
- ポートを共有すると、その通信は Cloudflare または Tailscale を通ります。自分で共有を始めたときだけです。自分のドメインは、Cloudflare Access が保護しているかを確かめるためにサインインせずに確認され、共有している間も確認されます。Cloudflare と Tailscale へのサインインは、自分のクリックでブラウザーから行います。公開リンクは、リンクを知っている人なら誰でも開けます。
- 名前付きトンネルを Cloudflare に問い合わせるのは、Tunnels ページを開いている間だけです。自分のドメインは、自分が頼んだときにだけ作成されます。
- 追加したサーバーに接続するのは、そのサーバーを表示している間か、自分またはエージェントが何かを頼んだときだけです。LocalDeck は自分の `ssh` と鍵を使い、サーバーとプロジェクトについて決めたこと、サーバーで行ったこと、公開したアドレスを保存します。鍵やパスワードは保存しません。
- 接続したエージェントは、アクセスレベルで許可された情報を見て、それを自身の AI サービスに渡します。プロセスのコマンドラインが含まれることはありません。名前やログには秘密が含まれることがあります。既知の種類は取り除きますが、すべての秘密を見つけられるわけではありません。
- プロジェクト、設定、サーバー、プロジェクトについての決定、アクティビティ、トンネルのアドレスは、自分のコンピューターの SQLite ファイルに保存されます。CPU、メモリ、プロセス、サーバーのスナップショットがディスクに書き込まれることはありません。
- LocalDeck から起動したプロジェクトの出力は、自分だけが読めるファイルに、次に起動するまで保存されます。5 MB を超えた分は切り詰められます。トンネルとサービスのログは上限付きで表示され、ディスクには書き込まれません。
- コマンドはプロジェクト自身のファイルから取得し、シェルを通さずに実行します。読み込んだバックアップがコマンドを追加することはできません。

## 制限

- ほかのユーザーのプロセスについては、システムが一部の情報を隠します。LocalDeck はアクセス制限ありと表示し、推測はしません。
- Stop は各コンポーネントに終了を求めます。残ったものを強制終了するかどうかは、あなたが決めます。サーバー上では Force stop は別の操作で、個別に確認します。
- LocalDeck から起動したプロジェクトは、アプリを終了しても動き続けます。このマシンでの共有とトンネルはアプリとともに終わりますが、自分のドメインの DNS レコードは Cloudflare アカウントに残ります。サーバー上では Tailscale Serve と Funnel は停止するまで残り、Quick Tunnel は LocalDeck とともに終わります。LocalDeck が強制終了された場合は共有が残ることがあり、次の起動時に LocalDeck の外で起動したものとして一覧に出ます。
- Cloudflare の Quick Tunnel には稼働の保証がありません。server-sent events は使えず、同時に処理できるリクエストは 200 件までです。
- Tailscale の Serve と Funnel による共有は、実際の Tailscale ネットワークではまだ試していません。自分のドメインでは、LocalDeck が開始時と共有中に Cloudflare Access を確認します。
- サーバー上で LocalDeck が起動、停止、再起動できるのは、識別できるものだけです。起動コマンドか起動プロファイルがあるプロジェクト、コンテナ、systemd のサービスです。手動で起動したプロセスは読み取り専用で表示されます。`sudo` を決して使わず、system サービスは polkit がすでにこのアカウントにパスワードなしの操作を許可している場合だけ扱えます。
- Linux では、Services ページでアカウントが使える systemd のユーザーサービスと Docker または Podman のコンテナを操作できます。system サービスは polkit がすでにパスワードなしで許可している場合だけです。
- ログには秘密が含まれることがあります。既知の種類はプロジェクト、サービス、トンネルのログから取り除きますが、すべての秘密を見つけられるわけではありません。
- Linux のトレイアイコンはデスクトップ環境に左右されます。トレイがない場合、ウィンドウを閉じるとアプリが終了します。
- LocalDeck はターミナルでも、本格的な Docker 管理ツールでも、サーバー管理パネルでもありません。すでにインストールされているツールで識別できるサービスとコンテナを操作し、それらのログと自分が作ったトンネルのログを表示します。任意のファイルは表示しません。リモートシェルもありません。

## ドキュメント

| ガイド（英語） | 内容 |
| --- | --- |
| [開発](../development.md) | 準備、テスト、プロジェクトの構成、仕組み |
| [製品のビジョン](../product/01-product-vision.md) | 解決する問題、利用者、原則 |
| [検出の仕組み](../engine/01-discovery-and-classification.md) | プロジェクト、コンポーネント、ポートの判断方法 |
| [アーキテクチャ](../architecture/01-system-architecture.md) | Rust が受け持つ部分と React が表示する部分 |
| [セキュリティとパフォーマンス](../quality/02-security-and-performance.md) | プロセスの安全性、確認リクエストの規則、リソースの上限 |
| [テスト](../quality/01-testing-and-acceptance.md) | 代役のツールとテストが確かめること |
| [プラットフォーム](../platform/01-macos-linux.md) | macOS と Linux の違い、パッケージ、更新 |

## クレジット

LocalDeck は [Ogün Baysal](https://github.com/ogunbaysal/localdeck) が始め、[aliyilmazco](https://github.com/aliyilmazco/localdeck) がフォークで開発を続けたプロジェクトです。このリポジトリはそのフォークをさらにフォークしたもので、トンネル機能を加えています。

`cloudflared` の設定と出力の読み取り、およびメニューバーのパネルのレイアウトは、[PortKiller](https://github.com/productdevbook/port-killer) をもとにしています。

## ライセンス

[MIT](../../LICENSE)。第三者の成果物に関する表示は [THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md) にあります。
