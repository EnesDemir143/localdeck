# v0.1 MVP Scope

Tunnels, remotes, agent access, remote control and in-app updates came after v0.1. This document describes v0.1 only; their scope is in the designs of [tunnels](../superpowers/specs/2027-01-01-tunnels-design.md), [remotes](../superpowers/specs/2027-01-01-remotes-design.md), [agent access](../superpowers/specs/2027-01-01-mcp-design.md) and [remote control and updates](../superpowers/specs/2027-01-01-remote-control-and-updates-design.md).

## Required

### Project discovery

- Scan accessible processes approximately every 2 seconds while a window can be seen, less often otherwise.
- Resolve a usable working directory when the OS exposes one.
- Detect project roots from Git/workspace/language markers.
- Group multiple related processes under one project.
- Recognize common monorepo/workspace markers.
- Remember previously discovered projects after they stop.
- Allow a project to be ignored.
- Allow display-name and primary-URL overrides.

### Process model

- PID and parent PID.
- Executable/name.
- Command/arguments when accessible.
- Working directory when accessible.
- CPU usage.
- Memory usage.
- Start time/uptime when accessible.
- Access state: full, partial, or unavailable.
- Parent/child process-tree awareness.
- Origin state when relevant: externally started or LocalDeck-managed.

### Components

Normalize related process trees into logical components.

Minimum component kinds:

- Web
- API
- Worker
- Database
- Cache
- Queue
- Bundler
- Watcher
- Desktop
- CLI
- Runtime
- Other

Component classification may be imperfect, so overrides must remain possible. Do not display confidence scores to users.

### Stack/framework detection

Detect common technologies from project files/dependencies, including enough coverage to make the app useful for typical projects:

- React
- Vite
- Next.js
- Nuxt
- Astro
- Tauri
- Bun
- Node.js
- TypeScript
- Rust/Cargo
- Laravel/PHP
- Python projects (`pyproject.toml`)
- Go modules/workspaces
- Docker/Compose marker presence

Docker presence is only stack metadata in v0.1; Docker management is out of scope.

### Ports

- Discover listening TCP sockets and associated PIDs when the OS permits.
- Associate ports through PID -> component -> project.
- Support IPv4 and IPv6.
- Show unassigned listening ports when a reliable project relationship does not exist.
- Identify likely HTTP ports.
- Probe only already-discovered local listening ports with a short timeout.
- Never perform broad localhost/network scanning.
- Choose a primary URL using deterministic heuristics plus user override.

### Project persistence

Persist:

- root path;
- display name;
- first/last seen;
- favorite flag if implemented in UI;
- ignored flag;
- primary URL override;
- primary start command;
- preferred editor override if project-specific;
- bounded activity events.

Do not persist continuous CPU/RAM/process/socket samples.

### Project actions

Required actions:

- Open primary URL.
- Copy URL.
- Open project folder.
- Open project in configured editor.
- Open a terminal at project root using platform behavior.
- Gracefully terminate an individual process.
- Force-kill an individual process after explicit user action.
- Stop a project by terminating LocalDeck's selected project root processes.
- Restart a project when a usable primary start command is known.
- Start a stopped project when a usable primary start command is known.

A normal Stop must not silently escalate to force-kill.

### Start commands

v0.1 must at minimum:

- discover `package.json` scripts;
- determine the package manager from the project/lockfiles where practical;
- let the user select a script as the primary start command;
- persist the resulting executable/arguments/cwd representation;
- spawn without an arbitrary shell where normal executable + arguments are sufficient.

Supporting additional command sources is allowed only if it does not delay core acceptance criteria.

### UI

Required routes/surfaces:

- Sidebar with every project.
- Project detail.
- Global Ports screen.
- Settings.
- Command palette.
- Native tray/menu-bar menu.

Required project states:

- Running.
- Partial.
- Stopped.
- Attention.

Required project detail information:

- status;
- detected stack;
- root path;
- ports;
- aggregated CPU/memory;
- components;
- collapsible process diagnostics;
- recent activity.

### Search / command palette

Search should match at least:

- project name;
- root path;
- port;
- component/framework text.

Command palette must expose useful project actions rather than acting as a decorative search dialog.

### Settings

Required:

- theme: system/light/dark;
- launch at login;
- preferred editor;
- remembered projects behavior;
- ignored projects management.

A global shortcut is optional for v0.1 and must not block release.

### Activity

Store meaningful transitions only:

- project started;
- project stopped;
- process/component crash when inferable;
- port opened;
- port closed;
- port conflict/attention event.

Keep storage bounded; the default implementation should retain only a small recent history (for example ~500 events globally), not an audit archive.

## Explicit non-goals for v0.1

Do **not** implement:

- Windows support.
- Cloud sync.
- Accounts/authentication.
- Required analytics/telemetry.
- LLM/AI classification.
- Docker container management.
- Kubernetes.
- Log viewer. Since v0.2, the log of a tunnel that LocalDeck started is the one exception.
- Embedded terminal emulator.
- `.env`/secret manager.
- Database client.
- HTTP/API client.
- Network packet inspection.
- Request tracing.
- Multi-command launch profiles.
- Automatic process restart/supervision.
- Plugin/extension system.
- Separate LocalDeck CLI.
- Dependency graph visualization.
- Historical metrics/time-series monitoring.

These can be future roadmap items. They are not reasons to enlarge the initial architecture.

## What later releases added

The v0.1 non-goals above describe the first release only. In order:

- **0.2.0:** share a local port through Cloudflare or Tailscale, find and run existing Cloudflare named tunnels, a Tunnels page with QR code and log, a menu-bar panel.
- **0.3.0:** remotes read over SSH, and agent access through MCP with optional project control on this machine.
- **0.4.0:** in-app updates; control of Linux servers (projects, containers, systemd services, logs, stopped projects, CPU and memory, pinned and renamed projects, launch profiles, activity, free ports); ports of a server opened here over SSH or shared with the server's tools; an address on the user's own domain behind Cloudflare Access; signing in to Cloudflare and Tailscale from the Share dialog; per-server agent permissions and 14 new agent tools; Docker, Podman and systemd on Linux; Linux `.deb` and AppImage packages.

What is not built stays out of scope: Windows, a remote shell, installing an agent on a server, automatic `sudo`, managing processes LocalDeck cannot identify, terminal multiplexers, and cloud sync.
