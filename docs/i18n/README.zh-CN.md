<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="../images/logo-dark.svg"><img src="../images/logo-light.svg" width="112" alt="LocalDeck"></picture>
</p>

<h1 align="center">LocalDeck</h1>

<p align="center">
  <b>查看并管理这台电脑上正在运行的每一个项目。</b><br>
  一款把零散的进程和端口整理成项目的桌面应用。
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
  <b>简体中文</b> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ko.md">한국어</a>
</p>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="../images/hero-dark.png"><img src="../images/hero-light.png" width="840" alt="LocalDeck 窗口：侧边栏列出运行中和已停止的项目，右侧是某个项目的 CPU、内存、地址、端口和组件"></picture>
</p>

<p align="center">
  <a href="#功能">功能</a> ·
  <a href="#安装">安装</a> ·
  <a href="#快捷键">快捷键</a> ·
  <a href="#能识别什么">能识别什么</a> ·
  <a href="#隐私">隐私</a> ·
  <a href="#限制">限制</a> ·
  <a href="#文档">文档</a>
</p>

启动一个开发服务器，LocalDeck 就会找到它。它把属于同一项目的进程和端口归到一起，显示资源占用，并在项目停止后继续记住它。你可以直接打开、启动、重启或停止项目，不用再去找对应的终端标签页。

想给别人看？为端口生成一个链接：仅限你的 Tailscale 网络访问，或通过 Cloudflare 公开，并在一处查看所有打开的隧道。

有些项目运行在服务器上？通过 SSH 添加这台服务器，就能像切换设备一样切换过去。如果你允许，编程智能体还可以直接向 LocalDeck 查询什么在哪里运行，不必去猜。

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="../images/how-it-works-dark.svg"><img src="../images/how-it-works-light.svg" width="840" alt="七个看似无关的进程变成一个包含 Web、API 和 Worker 组件的项目，PostgreSQL 则保持未归属"></picture>
</p>

系统只知道 PID 和套接字。LocalDeck 根据进程树、工作目录和项目自身的文件判断它们属于哪个项目。没有依据时它会如实说明：所有项目共用的 PostgreSQL 服务器会保持未归属。

<table>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/ports-dark.png"><img src="../images/ports-light.png" width="420" alt="Ports 页面列出每个监听端口及其项目、组件和进程"></picture><br><sub><b>端口：</b>看看 3000 端口上是哪个项目</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/palette-dark.png"><img src="../images/palette-light.png" width="420" alt="命令面板可以找到项目以及能对它执行的所有操作"></picture><br><sub><b>⌘K：</b>查找任何项目、端口或操作</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/profiles-dark.png"><img src="../images/profiles-light.png" width="420" alt="Restart 菜单提供主命令、两个启动配置和空闲端口"></picture><br><sub><b>启动配置：</b>重启一条命令，或同时重启多条</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/tray-dark.png"><img src="../images/tray-light.png" width="420" alt="菜单栏面板可搜索运行中的项目、端口和隧道"></picture><br><sub><b>菜单栏：</b>不离开编辑器就能打开、重启或停止</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/tunnels-dark.png"><img src="../images/tunnels-light.png" width="420" alt="Tunnels 页面列出每个隧道的地址、谁可以打开、二维码和日志"></picture><br><sub><b>隧道：</b>每个地址，以及谁可以打开</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/share-dark.png"><img src="../images/share-light.png" width="420" alt="分享窗口提供 Cloudflare Quick Tunnel、Tailscale Serve 和 Tailscale Funnel"></picture><br><sub><b>分享：</b>为端口生成私有或公开链接</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/remotes-dark.png"><img src="../images/remotes-light.png" width="420" alt="侧边栏上方的设备切换菜单列出这台 Mac 和两台服务器，旁边是服务器上的一个项目及其地址、容器和进程"></picture><br><sub><b>远程服务器：</b>一键查看服务器上的项目</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/agents-dark.png"><img src="../images/agents-light.png" width="420" alt="Agent access 设置：Off、Read 或 Control，以及用于连接 Claude Code 的命令"></picture><br><sub><b>智能体访问：</b>决定编程智能体可以做什么</sub></td>
  </tr>
</table>

<p align="center"><sub>图片展示的是应用的真实界面，其中的项目是虚构的。应用界面为英文。</sub></p>

## 功能

- **自动发现项目：** 无需任何设置。窗口可见时，LocalDeck 大约每两秒检查一次本地进程和监听端口，在后台时检查得更少
- **一个组件，而不是四个进程：** `bun → sh → vite → esbuild` 只占一行，并显示 CPU、内存和端口
- **知道谁占用了 3000 端口：** Ports 页面列出每个监听中的 TCP 端口及其项目、组件和进程
- **启动、重启和停止：** 可以在项目页面、命令面板或托盘中操作。Stop 始终让进程正常退出，Force Stop 是单独的一步，并会先询问
- **启动配置：** 同时启动 Web 应用、API 和 worker；其中一个无法启动时，全部都不运行
- **空闲端口：** 端口被占用时，在下一个空闲端口上启动项目
- **用链接分享端口：** 仅限你自己的 Tailscale 网络访问，或通过 Cloudflare 或 Tailscale 公开。Cloudflare 链接还可以只对受邀邮箱开放。每个分享都有地址、二维码和日志，退出 LocalDeck 时分享随之结束
- **运行你已有的隧道：** 找到你的 Cloudflare 命名隧道（named tunnel），并启动或停止它们。在 LocalDeck 之外启动的隧道也会列出，停止之前会先询问
- **也能查看你的服务器：** 从 SSH 配置中添加一台 Linux 服务器，然后在侧边栏顶部切换过去。你可以看到它的项目、容器、端口和 Tailscale 地址，以及哪些地址背后没有任何服务。不会在服务器上安装或更改任何东西
- **回答编程智能体的问题：** [MCP 服务器](#供编程智能体使用)会告诉 Claude Code 等智能体，这台电脑和你的服务器上哪个项目在用哪个端口。如果你允许，它们还可以启动、重启和停止项目
- **在菜单栏中操作：** 在 macOS 上，可以通过面板查找并操作项目、端口和隧道，无需打开窗口
- **打开你需要的东西：** 项目的地址、文件夹、编辑器或终端，可以按项目选择，也可以统一设置
- **出问题时通知你：** 崩溃、端口冲突和组件消失时发送通知，还可以开启自动重启，尝试五次后停止
- **会记住：** 已停止的项目、置顶、你起的名称以及最近 500 条事件

## 安装

从[最新版本](https://github.com/EnesDemir143/localdeck/releases/latest)下载 macOS 版 LocalDeck。

| 系统 | 文件 | 状态 |
| --- | --- | --- |
| macOS | `.dmg` | 已在 Apple Silicon 上构建并使用。Intel 应该可以运行，但尚未测试 |
| Linux（X11 或 Wayland） | – | 请按下面的步骤从源代码构建。尚未在真实桌面上使用 |
| Windows | – | 不支持 |

这个 fork 只发布 macOS 安装包。[aliyilmazco/localdeck 的安装包](https://github.com/aliyilmazco/localdeck/releases)也有 Linux 版，但不包含隧道功能。

应用未经 Apple 公证，因此 macOS 首次打开时会拦截。请先打开一次，然后选择“系统设置 → 隐私与安全性 → 仍要打开”。

如果想自己构建，需要 [Bun](https://bun.sh) 1.2 或更高版本、稳定版 [Rust](https://rustup.rs)，以及 [Tauri 要求的系统软件包](https://v2.tauri.app/start/prerequisites/)：

```bash
git clone https://github.com/EnesDemir143/localdeck.git
cd localdeck
bun install
bun run tauri build
```

应用位于 `src-tauri/target/release/bundle/`。首次构建需要几分钟。如果只想试用而不打包，请运行 `bun run tauri dev`。

### 分享需要什么

分享功能使用你自己安装的命令行工具，两个都是可选的。LocalDeck 不会安装任何东西，也不会替你登录。如果缺少工具或工具尚未登录，它会告诉你。

| 工具 | 用途 |
| --- | --- |
| [`cloudflared`](https://developers.cloudflare.com/tunnel/downloads/) | 无需账号的公开链接（Quick Tunnel）、仅限受邀邮箱的链接（2026.9.2 或更高版本），以及你已有的命名隧道 |
| [`tailscale`](https://tailscale.com/download) | 只有你的 Tailscale 网络能打开的链接（Serve），以及公开链接（Funnel） |

### 远程服务器需要什么

一台运行 Linux、并且你已经能用 `ssh` 和密钥登录的服务器。在侧边栏顶部的菜单中选择 **Add remote…**，然后从 SSH 配置中选一台主机，或输入 `user@host`。如果 `ssh` 会提问，例如是否信任新服务器，请先在终端中连接一次。

LocalDeck 只在你查看服务器时读取它的信息，使用的是你连接时的用户身份。该用户无权查看的内容，例如其他用户的进程，不会显示。容器通过 Docker 或 Podman 查找，地址通过 Tailscale Serve 和 Funnel 查找。

## 供编程智能体使用

LocalDeck 内置了 [MCP](https://modelcontextprotocol.io) 服务器。它默认关闭，需要你在 **Settings → Agent access** 中开启，那里也有适用于你的智能体的命令。在 macOS 上使用 Claude Code 时：

```bash
claude mcp add localdeck -- /Applications/LocalDeck.app/Contents/MacOS/localdeck mcp
```

| 访问级别 | 智能体可以做什么 |
| --- | --- |
| Off | 什么都不能做 |
| Read | 查看项目、端口、隧道和远程服务器，查找空闲端口，以及读取由 LocalDeck 启动的项目的输出 |
| Control | 还可以启动、重启和停止这台电脑上的项目 |

智能体永远不能强制结束进程、打开隧道、更改设置、运行自己的命令，也不能更改服务器上的任何内容。LocalDeck 必须处于运行状态，并且只有你自己用户账户下的程序才能连接。

## 快捷键

| 操作 | macOS | Linux |
| --- | --- | --- |
| 查找任何项目、端口或操作 | `⌘K` | `Ctrl+K` |
| 搜索侧边栏；打开端口页面时搜索端口 | `⌘F` | `Ctrl+F` |
| 打开前九个项目中的一个 | `⌘1` – `⌘9` | `Ctrl+1` – `Ctrl+9` |
| 打开设置 | `⌘,` | `Ctrl+,` |

你还可以在设置中选择一个全局快捷键，从任何应用中打开命令面板。

## 能识别什么

项目是指运行中的进程上方最近的 Git 根目录、workspace 根目录或清单文件。不需要配置文件。

| | |
| --- | --- |
| **技术栈** | Next.js、Nuxt、Astro、Remix、SvelteKit、React、Vue、Svelte、Vite、NestJS、Laravel、Django、FastAPI、Flask、Tauri、Bun、Node.js、Deno、TypeScript、Rust、PHP、Python、Go、Docker |
| **启动命令** | `package.json` 脚本（Bun、pnpm、Yarn、npm）、Makefile、justfile、Composer、Cargo、Docker Compose、Python 脚本（uv、Poetry） |
| **编辑器** | VS Code、Cursor、Zed、WebStorm、IntelliJ IDEA、PhpStorm、PyCharm、RustRover、GoLand |
| **终端** | macOS 上的 Terminal、iTerm2、Warp、Ghostty、kitty、Alacritty 和 WezTerm，以及 Linux 上的常见终端 |

## 隐私

- 没有账号，没有遥测，也没有 LocalDeck 服务器。LocalDeck 自身只向你自己电脑上已经打开的端口发送请求，用来判断对方是否使用 HTTP。
- 分享端口时，它的流量会经过 Cloudflare 或 Tailscale。只有在你启动分享后才会这样。任何拿到公开链接的人都能打开它。
- 只有在 Tunnels 页面打开时，才会向 Cloudflare 查询你的命名隧道。
- 只有在你查看已添加的服务器，或智能体发出请求时，LocalDeck 才会连接它。LocalDeck 使用你自己的 `ssh` 和密钥，只保存服务器的地址和名称。
- 你连接的智能体能看到其访问级别允许的内容，并会把这些内容传给它自己的 AI 服务。其中绝不包含进程的命令行。
- 项目、设置、服务器和历史记录保存在你电脑上的一个 SQLite 文件中。CPU、内存和进程数据从不写入磁盘。
- 由 LocalDeck 启动的项目，其输出保存在只有你能读取的文件中，直到该项目下次启动。超过 5 MB 时会被截断。
- 命令来自项目自身的文件，运行时不经过 shell。导入的备份无法添加命令。

## 限制

- 系统会隐藏其他用户进程的部分信息。LocalDeck 会把它们标为访问受限，不做猜测。
- Stop 会请求每个组件退出。如果有组件没有退出，是否强制结束由你决定。
- 退出 LocalDeck 后，由它启动的项目会继续运行，分享和隧道则会结束。如果 LocalDeck 是被强制结束的，它们可能仍然开着；下次启动时，会显示为在 LocalDeck 之外启动。
- Cloudflare Quick Tunnel 不保证可用性，不支持 server-sent events，最多同时处理 200 个请求。
- 通过 Tailscale Serve 和 Funnel 分享的功能尚未在真实的 Tailscale 网络中试用过。
- 远程服务器仅支持 Linux，而且只能查看：无法在上面启动或停止任何东西。
- 在 Linux 上，托盘图标取决于桌面环境。没有托盘时，关闭窗口就会退出应用。
- LocalDeck 不是 Docker 管理器、服务器面板，也不是终端。它只显示由它启动的隧道的日志。

## 文档

| 指南（英文） | 内容 |
| --- | --- |
| [开发](../development.md) | 环境准备、测试、项目结构和工作原理 |
| [产品愿景](../product/01-product-vision.md) | 要解决的问题、用户和原则 |
| [识别机制](../engine/01-discovery-and-classification.md) | 如何判断项目、组件和端口 |
| [架构](../architecture/01-system-architecture.md) | Rust 负责什么，React 显示什么 |
| [安全与性能](../quality/02-security-and-performance.md) | 进程安全、探测规则和资源限制 |

## 致谢

LocalDeck 由 [Ogün Baysal](https://github.com/ogunbaysal/localdeck) 发起，并由 [aliyilmazco](https://github.com/aliyilmazco/localdeck) 在其 fork 中继续开发。本仓库是后者的 fork，增加了隧道功能。

读取 `cloudflared` 配置和输出的部分，以及菜单栏面板的布局，改编自 [PortKiller](https://github.com/productdevbook/port-killer)。

## 许可证

[MIT](../../LICENSE)。第三方作品的声明见 [THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md)。
