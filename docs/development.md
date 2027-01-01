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

- **`cloudflared`:** `brew install cloudflared` on macOS, or one of [Cloudflare's downloads](https://developers.cloudflare.com/tunnel/downloads/). A Quick Tunnel needs no account; an own domain and named tunnels use your Cloudflare account, signed in from the Share dialog or `cloudflared tunnel login`.
- **`tailscale`:** from [tailscale.com/download](https://tailscale.com/download). Sign in and switch it on. The tailnet has to allow Serve and Funnel once; LocalDeck offers the page for it.

Share a throwaway server, not a project with real data: a public link is open to anyone. Trying an own domain creates a tunnel and a DNS record in your Cloudflare account; Stop leaves the record in place.

## Tests and checks

```bash
bun run build                                                    # tsc and vite build
bun test                                                         # frontend behaviour (Bun, happy-dom, Testing Library)
cargo fmt --check --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml                  # engine, persistence, platform and services
```

The Rust tests build their own fixture projects in temporary folders (spaces, non-ASCII paths, Git worktrees, monorepos, Tauri layouts) and never read your real home folder. A few service tests start short-lived `sleep` and `sh` processes to exercise real signals and managed start and stop.

Integration tests live in `src-tauri/tests/`:

- `ipc.rs` drives the Tauri command surface through Tauri's mock runtime;
- `mcp.rs` connects a real MCP client to a socket in a temporary folder, through the bridge and permission checks;
- `tunnels.rs` runs the real commands against stand-in `cloudflared` and `tailscale` scripts (`tests/stand-ins/`);
- `remotes.rs` drives reading, adding, remembering and failed connections against a stand-in `ssh`, and checks that remote PIDs and addresses cannot be misused;
- `remote_actions.rs` runs the real action scripts locally with stand-ins for `ssh` and for the server's `systemctl`, `systemd-run`, `journalctl` and `podman` (`tests/stand-ins/server`);
- `remote_logs.rs` covers bounded logs and remote activity;
- `remote_tunnels.rs` covers sharing a remote port and SSH forwarding down to child processes, with stand-ins for `ssh`, `cloudflared` and `tailscale`;
- `updates.rs` runs the real updater plugin against a local HTTP server standing in for GitHub, with a throwaway signing key and a temporary installation path.

None of them contacts Cloudflare, Tailscale, GitHub or a real server. How the stand-ins work is described in [`quality/01-testing-and-acceptance.md`](quality/01-testing-and-acceptance.md#how-the-stand-ins-work).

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
│              tunnels, remotes, services, updates         │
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
- **Tunnels are child processes.** A share runs `cloudflared` or `tailscale` in the foreground and ends with LocalDeck. Its state is part of the snapshot; only its log is fetched separately. An own domain also creates a tunnel and a DNS record in the user's Cloudflare account and checks Cloudflare Access before connecting. See the [tunnels design](superpowers/specs/2027-01-01-tunnels-design.md).
- **Remotes are read in one probe and changed through fixed scripts.** One `ssh` connection (shared between calls) runs a fixed script through stdin and prints everything LocalDeck needs. Remote facts have their own types and never mix with local processes. Actions re-read the server, check ownership, capabilities, permission and the stored machine identity first, then wait for the server to show the result. See the [remotes design](superpowers/specs/2027-01-01-remotes-design.md) and the [remote control design](superpowers/specs/2027-01-01-remote-control-and-updates-design.md).
- **Local services use the same host models.** On Linux, `/services` runs fixed scripts against `systemctl`, `journalctl`, `docker` and `podman` on this machine, with the same ownership, capability and redaction rules as remotes.
- **Updates are checked and installed by the updater plugin.** `services/updates` decides when and what; the plugin verifies signatures and replaces the installation. The UI only sees `UpdateStatus` over `update://changed`. See the [remote control design](superpowers/specs/2027-01-01-remote-control-and-updates-design.md#part-1--in-app-updates).
- **Agents use the same services.** `localdeck mcp` carries bytes between an agent and a socket of the running app. The access level is checked at every call, and on a remote the server's own switches too. See the [MCP design](superpowers/specs/2027-01-01-mcp-design.md).
- **One scan at a time.** A scanner thread owns the pace: about every 2 seconds while the window can be seen, every 10 seconds in the background. Project roots and stacks are cached, and the file system is never deep-scanned on a tick.
- **Dependencies stay behind LocalDeck's own models.** `sysinfo` and `netstat2` are wrapped in `engine/providers.rs`.

## Project layout

```text
src/                     React app (app/, features/, components/, stores/, lib/, types/)
src-tauri/src/
  engine/                deterministic discovery and classification
  services/              runtime state, scanner, activity tracker, actions
  services/tunnels/      shares, named tunnels, own domain and sign-in through cloudflared and tailscale
  services/remote/       servers over ssh: scripts, parsers, grouping, control, logs, remote tunnels
  services/local_services.rs  systemd and containers of this machine on Linux
  services/updates/      update state, rules and where an update can be installed
  mcp/                   MCP server for agents: socket, bridge, tools
  persistence/           SQLite schema, migrations, bounded activity, update and remote records
  platform/              signals, folder/editor/terminal, managed spawn, tools (macOS and Linux)
  commands/              Tauri IPC surface
  tray.rs, tray_panel.rs tray icon, native menu and the macOS panel
  notify.rs, shortcut.rs notifications and the global shortcut
  windows.rs             the main window's life
src-tauri/tests/         IPC, MCP, tunnels, remotes, updates and their stand-in tools
scripts/update-manifest.ts  checks packages and writes latest.json for a release
```

## Where data is kept

One SQLite file, `localdeck.db`:

| System | Folder |
| --- | --- |
| macOS | `~/Library/Application Support/com.ogunbaysal.localdeck/` |
| Linux | `~/.local/share/com.ogunbaysal.localdeck/` |

It holds projects, overrides, settings, what LocalDeck knows about updates, your remotes and their agent permissions, remembered choices for their projects, the last 500 activity events of this machine and the last 500 remote actions per server (schema version 4). It also keeps the record of Tailscale addresses LocalDeck published on servers and the records of own-domain addresses. CPU, memory, process and socket samples are never written, and neither are remote snapshots, tunnels or their logs.

Next to it, `logs/` holds the output of projects started from LocalDeck, one file each, readable only by you and cut above 5 MB. `mcp/` holds the socket for agents while access is on. SSH connection sockets live in a private temporary folder while LocalDeck runs.

An exported backup names commands by id only, and importing one rebuilds every command from the project's own files. A backup never turns agent access on or imports update settings.

## Verification status

The release workflow runs the frontend and Rust tests on macOS (Apple Silicon) and Ubuntu 22.04. On macOS it also builds the universal disk image, checks the update archive's ad-hoc code signature and both architectures, installs it, opens the app and checks that it finds a running project. The Linux job builds the AppImage and `.deb`, checks that each binary knows its bundle type, installs the `.deb` on a clean Ubuntu 22.04 container, and opens both packages under Xvfb, checking that each finds a running project. The separate `sign` job signs every package the updater offers and checks each signature and `latest.json` entry.

Outside these workflow runs, LocalDeck has only been used on Apple Silicon. Intel Macs, Wayland, a real Linux desktop with a tray, and the Linux packages outside Xvfb have not been tried yet. Mutating remote actions are covered by the stand-in tests; the measured latencies were taken on a real Linux server.

Tailscale Serve and Funnel have not been tried on a live tailnet. What was checked against the real tools is listed in the [tunnels design](superpowers/specs/2027-01-01-tunnels-design.md#facts-checked-on-2027-01-01). Whether Cloudflare Access answers for an address before its tunnel is connected, and whether an ad-hoc signed macOS app survives self-replacement without Gatekeeper prompts, are still open questions from the 0.4.0 design.

## Releases

1. Set the version in `src-tauri/tauri.conf.json`, `package.json` and `src-tauri/Cargo.toml`, and write the `## [X.Y.Z]` entry in `CHANGELOG.md` (What is new, Fixed, What you need for it, Good to know, Install). The workflow extracts that section as the release notes and uses the install table names; `scripts/update-manifest.ts` strips the Install section, headings, links and Markdown markers for the manifest's plain-text notes, and the app cuts them to 600 characters when showing them. Put the most important points first.
2. Start the **Release** workflow by hand (`workflow_dispatch`) on a branch to dry-run it. It checks that the three version strings agree and that the changelog has an entry, runs the tests, builds macOS and Linux packages, signs them, checks every signature and entry of `latest.json`, and creates **no** release. Signing uses the repository secrets; the dry run signs too.
3. Push the tag `vX.Y.Z` (it must match the version). The same jobs run, then the release job creates a **draft** GitHub release with the `.dmg`, `.app.tar.gz`, `.deb`, AppImage, their `.sig` files, `latest.json` and `SHA256SUMS.txt`, plus the changelog section as its notes. If an earlier push did not start a workflow, start it by hand on the tag.
4. Read the draft and the workflow's signature check, then publish it by hand. Installed apps only see the version once it is published (`releases/latest` skips drafts and pre-releases).

Signing secrets and keys by name:

- `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` are GitHub Actions secrets used only by the `sign` job of the release workflow. The matching public key is `plugins.updater.pubkey` in `src-tauri/tauri.conf.json`. The key is never committed and is not the Apple signing identity.
- The `sign` job runs only in `EnesDemir143/localdeck`; forks build and test but do not sign or publish. Only the `release` job has `contents: write`, and it runs no project code.
- The macOS build uses `APPLE_SIGNING_IDENTITY=-` (ad-hoc); the archive is signed later by the `sign` job with the updater key. `LICENSE` and `THIRD_PARTY_NOTICES.md` are shipped in the app's `Contents/Resources` (macOS) and `/usr/lib/LocalDeck/` (`.deb`).

### How to test an update

- **Automated substitute:** `cargo test --test updates --manifest-path src-tauri/Cargo.toml` runs the real updater plugin against a local HTTP server standing in for GitHub, with a throwaway minisign key, a real signed test package, a temporary app bundle/AppImage path and Tauri's mock runtime. It covers phases, signature and version rejection, redirects, manual installs, a failed install leaving the old file in place, skip rules, the daily interval and notification once per version. It cannot replace a real app or restart it.
- **Real end to end (by hand):** use a machine you can restart and two versions of the app (the previous release and a build/package of the new one), signed with the updater key, plus a `latest.json` with both macOS entries and/or Linux AppImage entry that point at the packages. A previous-version build has to use the test manifest endpoint and trust the matching test key; production builds only accept this repository's released packages over GitHub hosts. Check: check finds the version, Update downloads and verifies, Restart to update (with the warning dialog) closes the old process and starts the new version, the new version reports the new current version, and the restart marker is cleared. On macOS also check Gatekeeper/folder access behaviour after the restart. Do not run this on a machine that cannot be restarted, and use a real published release (not a pre-release) if testing the production endpoint.

## Known details

- Stop sends `SIGTERM` to the root process of each component. Force Stop is a separate action and is never chosen for you. On a server, Stop is the container engine's or systemd's stop; Force stop is its own separately confirmed action.
- Commands started from LocalDeck run in their own process group. They outlive LocalDeck and are found again as external processes after it restarts. Remote commands start as transient user units with `systemd-run --user` and also outlive LocalDeck.
- Editor and language-server processes, interactive shells and Homebrew or system folders are left out by fixed lists in `engine/tooling.rs` and `engine/project_detector.rs`.
- Paths that are not valid UTF-8 (Linux only) are found but shown approximately, and file actions on them may fail with an error.
- Another app may already own the global shortcut you pick. LocalDeck then says so and keeps the previous one.
