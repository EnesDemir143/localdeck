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
  <a href="#更新">更新</a> ·
  <a href="#快捷键">快捷键</a> ·
  <a href="#能识别什么">能识别什么</a> ·
  <a href="#隐私">隐私</a> ·
  <a href="#限制">限制</a> ·
  <a href="#文档">文档</a>
</p>

启动一个开发服务器，LocalDeck 就会找到它。它把属于同一项目的进程和端口归到一起，显示资源占用，并在项目停止后继续记住它。你可以直接打开、启动、重启或停止项目，不用再去找对应的终端标签页。

想给别人看？为端口生成一个链接：仅限你的 Tailscale 网络访问、通过 Cloudflare 公开，或放在 Cloudflare Access 保护下的自有域名上。在一处查看所有打开的隧道。

有些项目运行在服务器上？通过 SSH 添加这台服务器，就能像切换设备一样切换过去；在服务器允许的范围内启动、停止或重启项目，读取日志并分享端口。如果你允许，编程智能体还可以直接向 LocalDeck 查询什么在哪里运行，不必去猜。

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
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/share-dark.png"><img src="../images/share-light.png" width="420" alt="分享窗口提供 Cloudflare Quick Tunnel、自有域名上的地址、Tailscale Serve 和 Tailscale Funnel"></picture><br><sub><b>分享：</b>为端口生成私有或公开链接</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/remotes-dark.png"><img src="../images/remotes-light.png" width="420" alt="studio 服务器上 Storefront 项目的页面：地址、服务、状态、CPU、内存，以及重启、停止、分享和读取日志的操作"></picture><br><sub><b>远程服务器：</b>一键查看服务器上的项目</sub></td>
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
- **用链接分享端口：** 仅限你自己的 Tailscale 网络、通过 Cloudflare 或 Tailscale 公开，或放在 Cloudflare Access 保护下的自有域名上。Cloudflare 链接还可以只对受邀邮箱开放。每个分享都有地址、二维码和日志。这台电脑上的分享在退出 LocalDeck 时结束；服务器上的 Serve 和 Funnel 会一直保留，直到你停止它们
- **运行你已有的隧道：** 找到你的 Cloudflare 命名隧道（named tunnel），并启动或停止它们。在 LocalDeck 之外启动的隧道也会列出，停止之前会先询问。在服务器上配置好的命名隧道可以在那里启动
- **也能在你的服务器上工作：** 从 SSH 配置中添加一台 Linux 服务器，然后在侧边栏顶部切换过去。你可以看到它的项目、容器、端口和地址，在账户权限允许的范围内启动、停止或重启，读取日志并查看做过什么。服务器上不会安装任何东西，LocalDeck 也从不使用 `sudo`
- **自动更新：** 有新版本时通知你，并在你同意后安装。macOS 和 AppImage 会替换自身；`.deb` 会打开版本发布页面
- **管理 Linux 服务和容器：** 在 Linux 上，Services 页面列出 systemd 服务以及 Docker 和 Podman 容器，并在账户权限允许的范围内启动、停止或重启。macOS 上没有此页面
- **回答编程智能体的问题：** [MCP 服务器](#供编程智能体使用)会告诉 Claude Code 等智能体，这台电脑和你的服务器上哪个项目在用哪个端口。如果你允许，它们还可以启动、重启和停止项目，在服务器上只做你为该服务器开启的事情
- **在菜单栏中操作：** 在 macOS 上，可以通过面板查找并操作项目、端口和隧道，无需打开窗口
- **打开你需要的东西：** 项目的地址、文件夹、编辑器或终端，可以按项目选择，也可以统一设置
- **出问题时通知你：** 崩溃、端口冲突和组件消失时发送通知，还可以开启自动重启，尝试五次后停止
- **会记住：** 已停止的项目、置顶、你起的名称以及最近 500 条事件

## 安装

从[最新版本](https://github.com/EnesDemir143/localdeck/releases/latest)下载 macOS 和 Linux 版 LocalDeck。

| 系统 | 文件 | 状态 |
| --- | --- | --- |
| macOS（Apple Silicon 和 Intel） | `.dmg` | 一个通用下载包。已在 Apple Silicon 上使用；Intel 尚未测试 |
| Linux（x86-64） | `.deb`、`.AppImage` | 两者都在发布流程中于 Ubuntu 22.04 上打开过。其他发行版和 Wayland 尚未测试 |
| Windows | – | 不支持 |

`.deb` 适用于 Debian 和 Ubuntu。AppImage 适用于其他发行版，需要 FUSE，也可以使用 `--appimage-extract-and-run` 运行。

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

分享功能使用你自己安装的命令行工具，两个都是可选的。LocalDeck 不会安装其中任何一个。如果缺少工具或尚未登录，它会告诉你；可以登录时，它会在你点击后于浏览器中打开工具自己的登录页面，并等待你完成或取消。

| 工具 | 用途 |
| --- | --- |
| [`cloudflared`](https://developers.cloudflare.com/tunnel/downloads/) | 无需账号的公开链接（Quick Tunnel）、仅限受邀邮箱的链接（2026.9.2 或更高版本）、你已有的命名隧道，以及你的 Cloudflare 账户中自有域名上的一个地址 |
| [`tailscale`](https://tailscale.com/download) | 只有你的 Tailscale 网络能打开的链接（Serve），以及公开链接（Funnel） |

### 远程服务器需要什么

一台运行 Linux、并且你已经能用 `ssh` 和无需输入密码的密钥登录的服务器。在侧边栏顶部选择 **Add remote…**，然后从 SSH 配置中选一台主机，或输入 `user@host`。如果 `ssh` 会提问，例如是否信任新服务器，请先在终端中连接一次。

LocalDeck 使用你自己的账户连接，从不使用 `sudo`，也不会在服务器上安装任何东西。账户看不到的内容会保持隐藏，账户不能控制的操作会显示原因，并在有可用命令时显示要在服务器上运行的命令。控制功能使用服务器上已经安装的工具：systemd 及其日志、Docker 或 Podman、Tailscale 和 `cloudflared`。启动项目需要 systemd 用户服务管理器在退出登录后仍然运行（`loginctl enable-linger <user>`）；Tailscale Serve 和 Funnel 需要 `tailscale set --operator=<user>`。手动启动的项目只会显示。

## 更新

LocalDeck 每天向 GitHub 询问一次是否有新版本。你可以在 **Settings → About** 中关闭此检查、手动检查并查看当前版本。有可用版本时，Settings 上方会出现一个入口，打开后显示更新说明；在你选择 Update 之前，不会下载或安装任何东西。安装前会使用 LocalDeck 的签名验证下载内容，你同意后应用会重启。

在 macOS 和 AppImage 上，LocalDeck 会替换自身。`.deb` 安装和从源代码构建的版本不会被应用更改：它们会显示新版本并打开其发布页面。LocalDeck 从不要求管理员密码。请把应用放在你有写入权限的位置；无法替换自身的应用会说明原因。0.3.0 没有更新功能，因此 0.4.0 需要手动安装一次；此后更新会在应用内完成。

macOS 应用没有 Apple 开发者证书签名。更新后，macOS 可能会再次请求文件夹访问权限。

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

在服务器上，查看其项目、端口、服务和隧道以及查询空闲端口仍属于 Read。读取日志、启动或停止任何内容、通过 SSH 在这里打开端口或运行隧道，需要 **Settings → Agent access** 为 Control，并打开 **Remote settings → Agent permissions** 中对应的开关；这些开关默认全部关闭：Read logs；Start, stop and restart；SSH port forwarding；Private tunnels；Public exposure。打开 Public exposure 时会询问一次。

智能体永远不能强制结束进程、更改设置、运行自己的命令，也不能在这台电脑上打开隧道。在服务器上，它只能做你开启的操作，并且必须符合账户权限。LocalDeck 必须处于运行状态，并且只有你自己用户账户下的程序才能连接。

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

- 没有账号，没有遥测，也没有 LocalDeck 服务器。LocalDeck 自身只向你自己电脑上已经打开的端口发送请求，用来判断对方是否使用 HTTP；在开启自动检查时，每天向 GitHub 询问一次是否有新版本。
- 只有在你同意后，才会从本仓库在 GitHub 上的发布页面下载更新，并在安装前使用 LocalDeck 的签名验证。`.deb` 则会打开版本发布页面。
- 分享端口时，它的流量会经过 Cloudflare 或 Tailscale。只有在你启动分享后才会这样。自有域名会在不登录的情况下被检查是否受 Cloudflare Access 保护，并在分享期间再次检查；Cloudflare 和 Tailscale 只在你点击后在浏览器中登录。任何拿到公开链接的人都能打开它。
- 只有在 Tunnels 页面打开时，才会向 Cloudflare 查询你的命名隧道。自有域名只有在你要求时才会创建。
- 只有在你查看已添加的服务器，或你或智能体要求它做某事时，LocalDeck 才会连接它。LocalDeck 使用你自己的 `ssh` 和密钥，保存你对服务器及其项目的决定、它在服务器上做过的事以及它发布的地址，不保存密钥或密码。
- 你连接的智能体能看到其访问级别允许的内容，并会把这些内容传给它自己的 AI 服务。其中绝不包含进程的命令行。名称和日志仍可能包含机密：已知类型会被移除，但无法捕获所有机密。
- 项目、设置、服务器、你对服务器项目的决定、活动记录和隧道地址保存在你电脑上的一个 SQLite 文件中。CPU、内存、进程和服务器快照从不写入磁盘。
- 由 LocalDeck 启动的项目，其输出保存在只有你能读取的文件中，直到该项目下次启动。超过 5 MB 时会被截断。隧道和服务的日志会限制长度并只在内存中显示，不写入磁盘。
- 命令来自项目自身的文件，运行时不经过 shell。导入的备份无法添加命令。

## 限制

- 系统会隐藏其他用户进程的部分信息。LocalDeck 会把它们标为访问受限，不做猜测。
- Stop 会请求每个组件退出。如果有组件没有退出，是否强制结束由你决定。在服务器上，Force stop 是单独的一步，并单独确认。
- 退出 LocalDeck 后，由它启动的项目会继续运行。这台电脑上的分享和隧道会随之结束，但自有域名的 DNS 记录会保留在你的 Cloudflare 账户中。服务器上的 Tailscale Serve 和 Funnel 会一直保留，直到你停止它们；那里的 Quick Tunnel 会随 LocalDeck 结束。如果 LocalDeck 是被强制结束的，分享可能仍然开着；下次启动时，会显示为在 LocalDeck 之外启动。
- Cloudflare Quick Tunnel 不保证可用性，不支持 server-sent events，最多同时处理 200 个请求。
- 通过 Tailscale Serve 和 Funnel 分享的功能尚未在真实的 Tailscale 网络中试用过。对于自有域名，LocalDeck 会在启动时和分享期间检查 Cloudflare Access。
- 在服务器上，LocalDeck 只能启动、停止和重启它能识别的对象：有启动命令或启动配置的项目、容器和 systemd 服务。手动启动的进程只能只读查看。它从不使用 `sudo`；只有 polkit 已经允许该账户无需密码操作时，才能控制系统服务。
- 在 Linux 上，Services 页面控制你的账户有权使用的 systemd 用户服务和 Docker 或 Podman 容器。只有 polkit 已经允许无需密码操作时，才能控制系统服务。
- 日志可能包含机密。已知类型会从项目、服务和隧道日志中移除，但无法捕获所有机密。
- 在 Linux 上，托盘图标取决于桌面环境。没有托盘时，关闭窗口就会退出应用。
- LocalDeck 不是终端、完整的 Docker 管理器，也不是服务器管理面板。它只使用已经安装的工具控制能识别的服务和容器，并显示它们的日志及自身隧道的日志，不显示任意文件。它没有远程 shell。

## 文档

| 指南（英文） | 内容 |
| --- | --- |
| [开发](../development.md) | 环境准备、测试、项目结构和工作原理 |
| [产品愿景](../product/01-product-vision.md) | 要解决的问题、用户和原则 |
| [识别机制](../engine/01-discovery-and-classification.md) | 如何判断项目、组件和端口 |
| [架构](../architecture/01-system-architecture.md) | Rust 负责什么，React 显示什么 |
| [安全与性能](../quality/02-security-and-performance.md) | 进程安全、探测规则和资源限制 |
| [测试](../quality/01-testing-and-acceptance.md) | 替身工具和测试覆盖了什么 |
| [平台](../platform/01-macos-linux.md) | macOS 与 Linux 的差异、安装包和更新 |

## 致谢

LocalDeck 由 [Ogün Baysal](https://github.com/ogunbaysal/localdeck) 发起，并由 [aliyilmazco](https://github.com/aliyilmazco/localdeck) 在其 fork 中继续开发。本仓库是后者的 fork，增加了隧道功能。

读取 `cloudflared` 配置和输出的部分，以及菜单栏面板的布局，改编自 [PortKiller](https://github.com/productdevbook/port-killer)。

## 许可证

[MIT](../../LICENSE)。第三方作品的声明见 [THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md)。
