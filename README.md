<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/logo-dark.svg"><img src="docs/images/logo-light.svg" width="112" alt="LocalDeck"></picture>
</p>

<h1 align="center">LocalDeck</h1>

<p align="center">
  <b>See and control every project running on your machine.</b><br>
  A desktop app that turns loose processes and ports into projects.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/macOS%20%7C%20Linux-0F172A" alt="macOS | Linux">
  <a href="https://v2.tauri.app"><img src="https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&amp;logoColor=white" alt="Tauri 2"></a>
  <img src="https://img.shields.io/badge/Rust-stable-B7410E?logo=rust&amp;logoColor=white" alt="Rust">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-green" alt="MIT"></a>
</p>

<p align="center">
  <b>English</b> ·
  <a href="docs/i18n/README.tr.md">Türkçe</a> ·
  <a href="docs/i18n/README.es.md">Español</a> ·
  <a href="docs/i18n/README.de.md">Deutsch</a> ·
  <a href="docs/i18n/README.fr.md">Français</a> ·
  <a href="docs/i18n/README.pt-BR.md">Português (Brasil)</a> ·
  <a href="docs/i18n/README.ru.md">Русский</a> ·
  <a href="docs/i18n/README.zh-CN.md">简体中文</a> ·
  <a href="docs/i18n/README.ja.md">日本語</a> ·
  <a href="docs/i18n/README.ko.md">한국어</a>
</p>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/hero-dark.png"><img src="docs/images/hero-light.png" width="840" alt="The LocalDeck window: running and stopped projects in the sidebar, and the page of a project with its CPU, memory, address, ports and components"></picture>
</p>

<p align="center">
  <a href="#features">Features</a> ·
  <a href="#install">Install</a> ·
  <a href="#updates">Updates</a> ·
  <a href="#shortcuts">Shortcuts</a> ·
  <a href="#what-it-recognises">What it recognises</a> ·
  <a href="#privacy">Privacy</a> ·
  <a href="#limits">Limits</a> ·
  <a href="#documentation">Documentation</a>
</p>

Start a dev server and LocalDeck finds it. It puts the processes and ports that belong together under one project, shows what they cost, and remembers the project after it stops. You can open, start, restart or stop it without looking for the right terminal tab.

Need to show it to someone? Give a port a link: private on your Tailscale network, public through Cloudflare, or on your own domain behind Cloudflare Access. See every open tunnel in one place.

Some of your projects run on a server? Add it over SSH and switch to it like to another device; start, stop and restart what the server allows, read its logs, and share its ports. And if you let it, your coding agent can ask LocalDeck what runs where instead of guessing.

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/how-it-works-dark.svg"><img src="docs/images/how-it-works-light.svg" width="840" alt="Seven unrelated processes become one project with a web, an API and a worker component, while PostgreSQL stays unassigned"></picture>
</p>

Your system knows PIDs and sockets. LocalDeck works out which project they belong to from the process tree, the working folder and the project's own files. Without evidence it says so: a PostgreSQL server that every project uses stays unassigned.

<table>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/ports-dark.png"><img src="docs/images/ports-light.png" width="420" alt="The Ports page lists every listening port with its project, component and process"></picture><br><sub><b>Ports:</b> see which project is on port 3000</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/palette-dark.png"><img src="docs/images/palette-light.png" width="420" alt="The command palette finds a project and everything that can be done with it"></picture><br><sub><b>⌘K:</b> find any project, port or action</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/profiles-dark.png"><img src="docs/images/profiles-light.png" width="420" alt="The Restart menu offers the primary command, two launch profiles and a free port"></picture><br><sub><b>Launch profiles:</b> restart one command or several together</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/tray-dark.png"><img src="docs/images/tray-light.png" width="420" alt="The menu bar panel searches running projects, ports and tunnels"></picture><br><sub><b>Menu bar:</b> open, restart or stop without leaving your editor</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/tunnels-dark.png"><img src="docs/images/tunnels-light.png" width="420" alt="The Tunnels page lists every tunnel with its address, who can open it, its QR code and its log"></picture><br><sub><b>Tunnels:</b> every address, and who can open it</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/share-dark.png"><img src="docs/images/share-light.png" width="420" alt="The Share dialog offers a Cloudflare Quick Tunnel, an address on your own domain, Tailscale Serve and Tailscale Funnel"></picture><br><sub><b>Share:</b> give a port a link, private or public</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/remotes-dark.png"><img src="docs/images/remotes-light.png" width="420" alt="The page of the Storefront project on a server called studio: its address, services, status, CPU, memory, and actions to restart, stop, share and read logs"></picture><br><sub><b>Remotes:</b> the projects on your servers, a click away</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/agents-dark.png"><img src="docs/images/agents-light.png" width="420" alt="The Agent access settings: off, read or control, and the command that connects Claude Code"></picture><br><sub><b>Agent access:</b> decide what coding agents may do</sub></td>
  </tr>
</table>

<p align="center"><sub>The pictures show the app's own interface with made-up projects.</sub></p>

## Features

- **Finds projects by itself:** there is nothing to set up. LocalDeck looks at local processes and listening ports about every two seconds while its window is visible, and less often in the background
- **One component, not four processes:** `bun → sh → vite → esbuild` is one row, with its CPU, memory and port
- **Knows who is on port 3000:** the Ports page lists every listening TCP port with its project, component and process
- **Start, restart and stop:** from the project page, the command palette or the tray. Stop is always graceful, and Force Stop is a separate step that asks first
- **Launch profiles:** start the web app, the API and the worker together, or none of them if one cannot be launched
- **Free ports:** when a port is taken, start the project on the next free one
- **Shares a port with a link:** private on your Tailscale network, public through Cloudflare or Tailscale, or on your own domain behind Cloudflare Access. A Cloudflare link can also be limited to invited emails. Every share has an address, a QR code and a log. A share on this computer ends when LocalDeck quits; on a server, Serve and Funnel stay until you stop them
- **Runs the tunnels you already have:** finds your Cloudflare named tunnels, and starts and stops them. Tunnels started outside LocalDeck are listed too, and it asks before it stops one. Named tunnels set up on a server can be run there
- **Works on your servers too:** add a Linux server from your SSH config and switch to it at the top of the sidebar. You see its projects, containers, ports and addresses, start, stop and restart what the account may, read logs, and see what was done. Nothing is installed on the server, and LocalDeck never uses `sudo`
- **Updates itself:** says when a new version is out and installs it after you agree. macOS and the AppImage replace themselves; a `.deb` leads to the release page
- **Controls Linux services and containers:** on Linux, a Services page lists systemd services, Docker and Podman containers, and starts, stops or restarts what your account may. Not on macOS
- **Answers your coding agent:** an [MCP server](#for-coding-agents) tells Claude Code and others which project is on which port, here and on your servers. If you allow it, they can also start, restart and stop projects, and on a server do only what you turn on for that server
- **Works from the menu bar:** on macOS, a panel finds projects, ports and tunnels and acts on them without opening the window
- **Opens the right thing:** the project's address, folder, editor or terminal, with a choice per project or for all of them
- **Tells you when something breaks:** notifications for crashes, port conflicts and lost components, and an optional auto-restart that gives up after five attempts
- **Remembers:** stopped projects, pins, your own names and the last 500 events

## Install

Download LocalDeck for macOS and Linux from the [latest release](https://github.com/EnesDemir143/localdeck/releases/latest).

| System | File | Status |
| --- | --- | --- |
| macOS (Apple Silicon and Intel) | `.dmg` | One universal download. Used on Apple Silicon; Intel has not been tried |
| Linux (x86-64) | `.deb`, `.AppImage` | Both were opened in the release workflow on Ubuntu 22.04. Other distributions and Wayland have not been tried |
| Windows | – | Not supported |

The `.deb` is for Debian and Ubuntu. The AppImage is for other distributions and needs FUSE, or run it with `--appimage-extract-and-run`.

macOS blocks the app the first time, because it is not notarized by Apple. Open it once, then choose **System Settings → Privacy & Security → Open Anyway**.

To build it yourself, you need [Bun](https://bun.sh) 1.2 or newer, stable [Rust](https://rustup.rs) and [the system packages Tauri asks for](https://v2.tauri.app/start/prerequisites/):

```bash
git clone https://github.com/EnesDemir143/localdeck.git
cd localdeck
bun install
bun run tauri build
```

The app is in `src-tauri/target/release/bundle/`. The first build takes a few minutes. To try LocalDeck without packaging it, run `bun run tauri dev`.

### What sharing needs

Sharing uses command-line tools you install yourself. Both are optional. LocalDeck installs neither. If a tool is missing or signed out, it says so; where it can sign in, it opens the tool's own sign-in page in your browser after you click, and waits until you finish or cancel.

| Tool | What it is for |
| --- | --- |
| [`cloudflared`](https://developers.cloudflare.com/tunnel/downloads/) | Public links without an account (Quick Tunnel), links for invited emails (2026.9.2 or newer), your existing named tunnels, and an address on your own domain in your Cloudflare account |
| [`tailscale`](https://tailscale.com/download) | Links only your Tailscale network can open (Serve), and public links (Funnel) |

### What remotes need

A Linux server you can already reach with `ssh` and a key that needs no prompt. Choose **Add remote…** at the top of the sidebar, and pick a host from your SSH config or type `user@host`. If `ssh` would ask a question, such as whether to trust a new server, connect once in a terminal first.

LocalDeck connects as your own account, never uses `sudo`, and installs nothing on the server. What the account may not see stays hidden, and what it may not control is shown with the reason and, where there is one, the command to run there. Control uses the tools already installed: systemd and its journal, Docker or Podman, Tailscale and `cloudflared`. Starting a project needs a systemd user manager that stays after logout (`loginctl enable-linger <user>`); Tailscale Serve and Funnel need `tailscale set --operator=<user>`. A project started by hand is only shown.

## Updates

LocalDeck asks GitHub once a day whether a newer version exists. You can switch that off, check by hand and see the current version in **Settings → About**. When a version is offered, a chip above Settings opens its notes; nothing is downloaded or installed until you choose Update. The download is verified against LocalDeck's signature before it is installed, and the app restarts when you agree.

On macOS and in the AppImage, LocalDeck replaces itself. A `.deb` installation and one built from source are not changed by the app: they show the new version and open its release page. LocalDeck never asks for an administrator's password. Keep the app where you may write; one that cannot replace itself says so. Version 0.3.0 had no updater, so 0.4.0 is installed by hand once; after that, updates arrive in the app.

The macOS app is not signed with an Apple developer certificate. After an update, macOS may ask again for folder access.

## For coding agents

LocalDeck has a built-in [MCP](https://modelcontextprotocol.io) server. It is off until you turn it on in **Settings → Agent access**, where you also find the command for your agent. For Claude Code on macOS:

```bash
claude mcp add localdeck -- /Applications/LocalDeck.app/Contents/MacOS/localdeck mcp
```

| Access | What an agent can do |
| --- | --- |
| Off | Nothing |
| Read | See projects, ports, tunnels and remotes, find a free port, and read the output of projects started from LocalDeck |
| Control | Also start, restart and stop projects on this machine |

On a server, viewing its projects, ports, services and tunnels, and asking for a free port, stays under Read. Reading logs, starting or stopping anything, opening a port here through SSH, or running a tunnel needs **Settings → Agent access** on Control and the matching switch under **Remote settings → Agent permissions**, all off by default: Read logs; Start, stop and restart; SSH port forwarding; Private tunnels; Public exposure. Turning Public exposure on asks once.

An agent can never force-kill a process, change settings, run a command of its own, or open a tunnel on this computer. On a server it can do only what you turned on there, and only what the account may. LocalDeck has to be running, and only programs of your own user account can connect.

## Shortcuts

| Action | macOS | Linux |
| --- | --- | --- |
| Find any project, port or action | `⌘K` | `Ctrl+K` |
| Search the sidebar, or the ports while they are open | `⌘F` | `Ctrl+F` |
| Open one of the first nine projects | `⌘1` – `⌘9` | `Ctrl+1` – `Ctrl+9` |
| Open Settings | `⌘,` | `Ctrl+,` |

In Settings you can also choose a system-wide shortcut that opens the command palette from any app.

## What it recognises

A project is the nearest Git root, workspace root or manifest above a running process. No configuration file is needed.

| | |
| --- | --- |
| **Stacks** | Next.js, Nuxt, Astro, Remix, SvelteKit, React, Vue, Svelte, Vite, NestJS, Laravel, Django, FastAPI, Flask, Tauri, Bun, Node.js, Deno, TypeScript, Rust, PHP, Python, Go, Docker |
| **Start commands** | `package.json` scripts (Bun, pnpm, Yarn, npm), Makefile, justfile, Composer, Cargo, Docker Compose, Python scripts (uv, Poetry) |
| **Editors** | VS Code, Cursor, Zed, WebStorm, IntelliJ IDEA, PhpStorm, PyCharm, RustRover, GoLand |
| **Terminals** | Terminal, iTerm2, Warp, Ghostty, kitty, Alacritty and WezTerm on macOS, and the common ones on Linux |

## Privacy

- There is no account, no telemetry and no LocalDeck server. On its own, LocalDeck sends requests only to ports that are already open on your own machine, to see whether they speak HTTP, and — while automatic checks are on — asks GitHub once a day whether a newer version exists
- An update is downloaded only after you agree, from this repository's release on GitHub, and is checked against LocalDeck's signature before it is installed. A `.deb` opens the release page instead
- Sharing a port sends its traffic through Cloudflare or Tailscale. That happens only when you start it. An own domain is checked without signing in, to see whether Cloudflare Access protects it, and while it is shared; Cloudflare and Tailscale are signed in only from your click, in your browser. Anyone who has a public link can open it
- Your named tunnels are looked up at Cloudflare only while the Tunnels page is open. Your own domain is created only when you ask for it
- A server you added is contacted only while you look at it, or when you or an agent ask it to do something. LocalDeck uses your own `ssh` and keys, and keeps what you decided about the server and its projects, what it did there and the addresses it published, not keys or passwords
- An agent you connect sees what its access level allows, and passes it to its own AI service. Command lines are never included. Names and logs can still hold secrets: known kinds are removed, but not every secret can be caught
- Projects, settings, servers, your decisions about their projects, activity and tunnel addresses are kept in a SQLite file on your computer. CPU, memory, process and server snapshots are never written to disk
- The output of a project started from LocalDeck is kept in a file only you can read, until its next start. Above 5 MB it is cut. Logs of tunnels and services are shown bounded and are not written to disk
- Commands come from your project's own files and run without a shell. An imported backup cannot add a command.

## Limits

- The system hides some details of other users' processes. LocalDeck marks them as limited access and does not guess.
- Stop asks every component to quit. If one survives, forcing it is your decision. On a server, Force stop is separate and separately confirmed.
- Projects started from LocalDeck keep running after you quit it. Shares and tunnels on this computer end with it, except the DNS record of an own domain, which stays in your Cloudflare account. On a server, Tailscale Serve and Funnel stay until you stop them; a quick tunnel there ends with LocalDeck. If LocalDeck is killed instead of quit, open shares can stay open; the next launch lists them as started outside LocalDeck.
- A Cloudflare Quick Tunnel has no uptime promise, does not carry server-sent events and handles 200 requests at once.
- Sharing through Tailscale Serve and Funnel has not been tried on a live Tailscale network yet. Own-domain sharing checks Cloudflare Access when it starts and while it runs.
- On a server, LocalDeck can start, stop and restart only what it can identify: a project with a start command or launch profiles, containers and systemd units. A process started by hand is shown read-only. It never uses `sudo`; system services only where polkit already allows them without a password.
- On Linux, the Services page controls systemd user services and Docker or Podman containers your account may use. System services only where polkit already allows them without a password.
- Logs can contain secrets. Known kinds are removed from project, service and tunnel logs, but that can't catch every secret.
- On Linux the tray icon depends on the desktop environment. Without one, closing the window quits the app.
- LocalDeck is not a terminal, a full Docker manager or a server administration panel. It controls the services and containers it can identify with the tools already on the machine and shows their logs and its tunnels' logs, not arbitrary files. It has no remote shell.

## Documentation

| Guide | What it covers |
| --- | --- |
| [Development](docs/development.md) | setup, tests, project layout and how it works |
| [Product vision](docs/product/01-product-vision.md) | the problem, the users and the principles |
| [Discovery](docs/engine/01-discovery-and-classification.md) | how projects, components and ports are worked out |
| [Architecture](docs/architecture/01-system-architecture.md) | what Rust owns and what React shows |
| [Security and performance](docs/quality/02-security-and-performance.md) | process safety, probing rules and resource limits |
| [Testing](docs/quality/01-testing-and-acceptance.md) | what the stand-ins and tests cover |
| [Platform](docs/platform/01-macos-linux.md) | macOS and Linux differences, packages and updates |

## Credits

LocalDeck was started by [Ogün Baysal](https://github.com/ogunbaysal/localdeck) and developed further in the fork by [aliyilmazco](https://github.com/aliyilmazco/localdeck). This repository is a fork of that one and adds tunnels.

Reading `cloudflared`'s configuration and output, and the layout of the menu-bar panel, are adapted from [PortKiller](https://github.com/productdevbook/port-killer).

## License

[MIT](LICENSE). Notices for work by others are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
