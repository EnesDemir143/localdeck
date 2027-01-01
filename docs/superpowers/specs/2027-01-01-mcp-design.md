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
| Read | `list_projects`, `get_project`, `list_ports`, `suggest_free_port`, `read_logs`, `list_remotes`, `get_remote` |
| Control | also `start_project`, `restart_project`, `stop_project` |

The level is checked at every call, not only when tools are listed. Asking the user before a tool runs
is up to the agent's application; LocalDeck can't rely on it, so Control is the real boundary.

Not offered: force kill, signalling a process, tunnels, settings, free commands, changes on a remote.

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
│       ├── mod.rs       server, access check
│       ├── read.rs
│       └── control.rs
├── services/project_log.rs
└── services/await_project.rs   fresh scans, waiting for a start or stop
src/features/settings/AgentAccessSection.tsx
```

## Tests

- Unit: views hold no command lines, log cutting and cleaning, waiting.
- Integration (`src-tauri/tests/mcp.rs`): a real client against a real socket, each access level, two
  clients at once, and the built binary as the bridge.
- By hand: a real agent.
