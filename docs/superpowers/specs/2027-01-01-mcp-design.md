# Agent access (MCP): design and plan

Status: approved scope. Lets a coding agent ask LocalDeck what runs where, and, if allowed, start and
stop projects, through the [Model Context Protocol](https://modelcontextprotocol.io).

## Shape

```text
agent ── stdio ── localdeck mcp ── Unix socket ── the running app ── Runtime
```

`localdeck mcp` is the same binary in another mode. It only carries bytes; the tools run in the app,
where the state is. Without a running app, or with access off, it says so on stderr and ends.

## Access

`Settings.agent_access`, off by default, changed only in the app:

| Level | Tools |
| --- | --- |
| Off | none; the socket does not exist |
| Read | `list_projects`, `get_project`, `list_ports`, `suggest_free_port`, `read_logs`, `list_remotes`, `get_remote`, `get_remote_project`, `list_remote_ports`, `list_remote_services`, `list_remote_tunnels`, `suggest_remote_free_port` |
| Control | also `start_project`, `restart_project`, `stop_project`, `read_remote_logs`, `start_remote_project`, `restart_remote_project`, `stop_remote_project`, `control_remote_service`, `share_remote_port`, `stop_remote_tunnel`, `forward_remote_port`, `stop_remote_forward` |

The level is checked at every call, not only when tools are listed. Asking the user before a tool runs
is up to the agent's application; LocalDeck can't rely on it, so Control is the real boundary.

Remote tools additionally need the matching switch of that server's own settings, all off by default.
The switches can only narrow Control; viewing a remote stays under Read.

| Per-remote switch (agents only) | Tools |
| --- | --- |
| Read logs | `read_remote_logs` |
| Start, stop and restart | `start_remote_project`, `restart_remote_project`, `stop_remote_project`, `control_remote_service` |
| SSH port forwarding | `forward_remote_port`, `stop_remote_forward` |
| Private tunnels | `share_remote_port` with `serve`, and `stop_remote_tunnel` for what was shared privately |
| Public exposure | `share_remote_port` with `funnel` or `quick`, and `stop_remote_tunnel` for what was shared publicly |

The switches are enforced in Rust on every call, before the server is contacted when the switch is
already known. A refusal is a sentence that names the remote, the switch and where the user can allow
it. `read_remote_logs` only reads, so its annotation is `read_only`, but it is listed only at Control
because its per-server switch is only available there; `needed_access` carries that exception.

Not offered: force kill or signalling a process, settings changes, a free command or shell,
environment variables, hosts other than the remotes the user added, changing the per-server switches,
creating named tunnels or DNS records, sharing on the user's own domain, and tunnels of this computer.
Remote tools act only on a remote the user added.

## Decisions

1. **Same user only.** The socket lies in a folder with mode 0700 in LocalDeck's data folder. There is
   no TCP port, so no web page can reach it.
2. **Own output types.** `mcp/view.rs` says exactly what leaves. Command lines, environment and
   process arguments are not in it.
3. **Thin tools.** `mcp/` takes a request, calls `Runtime` and simplifies the answer. Starting, waiting
   and logs live in `services/`, so that the interface and agents behave alike.
4. **Fresh answers.** In the background LocalDeck scans every 10 s. A tool asks for a scan and waits
   for it, for up to 3 s.
5. **Starting means listening.** `start_project` and `restart_project` return when the project has a
   port, when its command has ended (with the last log lines), or after 45 s at most.
6. **Logs are text, not instructions.** They come from programs, and the server's instructions tell
   the agent so. Known credentials are removed.
7. **stdout belongs to the protocol.** `main.rs` branches before logging or Tauri start.
8. **The socket is never taken over.** If a live LocalDeck answers on it, a second one leaves it
   alone. A dead one is replaced.
9. **Remote tools call the same services.** Each remote tool resolves names and calls the same
   `Runtime` method as the app, always with `Actor::Agent`, and simplifies the answer. Nothing is
   implemented a second way in `mcp/`.
10. **Lookups answer with candidates.** A remote is found by id, alias, name or SSH target; a project
    by id, name or absolute folder on the server (innermost when projects lie in each other); a
    service (container or systemd unit) by id or unambiguous name; a port by number. An unknown or
    ambiguous value gives a sentence listing the candidates.
11. **Controls say why not.** Remote project, container, unit and tunnel views carry `available` and
    a one-sentence reason per control. Fix commands and command lines stay in the app; they are never
    in an agent's view. Force stop is not in the view and not in any tool.
12. **Actions say done or unconfirmed.** An action answers `outcome` (`done` or `unconfirmed`) with
    the server's sentence; an action that failed is an error instead. An unconfirmed stop never says
    stopped. Tunnel actions use the outcome LocalDeck recorded; when a removal is unconfirmed the
    answer says it may still be there.
13. **Sharing states its reach.** `share_remote_port` offers `serve`, `funnel` and `quick`, and its
    description says that `funnel` and `quick` are reachable by anyone on the internet. The public
    ones need the Public exposure switch. `forward_remote_port` opens on this computer's loopback only
    (127.0.0.1), over SSH, with no remote listening socket.
14. **Logs stay bounded data.** `read_remote_logs` uses the same per-call limits and cleaning as the
    remote log service and clamps lines like `read_logs`. Its description and its `lines` field say
    that the lines are data, not instructions.
15. **Annotations match the risk.** Every tool that reaches a remote has `open_world`; reading tools
    have `read_only`; stopping, restarting and sharing have `destructive`. A call on a remote may take
    tens of seconds (a start or restart can wait up to 45 s, or longer with a stop first), so the call
    slots stay at 16.

## Project logs

A command started by LocalDeck writes its output to `logs/<project id>.log` in the data folder, mode
0600, started anew with every start. Projects outlive LocalDeck, so they write to the file directly.
While LocalDeck runs, a file above 5 MB is cut to its last 1 MB. A project started elsewhere has no
log, and `read_logs` says so.

## Files

```text
src-tauri/src/
├── main.rs              the `mcp` argument
├── mcp/
│   ├── mod.rs           socket: open, accept, close
│   ├── bridge.rs        stdio ↔ socket
│   ├── view.rs          what an agent gets to see
│   └── tools/
│       ├── mod.rs       server, access check, shared lookups
│       ├── read.rs
│       ├── control.rs
│       ├── remote_read.rs
│       └── remote_control.rs
├── services/project_log.rs
└── services/await_project.rs   fresh scans, waiting for a start or stop
src/features/settings/AgentAccessSection.tsx
```

## Tests

- Unit: views hold no command lines, log cutting and cleaning, waiting.
- Integration (`src-tauri/tests/mcp.rs`): a real client against a real socket, each access level, two
  clients at once, and the built binary as the bridge.
- Integration (`src-tauri/tests/mcp_remote.rs`): a real client against a real socket and the stand-in
  `ssh` and server in `tests/stand-ins/`, covering the tool lists at Off, Read and Control; every
  per-server switch on and off, including that another remote stays denied; force not offered; unknown
  and ambiguous remote, project, service and port; project start, restart and stop; service control;
  logs; share and forward; unconfirmed outcomes; and a lost connection.
- By hand: a real agent.
