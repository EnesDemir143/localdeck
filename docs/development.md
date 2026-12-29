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

## Tests and checks

```bash
bun run build                                                    # tsc and vite build
bun test                                                         # frontend behaviour (Bun, happy-dom, Testing Library)
cargo fmt --check --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml                  # engine, persistence, platform and services
```

The Rust tests build their own fixture projects in temporary folders (spaces, non-ASCII paths, Git worktrees, monorepos, Tauri layouts) and never read your real home folder. A few service tests start short-lived `sleep` and `sh` processes to exercise real signals and managed start and stop.

`cargo test` also regenerates the TypeScript types in `src/types/generated/` from the Rust models with `ts-rs`.

## How it works

```text
React + TypeScript (presentation only)
  Project page · Ports · Activity · Settings · Command palette · Tray panel
  Zustand: runtime projection + UI state
        │  Tauri commands (explicit actions)   ▲  event `runtime://updated` (full snapshot)
┌───────▼──────────────────────────────────────┴─────────┐
│ commands/    narrow, intention-revealing IPC             │
│ services/    runtime state, scanner thread, actions      │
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
- **One scan at a time.** A scanner thread owns the pace: about every 2 seconds while the window can be seen, every 10 seconds in the background. Project roots and stacks are cached, and the file system is never deep-scanned on a tick.
- **Dependencies stay behind LocalDeck's own models.** `sysinfo` and `netstat2` are wrapped in `engine/providers.rs`.

## Project layout

```text
src/                     React app (app/, features/, components/, stores/, lib/, types/)
src-tauri/src/
  engine/                deterministic discovery and classification
  services/              runtime state, scanner, activity tracker, actions
  persistence/           SQLite schema, migrations, bounded activity
  platform/              signals, folder/editor/terminal, managed spawn (macOS and Linux)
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

It holds projects, overrides, settings and the last 500 activity events. CPU, memory, process and socket samples are never written. An exported backup names commands by id only, and importing one rebuilds every command from the project's own files.

## Verification status

The release workflow runs the frontend and Rust tests on macOS (Apple Silicon) and Ubuntu 22.04, builds the packages, installs the disk image and the `.deb`, opens the app and checks that it finds a running project. It also opens the AppImage. The `.rpm` is built but not opened. Outside these tests, LocalDeck has only been used on Apple Silicon. Intel Macs, Wayland and a real Linux desktop with a tray have not been tried yet.

## Releases

1. Set the version in `src-tauri/tauri.conf.json`, `package.json` and `src-tauri/Cargo.toml`, and describe it in `CHANGELOG.md`.
2. Start the **Release** workflow by hand on `master`. It tests and builds everything without releasing.
3. Push the tag, for example `v0.1.0`. The workflow creates a draft release with the packages and `SHA256SUMS.txt`.
4. Read the draft and publish it.

The macOS app has an ad-hoc signature and is not notarized.

## Known details

- Stop sends `SIGTERM` to the root process of each component. Force Stop is a separate action and is never chosen for you.
- Commands started from LocalDeck run in their own process group. They outlive LocalDeck and are found again as external processes after it restarts.
- Editor and language-server processes, interactive shells and Homebrew or system folders are left out by fixed lists in `engine/tooling.rs` and `engine/project_detector.rs`.
- Paths that are not valid UTF-8 (Linux only) are found but shown approximately, and file actions on them may fail with an error.
- Another app may already own the global shortcut you pick. LocalDeck then says so and keeps the previous one.
