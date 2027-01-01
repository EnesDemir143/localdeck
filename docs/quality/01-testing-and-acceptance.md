# Testing & Acceptance Criteria

## Testing strategy

The highest-value tests are deterministic Rust unit/integration tests for discovery logic.

### Rust unit/integration coverage

Required behavior classes:

1. Project-root detection.
2. Git worktree/submodule `.git` file handling.
3. Monorepo/workspace root selection.
4. Tauri root project vs nested `src-tauri/Cargo.toml`.
5. No project marker → no fabricated project.
6. Process parent/child tree construction.
7. Separate sibling command trees remain separate.
8. Component classification for representative known commands.
9. Unknown component falls back safely.
10. PID-to-port-to-project association.
11. Ambiguous/unassigned socket ownership is preserved.
12. Primary URL selection and user override precedence.
13. `0.0.0.0` listening URL presentation becomes a browser-usable loopback URL where appropriate.
14. Primary command normalization from `package.json` scripts.
15. Package-manager detection from lockfiles.
16. SQLite initialization/migrations.
17. Bounded activity retention.
18. Structured error serialization.
19. Path handling with spaces/non-ASCII.
20. Missing permissions/metadata does not panic.

Use fixture directories/tempdirs rather than depending on the developer's actual home directory.

### Frontend tests

The repository uses Bun's test runner with happy-dom and React Testing Library, with `@tauri-apps/api/core`'s `invoke` replaced by a fake backend (`src/test/backend.ts`). The real `src/lib/tauri.ts` wrappers run against it, so command names and argument shapes are checked too. Tests are behavioural, not pixel snapshots.

At minimum test:

- the sidebar lists running/stopped projects and their states;
- search can match project names and ports;
- project detail renders components/ports;
- destructive force-kill requires explicit action;
- command palette surfaces project actions;
- empty state correctly shows remembered projects;
- structured backend errors render a meaningful state.

For 0.4.0 the frontend suite also covers, among others:

- update states and the sidebar chip, Skip/Update/Restart confirmation, manual-release mode and the About switch (`src/features/updates/`);
- own-domain sharing, Cloudflare Access protection checks, sign-in waiting/cancel and remote sharing (`src/features/tunnels/own-domain.test.tsx`, `remote-share-dialog.test.tsx`);
- remote pages, project control with pending/cancel states, agent permission switches, remote activity, logs and the command palette (`src/features/remotes/`, `src/features/services/services.test.tsx`);
- keyboard and focus behaviour of the update card and dialogs (reduced-motion styling is present in the components' CSS classes, but no test asserts it).

### How the stand-ins work

Integration tests never reach Cloudflare, Tailscale, GitHub or a real server. They link small scripts from `src-tauri/tests/stand-ins/` into a temporary `PATH` and provide per-test state files next to them:

- **`ssh`** (`remotes.rs`, `remote_tunnels.rs`): answers `ssh -G` for config hosts; for a shared connection (`-oControlMaster=yes`) creates the `ControlPath` socket as soon as it is "signed in" and stays alive until its stdin ends, so the real `connection.rs` pool is exercised; for `ssh -O forward` appends the arguments to a file and may run a test hook; for a command call it records everything except the script (the marker is parsed out), then sources a per-test `ssh.sh` that prints the recorded server output for LocalDeck's real scripts.
- **`server`** (`remote_actions.rs`): hard-linked as `systemctl`, `systemd-run`, `journalctl` and `podman`. It keeps `part.NAME` files with state and a run number, counters for every call, `fails.NAME`/`stubborn.NAME`/`refuses.N`/`labels.NAME` hooks for failures, stopping resistance, refused starts and Compose labels, and runs a started command under the real shell in the background so `systemd-run --user` scripts can be observed. Every call is logged in `calls` for assertions.
- **`cloudflared` and `tailscale`** (`tunnels.rs`): answer `--version`, `status`, `list`, `serve status --json`, `debug prefs` and login from per-test JSON/text fixtures; `create`/`route`/`delete` record arguments and edit the fixture account/credentials; tunnel and serve/funnel runs source per-test scripts that print recorded output and stay alive until ended, so the real supervisor, parsing, redaction and cleanup run against them. The same stand-ins are reused for remote shares through the `ssh` stand-in.
- **Updates** (`updates.rs`): a real local `TcpListener` HTTP server serves `/latest.json`, a package and redirects; the test configures Tauri's mock app with the updater plugin, a throwaway minisign public key, `requireSignedVersion: true`, and the local endpoint. Packages are signed with the matching test key (or not signed for the rejection cases), and the installation path is a temporary `LocalDeck.app/Contents/MacOS/localdeck` (macOS) or `LocalDeck.AppImage` (Linux), so `place.rs` and the real plugin's download/verify/install code run without touching a real app.
- **MCP** (`mcp.rs`): starts the built binary's `mcp` bridge against a real `AgentServer` socket in a temp folder and connects a real `rmcp` client, checking the visible tool list, permission errors, non-leaking views and concurrent agents.
- **IPC** (`ipc.rs`): calls the registered Tauri commands through Tauri's mock runtime, checking camelCase argument names and error payloads against what `src/lib/tauri.ts` sends.

### Manual/real checks

A small manual/native smoke checklist remains because OS process and signing behaviour is hard to virtualize:

- updates: a real previous-version build finding, installing and restarting into a new signed version on macOS and on Ubuntu (AppImage); Gatekeeper and folder-access behaviour after self-replacement on macOS;
- remotes: read-only check on a real Linux server; mutating checks on a disposable Linux machine or with the user's explicit go-ahead, never an unannounced stop or public exposure;
- tunnels: one real Quick Tunnel to a throwaway server; Serve/Funnel against a live tailnet is still not checked;
- Windows and mobile are out of scope.

### 0.4.0 acceptance highlights

- A new release is offered by both the sidebar chip and Settings → About; nothing downloads or installs until the user accepts; Skip is remembered; a `.deb`/source install only opens the release page.
- `latest.json` contains every published platform with signatures that the committed public key accepts; the signing key exists only in workflow secrets.
- Remote pages show the same projects as the server, with unsupported controls disabled and the reason; a stale snapshot cannot trigger a mutation; a changed machine identity stops the action; a dropped connection reports not-confirmed, not stopped.
- An MCP agent needs Settings → Agent access at Control and the per-server switch for every remote action; without them it gets an error and no SSH connection is made; Public exposure has its own switch and confirmation.
- Logs are bounded and redacted best effort; remote activity stores no command lines, environment or snapshots.
- SSH forwarding binds loopback only and ends with LocalDeck; remote Serve/Funnel take-back only removes addresses matching LocalDeck's stored record.

## Acceptance criteria — core

The v0.1 implementation is complete only when all of the following are true.

### A. Existing scaffold preserved

- The original Tauri + React repository has been evolved in place.
- No nested replacement app was created.

### B. Real discovery

With a representative dev server running from a Git project:

- LocalDeck discovers the real process without seeded/mock production data.
- It identifies a project root.
- The project appears on Projects.
- CPU/memory/process count come from the backend.
- The real listening port appears when PID association is available.

### C. Monorepo/Tauri grouping

Given a project such as:

```text
localdeck/
├── .git/
├── package.json
└── src-tauri/
    └── Cargo.toml
```

processes inside both root frontend and `src-tauri` resolve to the same LocalDeck project unless an actual nested Git root establishes otherwise.

### D. Process tree

A command tree such as `bun → sh → vite → esbuild` is not rendered as four top-level project components.

Raw processes remain inspectable.

### E. Port ownership integrity

- A project port is linked through an owning PID/process.
- A global PostgreSQL/Redis socket with no project evidence remains unassigned.
- The global Ports screen still shows unassigned sockets when available.

### F. HTTP/primary URL

For a normal Vite/Next-style local dev server:

- LocalDeck recognizes or safely confirms HTTP.
- `Open` uses a browser-friendly URL.
- A user primary-URL override wins over automatic selection.

### G. Persistence

After LocalDeck sees a project and that project stops:

- reopening/restarting LocalDeck still shows it as a remembered stopped project;
- ignored projects remain ignored;
- project overrides persist.

Continuous CPU/RAM samples are not stored historically.

### H. Actions

Where current-user permissions allow:

- Open URL works.
- Open Folder works.
- Open Editor works after a valid preferred editor is configured/detected.
- Open Terminal opens at project root.
- Process Terminate requests graceful shutdown.
- Force Kill is separate and explicit.
- Project Stop acts on attributed root process trees.
- Start/Restart work when a primary command is configured.

An action that fails must return/display failure; it must not optimistically claim success indefinitely.

### I. Primary command

For a project with `package.json`:

```json
{
  "scripts": {
    "dev": "vite"
  }
}
```

LocalDeck can expose `dev`, let the user choose it as primary, persist that choice, and spawn it using the detected package manager with the project root as cwd.

### J. UI

- Projects is the default route.
- Ports and Settings exist.
- No top-level Processes route exists.
- Project detail is project-first and exposes process diagnostics secondarily.
- Search works.
- Command palette works.
- Light/dark/system themes work.
- Layout remains usable at a compact desktop window size.

### K. Tray

- A native tray/menu-bar icon exists on the current build platform.
- It can open the main window and quit.
- It lists a compact running-project summary where supported.
- Main functionality does not depend on Linux reproducing macOS menu-bar semantics exactly.

### L. Performance behavior

- Background scans do not intentionally overlap without bound.
- Filesystem stack detection is cached/incremental rather than deep-scanned every 2 seconds.
- HTTP probing occurs only for relevant discovered ports.
- The app remains responsive during background scans.

### M. Quality gate

The final repository has no known failing tests/build checks applicable to the host.

Run equivalents of:

```bash
bun run build
bun test
cargo fmt --check --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
bun run tauri build
```

If `bun test` does not exist initially, add an appropriate test script when frontend tests are introduced.

## Completion evidence

Before the implementing agent finishes, it should summarize:

- features implemented;
- verification commands actually run and results;
- any platform that was not runtime-tested;
- any known limitation caused by OS permissions;
- any acceptance criterion not met.

It must not describe an untested Linux build as verified merely because macOS passed, or vice versa.

## Verification status on 2027-01-01

- The release workflow tests on macOS (Apple Silicon) and Ubuntu 22.04 and builds both platforms' packages; the Linux packages are opened headlessly (Xvfb) and the `.deb` installed in a clean container.
- The integration suites listed above use stand-ins; no test contacts a real server, Cloudflare, Tailscale or GitHub.
- Tailscale Serve/Funnel against a live tailnet, Gatekeeper after a real macOS self-update, and the Cloudflare Access check before a tunnel is connected remain unchecked on real systems; see the open points in the [0.4.0 design](../superpowers/specs/2027-01-01-remote-control-and-updates-design.md).
