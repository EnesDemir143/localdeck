# System Architecture

## Principle

> React renders LocalDeck. Rust *is* LocalDeck.

The core discovery/action/persistence logic must remain useful without React so a future CLI could reuse it. A CLI is not part of v0.1.

## High-level architecture

```text
┌──────────────────────────────────────────────────────────┐
│ React + TypeScript                                       │
│                                                          │
│ Projects / Ports / Tunnels / Activity / Settings         │
│ Services (Linux) / Remotes / Command Palette / Tray      │
│ Zustand runtime projection, remote views, update state   │
└────────────────────────────┬─────────────────────────────┘
                             │ Tauri Commands/Events
┌────────────────────────────▼─────────────────────────────┐
│ Rust Application Layer                                   │
│                                                          │
│ Local projects and actions, tunnels, own domains, updates│
│ Remote control over SSH, local services, MCP for agents  │
├──────────────────────────────────────────────────────────┤
│ Discovery Engine                                         │
│ process → tree → project → component/port → HTTP → URL   │
├──────────────────────────────────────────────────────────┤
│ Providers / Platform                                     │
│ processes | sockets | tools | spawn | signals | open     │
├──────────────────────────────────────────────────────────┤
│ SQLite Persistence (schema 4)                            │
└──────────────────────────────────────────────────────────┘
```

## Recommended Rust layout

Adapt to the generated Tauri 2 scaffold instead of forcing filenames that conflict with it.

```text
src-tauri/src/
├── lib.rs
├── app setup, commands, MCP socket, shutdown
├── commands/
│   ├── projects, processes, actions, activity, settings
│   ├── tunnels: shares, named tunnels, domain, sign-in
│   ├── remotes.rs: servers, projects, control, logs, shares
│   ├── services.rs: services of this machine (Linux)
│   ├── updates.rs: status, check, download, restart, skip
│   └── windows, tray, agent
├── engine/             discovery, classification, probing
├── models/
│   ├── project, component, process, port, activity, tunnel
│   ├── host.rs         capabilities, controls, containers, units, logs
│   ├── remote.rs       server snapshot and preferences inputs
│   ├── remote_access.rs permissions, remote activity
│   ├── update.rs       update phase, install mode, status
│   └── settings.rs
├── services/
│   ├── runtime.rs      one owner of snapshot, settings, DB and tools
│   ├── scanner, project, process, action, managed, project_log
│   ├── tunnels/        supervisor, cloudflared, tailscale, domain, sign_in
│   ├── remote/         ssh, connection, script, probe, compose,
│   │                   capabilities, units, containers, actions/,
│   │                   logs, tunnels/, access, activity, sharing
│   ├── local_services.rs
│   └── updates/        state, rules, installation place
├── mcp/                the same services for agents: view, tools/{read,control}
├── persistence/
│   ├── database.rs     append-only migrations (schema 4)
│   ├── projects, activity, settings, updates
│   ├── remotes, remote_projects, remote_activity, remote_addresses
│   └── domain_shares
└── platform/
    ├── mod.rs, tool.rs  the user's tools, bounded output, input
    ├── macos.rs, linux.rs, unsupported.rs
    └── signals, editors, terminal, managed
```

This is a responsibility guide, not a demand for empty abstraction files. Combine modules when the resulting file remains focused.

## Provider boundaries

Do not couple engine algorithms directly to a third-party crate's structs.

Use narrow internal interfaces/converters such as:

```rust
trait ProcessProvider {
    fn snapshot(&mut self) -> Result<Vec<RawProcess>, AppError>;
}

trait SocketProvider {
    fn listening_sockets(&self) -> Result<Vec<RawSocket>, AppError>;
}
```

Platform action boundaries should cover needs such as:

```text
graceful terminate
force kill
open folder
open editor
open terminal
spawn managed command
```

Exact Rust signatures may evolve during implementation, but keep OS details out of React.

## Suggested frontend layout

```text
src/
├── app/
│   ├── router.tsx
│   └── providers.tsx
├── features/
│   ├── projects/
│   ├── ports/
│   ├── tunnels/
│   ├── command-palette/
│   └── settings/
├── components/
│   ├── ui/
│   └── shared/
├── stores/
│   ├── runtime-store.ts
│   └── ui-store.ts
├── lib/
│   ├── tauri.ts
│   └── format.ts
└── types/
```

Use shadcn components under the normal `components/ui` convention when its tooling establishes that convention.

## Rust libraries

Preferred responsibilities:

- `sysinfo`: process/system information.
- `netstat2`: cross-platform socket discovery/PID association where supported.
- `rusqlite`: SQLite owned by Rust.
- `serde`: IPC serialization.
- `thiserror`: structured internal errors.
- `tracing`: diagnostics.
- an async HTTP client compatible with the existing runtime (for loopback HTTP probing).

Do not blindly hard-pin versions from this document. Select current versions compatible with the repository Rust/Tauri toolchain and lock them normally.

## Frontend libraries

- React.
- TypeScript.
- Tailwind CSS.
- shadcn/ui.
- Zustand.
- React Router if routing improves structure.
- Lucide icons.

Do not add Redux or TanStack Query unless implementation evidence demonstrates a requirement missing from the approved design.

## Background engine

A background Rust task owns periodic discovery.

Concept:

```text
tick
 ↓
refresh process facts
refresh listening sockets
 ↓
normalize
 ↓
build process tree
 ↓
resolve project ownership
 ↓
classify components
 ↓
aggregate metrics/ports
 ↓
compare prior snapshot
 ↓
update in-memory AppSnapshot
 ↓
emit runtime update
 ↓
persist only meaningful transitions/metadata
```

Avoid overlapping scans: if a scan takes longer than one interval, do not create an unbounded queue of concurrent scans.

## Tunnels

`services/tunnels` starts the user's own `cloudflared` and `tailscale`, reads their output and looks for tunnels that something else started.

- Every share and every named tunnel run by LocalDeck is a child process in the foreground. Nothing is left behind as configuration, except an own-domain tunnel's DNS record and certificate, which stay in the user's Cloudflare account.
- A tunnel goes from connecting to active once the provider confirms it, and back to connecting when it loses its last connection. It has failed when its process ends without having been asked to. A line marked `ERR` in the log is not a failure.
- On quit every child gets `SIGTERM`, and `SIGKILL` after 2 seconds. If LocalDeck is killed instead, the next launch lists the leftovers as started outside LocalDeck.
- The scanner puts the state into the snapshot but never waits for a tool.
- An own domain reserves a tunnel and DNS record through `cloudflared` without overwriting an existing record; a protected share is connected only after its address answers with Cloudflare Access's sign-in page, and a watcher stops the share if that protection disappears. Sign-in runs the tool's own login command, opens the printed address in the browser and cancels with the user or on quit; its output is not kept.

The reasons are in the [tunnels design](../superpowers/specs/2027-01-01-tunnels-design.md).

## Remote control

A remote is kept apart from this machine from the first model upwards: `RemoteId`, `RemoteProject`,
`RemotePort`, `RemoteProcess` and the host models are never local `ProjectId`s or PIDs, so no remote
number can reach a local signal API. Facts about a server stay in memory in `services/remote/compose`
output; only what the user decided, what LocalDeck did, and which addresses it published are stored.

A refresh is one batched `probe.sh` run on the server. It reads `/proc`, sockets, systemd units,
containers, capabilities (what the account may use), Tailscale and Cloudflare state, and the output is
parsed into `probe::Facts` (untrusted text, cleaned and bounded). `services/remote/compose.rs` turns
facts plus remembered project choices and the previous CPU sample into a `RemoteSnapshot`: projects
with controls and availability reasons, services, ports, addresses and notes. Concurrent refreshes
for the same server share one call. The remote pages poll every 30 s while the window is visible,
and pause when it is hidden.

Changing something goes through `services/remote/actions`: the actor (`User` or `Agent`) and the
permission are checked in `services/remote/access.rs`; `Agent` also needs `Settings.agent_access` on
Control. The same file holds the five per-server switches (read logs, control, forward ports, private
tunnels, public tunnels), all off by default. An action then refreshes the server, checks the target
still exists, whether the project owns it, and the `Controls` availability at that moment, and only
then runs a fixed script. Actions on the same target exclude each other. After asking the server,
LocalDeck waits until a fresh look shows the wanted state and reports `Done`; a connection that drops
after the script began is `Unconfirmed`, never `Done` or `Failed`. Remote PIDs are only identifiers in
display and log text.

Controls come from evidence: Compose projects, systemd units, containers and projects LocalDeck
started itself. Starting a project without containers or units runs its commands as transient user
units through `systemd-run --user` (they outlive the connection, keep their log in the journal, and are
stopped as the unit), which requires systemd and a lingering user manager. System units are offered
only when the account is root or polkit already lets it manage units without a password. Stop is the
service manager's stop or the container engine's stop; Force stop is separate, confirmed, and never
sent by an agent. A process started by hand or inside someone else's unit makes Stop unavailable with
the reason instead of signalling a PID.

Logs are read on demand from `journalctl`, `docker logs` or `podman logs` (or the journal of projects
LocalDeck started), bounded in lines, bytes, time and number of parts, and passed through the shared
redaction (`services/tunnels/log.rs`). Redaction is best effort and the UI says so.

Sharing a remote port goes through `services/remote/tunnels`: an SSH forward on this machine's
loopback (a child process held by the local tunnel supervisor), a `cloudflared` quick or named tunnel
run on the server by a child `ssh` whose wrapper ends the tool when its input closes, or Tailscale
Serve/Funnel applied on the server. Serve/Funnel configuration persists on the server, so LocalDeck
records what it published (machine identity, HTTPS port, mount, target, public flag) in
`remote_addresses` and takes back only what still matches that record. Conflict checks use the
server's live Serve config and open ports.

## Script runner through stdin

All remote commands are constants of LocalDeck (`probe.sh`, `script.rs`, `actions/scripts.rs`,
`logs.rs`, `tunnels/*`). Nothing the user, project or server says is interpolated into a command
string. Dynamic values (project ids, unit names, container ids, folders, argument words) are encoded
one per line on stdin, with newlines, carriage returns and NUL rejected, and read inside the constant
script into `"$variable"` under double quotes. That keeps shell syntax from names and keeps values out
of the server's process list.

A script is sent to the login shell in single quotes (`sh -c '<constant script>' localdeck <mark>`),
so the login shell passes it on unmodified; csh and tcsh are refused. Every call has a random mark
and each section starts with a line `@@ld-<mark> <name>`. `script.rs` splits output into sections;
the server can print arbitrary text, so a section is trusted only because of that per-call mark, and
its contents are still untrusted data. Output is capped at 4 MB, every call has a timeout and a
cancel path that kills the `ssh` child. If the script printed its `begin` mark and the connection
ends before `end`, the outcome is `Answer::Lost`: an action that may have happened is never reported
as a failure or a success. Scripts start after `PRELUDE`, which sets `LC_ALL=C`, a sane `PATH`,
`XDG_RUNTIME_DIR`, the section mark and the `identity()` helper; `probe.sh` additionally starts with
`ulimit -t 10` where the shell allows it.

## Shared SSH connection

`services/remote/connection.rs` keeps at most one shared `ssh` child per remote in a short-lived
pool. It starts `ssh` with `ControlMaster=yes`, `ControlPath=<socket>` and `ControlPersist=no` in a
private (0700) temporary folder, running `cat >/dev/null`, and calls go through the same socket with
`ControlMaster=no`. The child ends when its stdin ends or LocalDeck exits, and an idle connection is
closed after 75 s. Calls per connection are capped at four (a server's default `MaxSessions` is ten),
with a wait for a free slot; starting a connection has a 15 s timeout. When a call over a reused
connection fails before the script began, the pool closes that connection and retries once on a new
one; the same failure on a fresh connection is a real SSH error and is mapped to a sentence with an
optional command to run once in a terminal (unknown host key, changed host key, refused key, shell).

Every connection and script call passes fixed options so terminal settings cannot interfere: `-T`,
`BatchMode=yes`, `ConnectTimeout=10`, `ClearAllForwardings=yes`, `ControlPersist=no`, `ForwardAgent=no`,
`ForwardX11=no`, `PermitLocalCommand=no`, `RemoteCommand=none`, `ServerAliveInterval=5`,
`ServerAliveCountMax=3`. Host key checking stays exactly as configured in the user's `~/.ssh/config`;
LocalDeck never weakens it and never stores a key or password. The control command that adds one
forward runs over the existing shared socket with `-F /dev/null`, so it reads no SSH config. A call
that launches a long-lived tool (`tool_on_remote`) or holds an SSH forward uses a child `ssh` of its
own, supervised by the local tunnel supervisor, because it must hold that connection for its whole
life; the forward's connection is opened with `ControlMaster=yes` on its own socket before the `-O
forward` call adds the one forward.

Forwarding a port here opens a connection with no forward at all, shares it through a socket, checks
the server's identity over that socket, and adds one forward with `ssh -F /dev/null -S <socket> -O
forward -L 127.0.0.1:<free>:<host>:<port>`. `-F /dev/null` is necessary because that call would
otherwise also request the forwards configured in the user's SSH config. Only loopback is bound on
this machine; there is no `-g`, no remote listening socket, and the child ends with LocalDeck.

## Identity check

`identity()` in `script.rs` hashes `/etc/machine-id` with SHA-256 and takes the first 32 hex
characters (or hashes `uname -n` where the file is missing). The first successful refresh stores it in
`remotes.identity`. Every refresh compares it and refuses a different answer ("Another machine answers
at this address…"). Every mutating script (`act_on_host`), every long-lived tool (`tool_on_remote`)
and the SSH forward connection check the same value inside the same connection before doing anything
and stop with an `other-machine` section or a refusal status on a mismatch. The stored identity is
also part of the ownership key of published Tailscale addresses, so a reused address cannot take back
someone else's configuration. This guards an SSH config alias whose host was replaced or an IP that
now points at another machine; removing and adding the remote is the way to accept a new machine.

## Updates

`services/updates` wraps `tauri-plugin-updater` from Rust only; no Tauri capability lets the webview
call the plugin directly. `tauri.conf.json` carries the minisign public key, the fixed GitHub Releases
manifest endpoint (`releases/latest/download/latest.json`) and `requireSignedVersion: true`.
`rules.rs` holds the network-free decisions: a check is due after 24 h, a failure is retried after
1 h, versions must be plain `x.y.z`, download URLs must be the release of that version in
`EnesDemir143/localdeck`, HTTPS redirects stay on GitHub hosts (up to five), release notes are plain
text cut at 600 characters, and a notification is sent at most once per version unless the user
skipped it or notifications are off. `place.rs` decides whether an installation can replace itself:
a macOS app bundle outside a read-only location, or an AppImage identified from Tauri's bundle type
and `APPIMAGE` path; a `.deb` or source build is `Manual` and only leads to the release page. Writable
access is checked before download and again before installing.

One `UpdateStatus` state machine (`Idle`, `Checking`, `UpToDate`, `Available`, `Downloading`,
`Verifying`, `Ready`, `Failed`) lives in `services/updates/mod.rs` and is emitted whole on
`update://changed`; the frontend keeps a small store (`src/stores/update-store.ts`). Download, signature
check and verification use the updater plugin's `Update::download`; `restart` calls `Update::install`
off the async threads, stores a restart marker, and calls `request_restart`, which runs the normal
exit path (closing the MCP socket, tunnels and SSH connections). On the next launch
`restarted_to_update` reads and clears that marker; when it was set the main window is shown even if
the app was started with `--hidden`. A background loop checks the setting and the clock every 60 s,
starting after a 30 s delay; a manual check bypasses the interval. An offline check is a quiet status,
not an error dialog, and is not retried for an hour.

## Local services

The host models (`HostCapabilities`, `Controls`, `ServiceUnit`, `ContainerInfo`, `LocalServices`) are
shared by remotes and this machine. On Linux, `services/local_services.rs` is the local counterpart of
remote control: it runs the same fixed scripts through `Host::Here` (`services/remote/script.rs`)
against `systemctl`, `journalctl`, `docker` and `podman`, computes controls from the account's
capabilities (user units by default, system units only where polkit lets the account act without a
password, Docker/Podman where the account may use them), and reads bounded, redacted logs on demand.
Unlike remotes there is no parent machine identity check and no permission matrix: the UI is the
user's own `/services` page, Linux only, which polls every 10 s while open. Commands are
`get_local_services`, `control_local_service`, `cancel_local_service_action` and
`read_local_service_log`; models are exported to TypeScript like the rest.

## Windows

Each window is a web page and takes around 100 MB, whether anybody looks at it or not. Windows are therefore created when they are needed and let go of a minute after they were closed. The main window comes back on the page it was on, and its size and place are remembered between launches (`tauri-plugin-window-state`).

The main window's page reports when nobody can see it, for example because other windows cover it. The scanner then slows down and sends no updates until it is seen again.

## Structured errors

Do not expose arbitrary debug strings as the entire error contract.

Representative codes:

```text
PROCESS_NOT_FOUND
PROCESS_PERMISSION_DENIED
PROJECT_NOT_FOUND
PORT_SCAN_FAILED
COMMAND_SPAWN_FAILED
DATABASE_ERROR
UNSUPPORTED_OPERATION
TUNNEL_NOT_FOUND
TOOL_UNAVAILABLE
```

Errors should retain a human-readable message and optional safe context.

## Dependency direction

Preferred:

```text
React
  ↓
Tauri commands/events
  ↓
services
  ↓
engine / persistence / platform providers
```

Avoid:

```text
React → SQLite
React → arbitrary shell
React → OS process APIs
engine → React concepts
```
