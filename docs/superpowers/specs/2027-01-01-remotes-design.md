# Remotes: design and plan

Status: approved scope. Extends the v0.1 design. LocalDeck stays about your projects; a remote only
changes which machine they are on.

## Scope

| In | Out |
| --- | --- |
| A device switcher above the sidebar search: this machine, and the remotes you added | A server administration panel |
| Linux servers reached with the user's own `ssh` and keys | Passwords, storing keys, installing anything on the server |
| Projects, ports, Docker and Podman containers, Tailscale Serve and Funnel addresses | CPU graphs, history, logs, a terminal, files |
| Opening and copying an address, and saying which ones lead nowhere | Starting, stopping or changing anything on a remote |
| The same facts for agents through MCP | Remotes in the menu-bar panel, notifications for remotes |

## Decisions

1. **The system's `ssh`.** It already knows the user's config, agent, keys and jump hosts. LocalDeck
   stores only the target (`cx33-agent` or `user@host`) and a name.
2. **Nobody is there to answer.** `BatchMode=yes`: an unknown host key or a password prompt is a
   failure that names the command to run once in a terminal. Host key checking is never weakened.
3. **One connection per look.** A fixed script, part of LocalDeck, runs once and prints everything.
   Nothing the user or a server says is ever put into it. It only reads, and never uses `sudo`.
4. **Remote facts are their own types.** Remote process ids never reach `known_processes`, so no
   action can signal a local process by a remote number. The local engine is not fed with them either:
   it reads project files from the local disk.
5. **Command lines are never read.** They hold secrets. Process names, folders and units are enough.
6. **Only while someone looks.** A remote is read when it is chosen, every 30 s while its page can be
   seen, and when an agent asks. Nothing is read in the background. Results stay in memory.
7. **Open never means `localhost`.** An address is opened only if the server publishes it. Otherwise
   the port is shown as not reachable from here.
8. **Every launch starts on this machine.**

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
  that project. A container without Compose stands for itself. A group without a running container is
  not listed; one with some that failed is partial. Having exited with 0 is not a failure.
- A published address belongs to the project that owns the local port behind it.

What the account may not see is said, not guessed: a port without a visible owner is "Owner not
visible". Run as an ordinary user, that is normal for other users' processes.

## Contract

- Models: `src-tauri/src/models/remote.rs`, exported to `src/types/generated/`.
- Service: `src-tauri/src/services/remote/` with `ssh.rs` (arguments, failures), `probe.sh` and
  `probe.rs` (the script and its sections), `containers.rs`, `compose.rs` (facts to snapshot),
  `candidates.rs`.
- Commands: `src-tauri/src/commands/remotes.rs`; wrappers in `src/lib/tauri.ts`.
- Table `remotes(id, target UNIQUE, name, created_at)`.
- Routes: `/remotes/:remoteId/projects/:projectId`, `/remotes/:remoteId/ports`,
  `/remotes/:remoteId/tunnels`. The route decides which device the sidebar shows; Settings keeps the
  last one.

## Interface

- The switcher is a button above the search field with the device's name. Its menu lists this machine,
  the remotes, `Add remote…` and, for the chosen remote, `Remove…`.
- On a remote the sidebar shows its projects, then Ports, Tunnels and Settings. Activity is about this
  machine and is left out.
- Every remote page names its server. Actions that would act on this machine are not there.
- A failed refresh keeps the last facts, marked with their age and the reason.

## Limits

- Linux only: the script reads `/proc`.
- A target is checked before use: it can't begin with `-` or hold spaces, so `ssh` never reads it as
  an option.
- `ControlMaster=no`: an existing shared connection is used, but none is left behind.
- Answers are cut at 4 MB and given up after 20 s.

## Tests

- Unit: target check, recorded `ssh` failures, every section of the script's output, grouping.
- Integration (`src-tauri/tests/remotes.rs`): the real commands against a stand-in `ssh`; the real
  script in `sh` on Linux.
- Frontend: behaviour through the fake backend.
- By hand: a real server.
