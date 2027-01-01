# Remotes: design and plan

Status: 0.3.0 read-only scope, kept as the design record. Extends the v0.1 design. Where 0.4.0
changed a rule, the pointer is to the
[remote control design](2027-01-01-remote-control-and-updates-design.md); that design is the
present contract for control, logs, sharing, stable stopped groups, permissions and the SSH
connection.

## Scope

This table is the 0.3.0 scope. The 0.4.0 additions and what remains out are in the
[remote control design](2027-01-01-remote-control-and-updates-design.md#part-2--remote-control).

| In | Out |
| --- | --- |
| A device switcher above the sidebar search: this machine, and the remotes you added | A server administration panel |
| Linux servers reached with the user's own `ssh` and keys | Passwords, storing keys, installing anything on the server |
| Projects, ports, Docker and Podman containers, Tailscale Serve and Funnel addresses | CPU graphs, history, a terminal, files |
| Opening and copying an address, and saying which ones lead nowhere | Starting, stopping or changing anything on a remote (added in 0.4.0 where the account allows) |
| The same facts for agents through MCP | Remotes in the menu-bar panel, notifications for remotes |

## Decisions

1. **The system's `ssh`.** It already knows the user's config, agent, keys and jump hosts. LocalDeck
   stores only the target (`box-agent` or `user@host`) and a name.
2. **Nobody is there to answer.** `BatchMode=yes`: an unknown host key or a password prompt is a
   failure that names the command to run once in a terminal. Host key checking is never weakened.
3. **One batched look over a shared connection.** A fixed script, part of LocalDeck, runs once per
   refresh and prints everything. Nothing the user or a server says is ever put into it. It never
   uses `sudo`. 0.4.0 shares one SSH connection between calls and closes it when idle; the
   [architecture](../../architecture/01-system-architecture.md#shared-ssh-connection) holds the
   present connection rules.
4. **Remote facts are their own types.** Remote process ids never reach `known_processes`, so no
   action can signal a local process by a remote number. The local engine is not fed with them either:
   it reads project files from the local disk.
5. **Command lines are not read, except masked cloudflared arguments.** They hold secrets. Process
   names, folders and units are enough. Since 0.4.0, command lines are read only for processes named
   `cloudflared` to find tunnels, with `--token`, credentials contents and URL passwords masked on the
   server before the text leaves it. The security rules are in the
   [remote control design](2027-01-01-remote-control-and-updates-design.md#security-constraints).
6. **Only while someone looks.** A remote is read when it is chosen, every 30 s while its page can be
   seen, and when an agent asks or acts. Nothing is read in the background. Results stay in memory.
   What the user decided, what LocalDeck did and the tunnel addresses it published are stored (0.4.0).
7. **Open never means `localhost`.** An address is opened only if the server publishes it. Otherwise
   the port is shown as not reachable from here. Since 0.4.0 the user can explicitly open it on this
   computer through SSH forwarding; it is then labelled "This Mac only" and nothing is published.
8. **Every launch starts on this machine.** Since 0.4.0 a project on a server can be started where it
   is (as a transient user unit) when the account and the server allow it; see the
   [remote control design](2027-01-01-remote-control-and-updates-design.md).

## What belongs to a project

The folder of a process is the evidence, as on this machine, but the process must also be something
that runs there on purpose.

- Ignored: shells, editors, agents and session hosts (`engine/tooling.rs`), container plumbing
  (`conmon`, `pasta`, `containerd-shim` and the like), and processes inside a container: their folder
  is not a folder of the host.
- The root is the nearest folder above with `.git`, or else the nearest with a manifest.
- Without either, the folder itself counts if the process listens on a port or belongs to a service
  unit, and the folder is neither `/`, a home folder nor part of the system.
- Containers are grouped by their Compose project. One whose folder lies inside a known project joins
  that project. A container without Compose stands for itself. In 0.4.0 a group whose containers and
  units are all stopped stays listed when it belongs to a known project (so it can be started again);
  one with some that failed is partial. Having exited with 0 is not a failure.
- A published address belongs to the project that owns the local port behind it.

What the account may not see is said, not guessed: a port without a visible owner is "Owner not
visible". Run as an ordinary user, that is normal for other users' processes.

## Contract

- Models: `src-tauri/src/models/remote.rs` and `remote_access.rs`, exported to `src/types/generated/`.
- Service: `src-tauri/src/services/remote/` with `ssh.rs` (arguments, failures), `connection.rs`
  (shared connection), `script.rs` (`Host`, stdin input, identity, sections), `probe.sh` and
  `probe.rs` (the script and its sections), `containers.rs`, `compose.rs` (facts to snapshot),
  `candidates.rs`; 0.4.0 adds `capabilities.rs`, `units.rs`, `logs.rs`, `access.rs`, `activity.rs`,
  `sharing.rs`, `actions/` and `tunnels/`.
- Commands: `src-tauri/src/commands/remotes.rs`; wrappers in `src/lib/tauri.ts`.
- Tables: migration 3 creates `remotes(id, target UNIQUE, name, created_at)`; migration 4 adds
  `alias`, `identity`, `position`, `agent_access` and the tables `remote_projects`, `remote_activity`,
  `remote_addresses` and `domain_shares`.
- Routes: `/remotes/:remoteId/projects/:projectId`, `/remotes/:remoteId/services`,
  `/remotes/:remoteId/ports`, `/remotes/:remoteId/tunnels`, `/remotes/:remoteId/activity` and
  `/remotes/:remoteId/settings`. The route decides which device the sidebar shows; Settings keeps the
  last one.

## Interface

- The switcher is a button above the search field with the device's name. Its menu lists this machine,
  the remotes, `Add remote…` and, for the chosen remote, `Remove…`.
- In 0.4.0 the remote sidebar shows its projects, then Services, Ports, Tunnels, Activity, Remote
  settings and Settings. Adding a project and the right-click menu are about this machine and are not
  there.
- Every remote page names its server. Actions that would act on this machine are never silently
  substituted for one on the server; unsupported actions are disabled with the reason.
- A failed refresh keeps the last facts, marked with their age and the reason.

## Limits

- Linux only: the script reads `/proc`.
- A target is checked before use: it can't begin with `-` or hold spaces, so `ssh` never reads it as
  an option.
- Since 0.4.0 the connection is shared between calls (`ControlMaster=yes` through a private socket,
  `ControlPersist=no`), closed after 75 s idle and with LocalDeck; at most four calls at once. See the
  [architecture](../../architecture/01-system-architecture.md#shared-ssh-connection).
- Answers are cut at 4 MB and given up after 20 s.

## Tests

- Unit: target check, recorded `ssh` failures, every section of the script's output, grouping.
- Integration (`src-tauri/tests/remotes.rs`, `remote_actions.rs`, `remote_logs.rs`,
  `remote_tunnels.rs`): the real commands against stand-in `ssh`, server tools, `cloudflared` and
  `tailscale`; the real probe script in `sh` on Linux.
- Frontend: behaviour through the fake backend.
- By hand: a real server; mutating checks only on a disposable machine or with explicit approval.
- Stand-ins and what each test covers: [testing](../../quality/01-testing-and-acceptance.md#how-the-stand-ins-work).
