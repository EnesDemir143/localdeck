# IPC, State & Persistence

## Source of truth

Rust owns canonical runtime state.

React maintains a projection for rendering, not an independent competing interpretation.

## Runtime snapshot

A practical conceptual model:

```text
AppSnapshot
- projects[]
- ports[]
- tunnels
- scanner_status
- updated_at
```

Project concept:

```text
Project
- id
- name
- root_path
- runtime_status
- attention[]
- stack[]
- components[]
- primary_url?
- metrics
- first_seen_at
- last_seen_at
```

Component concept:

```text
Component
- id
- name
- kind
- technology?
- process_ids[]
- ports[]
- status
- metrics
```

Process concept:

```text
ProcessInfo
- pid
- parent_pid?
- name
- executable?
- args[]
- cwd?
- cpu_usage
- memory_bytes
- started_at?
- access_level
- origin
```

Port concept:

```text
PortInfo
- address
- port
- transport
- pid(s)
- project_id?
- component_id?
- application_protocol?
- is_http
- url?
```

Tunnel concept:

```text
TunnelOverview
- tunnels[]
- cloudflared        state of the tool
- tailscale          state of the tool
- account_checked

Tunnel
- id
- remote_id?         none for this machine
- provider
- status
- reach              public, invited, tailnet, access or this device
- routes[]           address and local service
- local_port?
- managed            started by this LocalDeck
- error?
```

Use concrete Rust/TypeScript types generated or kept in sync by tests/compile checks. Do not rely on `any`.

Two things are deliberately outside `AppSnapshot`:

- **A remote's snapshot** (`RemoteSnapshot`): projects, services, ports, addresses, tunnels, tool state and notes, read on demand from `refresh_remote`. The scanner never reads a server; the frontend keeps the last answer per remote in its own store.
- **The update status** (`UpdateStatus`): phase, install mode (`selfInstall` or `manual`), current and newer version, plain-text notes, skipped flag, progress, last checked time and error. It is emitted whole on `update://changed`; `get_update_status` returns the current value.

A remote's tunnel uses the same `Tunnel` type as the local list, with `remoteId` set; `sshForward`
is a port opened on this machine. Host models shared with Linux services are in
`models/host.rs`: `HostCapabilities`, `Availability`, `Controls`, `ServiceUnit`, `ContainerInfo`,
`ControlTarget`, `ControlAction` and `ActionOutcome`.

## Tauri IPC

### Commands

Commands are for explicit request/response actions. The current surface, by area:

```text
snapshot / settings      get_snapshot, get_settings, update_settings, get_agent_setup,
                         list_editors, list_terminals
projects                 set_project_override, ignore_project, set_primary_command,
                         set_component_kind, set_project_favorite, forget_project,
                         forget_stopped_projects, refresh_project, list_project_scripts,
                         get_project_icon, set_launch_profiles, dismiss_attention,
                         pick_and_add_project, export_overrides, import_overrides
local control            start_project, restart_project, stop_project, force_stop_project,
                         terminate_process, force_kill_process, suggest_free_port,
                         open_project_url, open_port_url, open_project_folder,
                         open_project_editor, open_project_terminal, open_process_cwd
local tunnels            share_port, run_named_tunnel, stop_tunnel, refresh_tunnels,
                         get_tunnel_log, open_tunnel_url, open_tunnel_setup, get_tunnel_qr
own domain / sign-in     prepare_domain, check_domain, open_access_settings, share_on_domain,
                         sign_in_tool, cancel_sign_in
remotes                  list_remotes, list_remote_candidates, add_remote, remove_remote,
                         refresh_remote, open_remote_address, set_remote_alias, order_remotes,
                         set_remote_agent_access, set_remote_project_name,
                         set_remote_project_favorite, forget_remote_project,
                         list_remote_project_scripts, set_remote_primary_command,
                         set_remote_launch_profiles, start_remote_project, control_remote,
                         cancel_remote_action, read_remote_log, suggest_remote_free_port,
                         list_remote_activity, clear_remote_activity, share_remote_port,
                         run_remote_tunnel, stop_remote_tunnel, get_remote_address_qr
local services (Linux)   get_local_services, control_local_service,
                         cancel_local_service_action, read_local_service_log
updates                  get_update_status, check_for_updates, download_update,
                         restart_to_update, skip_update, open_update_release
activity                 list_activity, clear_activity
windows / tray / app     show_main_window, show_main_page, page_visibility_changed,
                         resize_tray_panel, hide_tray_panel, quit_app
```

Names may follow Rust/Tauri conventions, but keep commands narrow and intention-revealing.

Never expose a generic `exec(command: string)` command to the frontend.

`share_port` takes the id of a port, never an address. `open_tunnel_url` and `get_tunnel_qr` take the id of a tunnel and the number of its route. The log is the only part of a tunnel that is fetched separately, because it is long and rarely looked at. `prepare_domain` takes the typed host name and reserves it; `share_on_domain` takes a port id and a host name that was prepared. `download_update` and `skip_update` take the offered version and are refused when it differs from what the user was shown.

Remotes are not part of `AppSnapshot`: a server is read when its page asks (`refresh_remote`), not by the scanner. `open_remote_address` takes the id of an address from the last answer, never a URL. Remote actions take a `ControlTarget` (`project`, `container` or `unit` with an id from that answer), never an arbitrary command; `control_remote` and `start_remote_project` return an `ActionOutcome` and the page reads the server again afterwards. Remote project scripts and the chosen start command come from files read on the server through fixed scripts, not from the page.

### Events

For v0.1 prefer a simple runtime update event:

```text
runtime://updated
```

Payload may be the current snapshot.

At startup:

```text
React → get_snapshot()
Rust  → snapshot
React subscribes to runtime://updated
```

A full local snapshot every ~2 seconds is acceptable at expected desktop scale. While nobody can see the main window, its page says so (`page_visibility_changed`) and gets no updates; it receives a current snapshot as soon as it is seen again.

A second whole-payload event carries updates:

```text
update://changed   UpdateStatus
```

Nothing else competes with the snapshot: remote answers are returned by the `refresh_remote` call that asked (deduplicated in Rust and in the frontend store), tunnel logs are fetched on demand, and update progress is only emitted while a download or state change is under way. One-off notifications use the existing action-failure event.

## Zustand

The frontend has four stores:

### Runtime store

Contains the Rust-owned local projection:

- projects;
- ports;
- tunnels (the local and remote tunnels in one list, each with `remoteId`);
- scanner status;
- updated timestamp.

### Remote store

Holds the list of remotes, the last `RemoteSnapshot` and error per remote, the device shown on pages that belong to none, pending action phases, and the add/remove dialog state. A refresh joins the one already under way; every action triggers a re-read after its outcome is known. Permanent decisions (alias, order, agent switches, names, favourites, start commands, launch profiles) go through their commands and update the store only with the returned value.

### Update store

Holds the last `UpdateStatus`, initialised by `get_update_status` and replaced by each `update://changed` event. An error loading it is ignored: updates are an extra and the app works without them.

### UI store

Contains frontend-only state:

- selected filters;
- search;
- command-palette state;
- expanded/collapsed diagnostics.

Do not persist transient runtime metrics through frontend local storage.

## SQLite ownership

SQLite is Rust-owned.

Do not give React direct SQL access, even though Tauri plugins can technically make that possible.

Use `rusqlite` or an equivalently small Rust-side solution.

## Data model

The schema is `PRAGMA user_version` 4 after four append-only migrations. Earlier migrations are shipped and are not edited.

### Migration 1: local projects

`projects` (`id`, `root_path UNIQUE`, `display_name_override`, `first_seen_at`, `last_seen_at`, `favorite`, `ignored`), `project_overrides` (`project_id`, `primary_url`, `primary_command`, `preferred_editor`, `component_overrides`), `activity` (`id`, `project_id`, `event_type`, `metadata`, `created_at`) and `settings` (`key PRIMARY KEY`, `value`).

### Migration 2: local preferences

`project_overrides` gains `launch_profiles`, `auto_restart` and `preferred_terminal` (JSON or scalar values; missing/invalid means default).

### Migration 3: remotes as read-only devices

`remotes` (`id`, `target UNIQUE`, `name`, `created_at`).

### Migration 4: remote control, own domains and update records

```text
remotes                     adds alias, identity, position, agent_access
remote_projects             per (remote_id, project_id): name, root_path, display_name,
                            favorite, primary_command, launch_profiles, last_start,
                            last_seen_at; up to 200 per remote, favourites never forgotten
remote_activity             per remote: kind, target, project_id, result, detail,
                            by_agent, created_at; latest 500 per remote
remote_addresses            what LocalDeck published with Tailscale on a remote:
                            machine identity, https_port, mount, service, public,
                            created_at; primary key (remote_id, https_port, mount)
domain_shares               host_name PRIMARY KEY, tunnel_id, protected, local_port,
                            local_host_header, created_at
```

Readable JSON in `agent_access`, `launch_profiles`, `primary_command` and `last_start` falls back to the default (`RemoteAgentAccess::default()` denies every agent permission) when it can't be decoded. `remotes.identity` is the first 32 hex characters of the server's machine id hash; `0.3.0` remotes have none until their next successful refresh.

### Settings and update values

`settings` is a typed key/value table. User settings are `theme`, `launchAtLogin`, `preferredEditor`, `forgetAfterDays`, `preferredTerminal`, `notificationsEnabled`, `globalShortcut`, `agentAccess` and `checkForUpdates` (default `true`). Update memory shares the same table but is not a user setting:

```text
updateCheckedAt          epoch ms of the last answer from GitHub
updateSkippedVersion     version the user skipped
updateNotifiedVersion    last version announced by a native notification
updateRestarting         true between installing and the next launch
```

A missing or unreadable update value counts as nothing remembered. Importing a backup never sets `agentAccess` or `checkForUpdates`.

### What stays in memory

What a server answers stays in memory and has no table, and so do CPU/memory samples, tunnel logs and remote snapshots. Tailscale Serve/Funnel addresses on a remote are read from the server; only the ones LocalDeck published are recorded in `remote_addresses`. Domain shares record which tunnel an address belongs to and how it was shared last; the tunnel credentials and certificate remain in `cloudflared`'s own files.

## Activity retention

Bound storage:

- local activity: latest 500 events across all projects, trimmed transactionally after inserts;
- remote activity: latest 500 events per remote, trimmed on insert; a remote's events are deleted with it (`ON DELETE CASCADE`);
- remote remembered projects: at most 200 per remote; favourites are never pruned by that trim;
- activity stores target, action, result, one-sentence detail and time, never command lines, environment, logs or snapshots.

No historical metrics table exists.

## Database migrations

- Store the DB in the normal Tauri application data directory.
- Do not write app data into the project source tree.
- Migrations are tested against an empty temporary DB and re-opening.
- A database failure is not reported as successful discovery; the app runs with an in-memory DB and a persistence notice.
- `PRAGMA user_version` is checked before migrating: a database newer than the app supports is refused with "update LocalDeck to open it". This is why 0.3.0 cannot open a 0.4.0 database after it was migrated to version 4.
- Migrations are append-only and run in a transaction each; WAL and foreign keys are on.

## Persistence timing

Write when meaningful data changes:

- project first discovered; last-seen updates at a throttle, not every scanner tick;
- project override, launch profile, favourite, ignore or name changed;
- setting or update memory changed;
- activity transition emitted (local or remote);
- a remote added, removed, renamed, reordered, given a permission or remembered project choice, or a start recorded;
- an own-domain address reserved or shared, or a remote Tailscale address published or taken back.

Do not write CPU/memory updates, remote snapshots, tunnel logs, or what a server returned.
