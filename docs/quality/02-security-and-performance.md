# Security & Performance Constraints

## Threat model

LocalDeck is local software with unusually powerful capabilities:

- inspecting processes;
- discovering sockets;
- sending termination signals;
- spawning development commands;
- opening local files/apps/URLs;
- making a local port reachable from outside through a tunnel;
- connecting to the user's servers with the user's keys;
- answering, and if allowed obeying, coding agents.

The design must minimize the authority exposed to the webview.

## Tauri command surface

Expose task-specific commands.

Good:

```text
terminate_process(pid)
force_kill_process(pid)
start_project(project_id)
open_project_folder(project_id)
```

Bad:

```text
exec(any_string)
run_shell(command)
write_any_file(path, contents)
query_sql(sql)
```

Do not grant frontend shell/filesystem/database powers merely for convenience.

## Capabilities

Keep Tauri capabilities/permissions minimal.

Only add official plugins/capabilities required for implemented features.

Do not enable broad shell execution for frontend code.

## Process safety

Before destructive actions:

- look up the latest process model;
- handle a process disappearing between click and action;
- avoid targeting unrelated processes due to stale PID state;
- return a structured error on permission failure.

Normal Stop/Terminate must be graceful.

Force Kill must be user-explicit.

## Spawn safety

Persist normalized executable + args + cwd.

Do not interpolate user-controlled strings into a shell command unless a feature explicitly requires shell semantics and escaping has been designed.

v0.1 does not need arbitrary user shell scripts.

## Sharing

A share lets others reach one local server. Who that is depends on the way of sharing:

| Way | Who can open it |
| --- | --- |
| Tailscale Serve | devices on the user's tailnet, as far as its access rules allow |
| Cloudflare Quick Tunnel with invited emails | people who confirm an invited email address |
| Cloudflare Quick Tunnel, Tailscale Funnel | anyone with the link |
| Cloudflare named tunnel | shown as public; LocalDeck cannot see protection set up at Cloudflare |

Rules:

- Nothing is shared without the user starting it. The dialog says who will be able to open the address.
- The page sends a port's id. Rust takes the address from the port it found, so the page cannot share anything else.
- `cloudflared` and `tailscale` run with separate arguments, never through a shell. Invited emails are checked first, so that none can be read as an option.
- A Quick Tunnel ignores `~/.cloudflared/config.yml`, because its rules would publish another service than the chosen one.
- LocalDeck never installs a tool, signs in, creates a named tunnel or changes DNS. It shows a command to copy and does not run it.
- LocalDeck never runs `pkill` or `tailscale serve reset`. It stops one foreign tunnel at a time, and only after asking.
- Looking up named tunnels contacts Cloudflare. It happens only while the Tunnels page is open, never from the scanner.
- Tokens and credentials are not kept with a tunnel. They are removed from its log lines before those are stored. Logs are bounded and stay in memory.
- Only addresses that LocalDeck holds for a known tunnel are opened in the browser.

## Remotes

- Only the system's `ssh` connects, without prompts and with host key checking as the user configured it.
- The script is fixed and part of LocalDeck. It only reads and never uses `sudo`. Its CPU time is limited, so that a mistake can't leave a busy process behind.
- A target is checked before use and passed as one argument after `--`.
- What a server prints is untrusted: bounded, parsed without trusting its shape, and never run. Only `http` and `https` addresses can be opened.
- Remote process ids have their own type of record and can't be signalled.
- A server is contacted only while its pages can be seen, or when an agent asks.

## Agent access

- Off by default, and turned on only in the app. A backup can't turn it on.
- A Unix socket in a folder only the user can enter. No TCP port, so a web page can't reach it.
- The level is checked at every call. The user's confirmation in the agent's application is not a boundary LocalDeck relies on.
- Answers hold no command lines, arguments or environment. Logs are cleaned of known credentials, which can't catch every secret.
- Names and logs come from programs and servers. An agent is told to treat them as data, which lowers the risk of injected instructions but doesn't remove it.
- An agent can't force-kill, open a tunnel, change settings, run a free command or change a remote.

## HTTP probing

Only probe endpoints already discovered as local listening sockets.

Never scan port ranges, LAN hosts, or external addresses.

Use a short timeout and minimal request.

Do not follow arbitrary redirects to external networks as part of protocol detection; disable or tightly limit redirects.

## Filesystem reads

Project detection reads small project metadata files.

Do not recursively ingest source code.

Apply reasonable file-size limits before parsing metadata/manifests.

Treat parse errors as a detection miss/diagnostic, not an app crash.

## SQLite

- DB lives in application data.
- Use parameterized statements.
- Use migrations.
- Keep event retention bounded.
- Never store arbitrary process environment variables; they can contain secrets.

## Sensitive process data

Commands can contain tokens/secrets.

The UI may need command text for diagnostics, but:

- do not persist raw commands in long-lived activity history unless strictly necessary;
- do not log entire environment variables;
- avoid tracing sensitive arguments at info level.

No telemetry is required.

## Resource targets

These are engineering guardrails rather than hard benchmarking promises.

- scanner cadence ~2 seconds while a window can be seen, ~10 seconds otherwise;
- no updates sent to a UI nobody can see;
- no web page kept for a window that was closed a minute ago, and none created when LocalDeck starts hidden;
- no unbounded concurrent scans;
- no deep repository walks on every scan;
- no historical metric writes every scan;
- HTTP probes only on port changes/new ports;
- debounce/throttle last-seen persistence;
- keep React rerenders bounded using stable store selectors/components.

## Dependency review (0.3.0)

Recheck by 2027-02-01 or before the next release, whichever comes first. The remaining high and
critical Bun advisories concern the shadcn CLI dependency tree (only its static CSS is imported)
and Happy DOM with ws (trusted test fixtures only). Neither runs in the packaged app. Do not run
the CLI against untrusted registries or load external pages in the test environment. The outstanding
critical cross-spawn issue concerns Windows batch files, outside both supported platforms.

## Failure behavior

A failed subsystem should degrade gracefully where possible.

Examples:

- socket scanning failure → projects/processes may still display, with Ports diagnostic.
- SQLite transient failure → surface persistence failure; do not fabricate remembered state.
- inaccessible process cwd → process can remain partial/unassigned.
- HTTP probe timeout → port remains TCP/unknown rather than generating repeated errors.

Use tracing for developer diagnostics, but avoid noisy 2-second logs in normal operation.
