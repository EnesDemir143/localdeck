# Development

Everything needed to build LocalDeck from source, test it and change it. The design documents are listed in [`docs/README.md`](README.md).

## Prerequisites

- [Bun](https://bun.sh) 1.2 or newer
- Rust, stable toolchain (developed against 1.99), via [rustup](https://rustup.rs)
- The system packages Tauri 2 needs:
  - **macOS:** Xcode Command Line Tools (`xcode-select --install`)
  - **Linux:** `webkit2gtk-4.1`, `libayatana-appindicator3`, `librsvg2`, `patchelf` and a C toolchain, as listed in the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/#linux)

## Run and build

```bash
bun install            # JavaScript dependencies
bun run tauri dev      # Vite and the native app with hot reload
bun run tauri build    # native bundle under src-tauri/target/release/bundle/
```

The first Rust build takes a few minutes.

### Trying agent access

Turn it on in Settings, then connect any MCP client to `src-tauri/target/debug/localdeck mcp`. The [MCP Inspector](https://github.com/modelcontextprotocol/inspector) shows every tool and answer. The development app and the installed one share one data folder, so only one of them can serve agents at a time.

### Trying tunnels

Tunnels use the tools on your machine. Neither is needed to build or test LocalDeck.

- **`cloudflared`:** `brew install cloudflared` on macOS, or one of [Cloudflare's downloads](https://developers.cloudflare.com/tunnel/downloads/). A Quick Tunnel needs no account.
- **`tailscale`:** from [tailscale.com/download](https://tailscale.com/download). Sign in and switch it on. The tailnet has to allow Serve and Funnel once; LocalDeck offers the page for it.

Share a throwaway server, not a project with real data: a public link is open to anyone.

## Tests and checks

```bash
bun run build                                                    # tsc and vite build
bun test                                                         # frontend behaviour (Bun, happy-dom, Testing Library)
cargo fmt --check --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml                  # engine, persistence, platform and services
```

The Rust tests build their own fixture projects in temporary folders (spaces, non-ASCII paths, Git worktrees, monorepos, Tauri layouts) and never read your real home folder. A few service tests start short-lived `sleep` and `sh` processes to exercise real signals and managed start and stop.

The remote tests in `src-tauri/tests/remotes.rs` use a stand-in `ssh` in the same way, and `src-tauri/tests/mcp.rs` connects a real MCP client to a socket in a temporary folder.

The tunnel tests in `src-tauri/tests/tunnels.rs` run the real commands against stand-in `cloudflared` and `tailscale` scripts that print recorded output. They contact neither Cloudflare nor Tailscale.

`cargo test`, run inside `src-tauri/`, also regenerates the TypeScript types in `src/types/generated/` from the Rust models with `ts-rs`. From the repository's root it writes them to `src-tauri/bindings/` instead, because Cargo doesn't see `src-tauri/.cargo/config.toml` there.

## How it works

```text
React + TypeScript (presentation only)
  Device switcher · Project page · Ports · Tunnels · Activity · Settings · Command palette · Tray panel
  Zustand: runtime projection + UI state
        │  Tauri commands (explicit actions)   ▲  event `runtime://updated` (full snapshot)
┌───────▼──────────────────────────────────────┴─────────┐
│ commands/    narrow, intention-revealing IPC             │
│ mcp/         the same services for coding agents         │
│ services/    runtime state, scanner thread, actions,     │
│              tunnels, remotes                            │
│ engine/      process tree → project roots → grouping →   │
│              stack → components → ports → HTTP → URL     │
│ persistence/ SQLite (rusqlite)                           │
│ platform/    signals, opening things, spawning           │
└──────────────────────────────────────────────────────────┘
```

- **Rust is authoritative.** React cannot scan processes or sockets, run shell commands, or touch SQLite and the file system. There is no `exec(string)` command: `terminate_process`, `start_project`, `open_project_folder` and the others resolve paths and commands from state that Rust owns.
- **Project roots are deterministic.** The nearest Git root wins, then the workspace root (pnpm, Turborepo, Nx, Lerna, Go, Cargo, npm and Bun workspaces), then the nearest manifest. A Tauri app with a nested `src-tauri/Cargo.toml` stays one project.
- **Ports need evidence.** A port belongs to a project only when its PID, working folder or process tree says so. Global services stay unassigned and sockets with several possible owners stay ambiguous.
- **HTTP probes stay local.** Known dev servers are recognised directly. Otherwise LocalDeck sends a short `HEAD` or `GET` to loopback endpoints it has already found. It never scans port ranges and never follows redirects.
- **Tunnels are child processes.** A share runs `cloudflared` or `tailscale` in the foreground and ends with LocalDeck. Its state is part of the snapshot; only its log is fetched separately. See the [tunnels design](superpowers/specs/2027-01-01-tunnels-design.md).
- **Remotes are only read.** One `ssh` connection runs a fixed script and prints everything LocalDeck needs. Remote facts have their own types and never mix with local processes. See the [remotes design](superpowers/specs/2027-01-01-remotes-design.md).
- **Agents use the same services.** `localdeck mcp` carries bytes between an agent and a socket of the running app. The access level is checked at every call. See the [MCP design](superpowers/specs/2027-01-01-mcp-design.md).
- **One scan at a time.** A scanner thread owns the pace: about every 2 seconds while the window can be seen, every 10 seconds in the background. Project roots and stacks are cached, and the file system is never deep-scanned on a tick.
- **Dependencies stay behind LocalDeck's own models.** `sysinfo` and `netstat2` are wrapped in `engine/providers.rs`.

## Project layout

```text
src/                     React app (app/, features/, components/, stores/, lib/, types/)
src-tauri/src/
  engine/                deterministic discovery and classification
  services/              runtime state, scanner, activity tracker, actions
  services/tunnels/      shares and named tunnels through cloudflared and tailscale
  services/remote/       servers over ssh: the script, its parsers and grouping
  mcp/                   MCP server for agents: socket, bridge, tools
  persistence/           SQLite schema, migrations, bounded activity
  platform/              signals, folder/editor/terminal, managed spawn, tools (macOS and Linux)
  commands/              Tauri IPC surface
  tray.rs, tray_panel.rs tray icon, native menu and the macOS panel
  notify.rs, shortcut.rs notifications and the global shortcut
  windows.rs             the main window's life
```

## Where data is kept

One SQLite file, `localdeck.db`:

| System | Folder |
| --- | --- |
| macOS | `~/Library/Application Support/com.ogunbaysal.localdeck/` |
| Linux | `~/.local/share/com.ogunbaysal.localdeck/` |

It holds projects, overrides, settings, the address and name of each remote, and the last 500 activity events. CPU, memory, process and socket samples are never written, and neither are tunnels or their logs. What a server answers stays in memory.

Next to it, `logs/` holds the output of projects started from LocalDeck, one file each, readable only by you and cut above 5 MB. `mcp/` holds the socket for agents while access is on.

An exported backup names commands by id only, and importing one rebuilds every command from the project's own files.

## Verification status

The release workflow runs the frontend and Rust tests on macOS (Apple Silicon) and Ubuntu 22.04. On macOS it also builds the disk image, installs it, opens the app and checks that it finds a running project. It does not open the app on Linux. Outside these tests, LocalDeck has only been used on Apple Silicon. Intel Macs, Wayland and a real Linux desktop with a tray have not been tried yet.

Tailscale Serve and Funnel have not been tried on a live tailnet. What was checked against the real tools is listed in the [tunnels design](superpowers/specs/2027-01-01-tunnels-design.md#facts-checked-on-2027-01-01).

## Releases

Releases are for macOS only. Linux users build from source, so the tests must keep passing on Linux.

1. Set the version in `src-tauri/tauri.conf.json`, `package.json` and `src-tauri/Cargo.toml`, and describe it in `CHANGELOG.md`.
2. Start the **Release** workflow by hand on `master`. It runs the tests and builds the disk image without releasing.
3. Push the tag, for example `v0.2.0`. The workflow creates a draft release with the disk image and `SHA256SUMS.txt`. If the push doesn't start it, as happened with `v0.2.0` in this fork, start it by hand on the tag.
4. Read the draft and publish it.

The app has an ad-hoc signature and is not notarized. `LICENSE` and `THIRD_PARTY_NOTICES.md` are shipped in its `Contents/Resources` folder.

## Known details

- Stop sends `SIGTERM` to the root process of each component. Force Stop is a separate action and is never chosen for you.
- Commands started from LocalDeck run in their own process group. They outlive LocalDeck and are found again as external processes after it restarts.
- Editor and language-server processes, interactive shells and Homebrew or system folders are left out by fixed lists in `engine/tooling.rs` and `engine/project_detector.rs`.
- Paths that are not valid UTF-8 (Linux only) are found but shown approximately, and file actions on them may fail with an error.
- Another app may already own the global shortcut you pick. LocalDeck then says so and keeps the previous one.
