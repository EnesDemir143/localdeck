# System Architecture

## Principle

> React renders LocalDeck. Rust *is* LocalDeck.

The core discovery/action/persistence logic must remain useful without React so a future CLI could reuse it. A CLI is not part of v0.1.

## High-level architecture

```text
┌────────────────────────────────────────────┐
│ React + TypeScript                         │
│                                            │
│ Projects / Project Detail / Ports / Tunnels│
│ Settings / Search / Command Palette        │
│ Zustand runtime projection + UI state      │
└────────────────────┬───────────────────────┘
                     │ Tauri Commands/Events
┌────────────────────▼───────────────────────┐
│ Rust Application Layer                     │
│                                            │
│ Project and process actions, tunnels,      │
│ settings                                   │
├────────────────────────────────────────────┤
│ Discovery Engine                           │
│ process → tree → project → component/port  │
├────────────────────────────────────────────┤
│ Providers / Platform                       │
│ processes | sockets | open/spawn/signals   │
├────────────────────────────────────────────┤
│ SQLite Persistence                         │
└────────────────────────────────────────────┘
```

## Recommended Rust layout

Adapt to the generated Tauri 2 scaffold instead of forcing filenames that conflict with it.

```text
src-tauri/src/
├── lib.rs
├── state.rs
├── commands/
│   ├── mod.rs
│   ├── projects.rs
│   ├── processes.rs
│   ├── ports.rs
│   ├── actions.rs
│   ├── tunnels.rs
│   ├── remotes.rs
│   ├── agent.rs
│   └── settings.rs
├── engine/
│   ├── mod.rs
│   ├── scanner.rs
│   ├── process_tree.rs
│   ├── project_detector.rs
│   ├── stack_detector.rs
│   ├── classifier.rs
│   ├── port_resolver.rs
│   └── http_probe.rs
├── models/
│   ├── mod.rs
│   ├── project.rs
│   ├── component.rs
│   ├── process.rs
│   ├── port.rs
│   ├── activity.rs
│   ├── tunnel.rs
│   └── settings.rs
├── services/
│   ├── mod.rs
│   ├── project_service.rs
│   ├── process_service.rs
│   ├── action_service.rs
│   ├── tunnels/        supervisor, cloudflared, tailscale
│   └── remote/         servers over ssh, only read
├── mcp/                the same services for coding agents
├── persistence/
│   ├── mod.rs
│   ├── database.rs
│   ├── projects.rs
│   ├── overrides.rs
│   └── settings.rs
└── platform/
    ├── mod.rs
    ├── tool.rs         runs the user's own command-line tools
    ├── macos.rs
    └── linux.rs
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

- Every share and every named tunnel run by LocalDeck is a child process in the foreground. Nothing is left behind as configuration.
- A tunnel goes from connecting to active once the provider confirms it, and back to connecting when it loses its last connection. It has failed when its process ends without having been asked to. A line marked `ERR` in the log is not a failure.
- On quit every child gets `SIGTERM`, and `SIGKILL` after 2 seconds. If LocalDeck is killed instead, the next launch lists the leftovers as started outside LocalDeck.
- The scanner puts the state into the snapshot but never waits for a tool.

The reasons are in the [tunnels design](../superpowers/specs/2027-01-01-tunnels-design.md).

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
