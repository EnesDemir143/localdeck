# Security & Performance Constraints

## Threat model

LocalDeck is local software with unusually powerful capabilities:

- inspecting processes;
- discovering sockets;
- sending termination signals;
- spawning development commands;
- opening local files/apps/URLs;
- making a local port reachable from outside through a tunnel;
- connecting to the user's servers with the user's keys and changing what runs there;
- controlling systemd services and containers on this machine;
- downloading and installing new versions of itself;
- answering, and if allowed obeying, coding agents.

The design must minimize the authority exposed to the webview.

## What leaves the machine

LocalDeck is local software with three outbound paths, and nothing else:

- **Localhost probes:** short `HEAD`/`GET` requests only to ports already discovered as listening on this
  machine, to tell whether they speak HTTP. No port ranges, no LAN hosts, no external addresses, no
  redirects.
- **GitHub, for updates:** while automatic checks are on (default), one manifest request a day to
  `https://github.com/EnesDemir143/localdeck/releases/latest/download/latest.json`; a manual check
  does the same on request. A download starts only after the user accepts a version, from that
  repository's release path, and is verified before installation. Nothing else about the installation
  is sent.
- **The user's servers, tunnels and tools:** SSH connections to remotes the user added, only while
  their pages are visible (polled every 30 s), when refreshed, when an action is taken, or when an
  agent calls a tool for them. `cloudflared` and `tailscale` run locally to read tunnel state (their
  account lookups run only while the Tunnels page is open); over SSH they run only on refresh,
  action or share, and sign-in runs only from a click. An own-domain address is checked over HTTPS at
  the address the user typed to see whether Cloudflare Access protects it, and checked again while
  shared.

There is no telemetry and no LocalDeck server. Settings → About states the same in one paragraph.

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

Do not enable broad shell execution for frontend code. The updater plugin is used from Rust only:
no capability exposes it to a page, and every update action goes through a narrow command
(`check_for_updates`, `download_update`, `restart_to_update`, `skip_update`).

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

Local start commands come from the project's own files. Remote scripts are fixed constants of
LocalDeck and receive every value through stdin, one per line, read in double quotes inside the script
(see [architecture](../architecture/01-system-architecture.md#script-runner-through-stdin)). No name,
label, folder, unit, container id or log line is ever put into a command string.

## Sharing

A share lets others reach a port on this computer or a server. Who that is depends on the way of sharing:

| Way | Who can open it |
| --- | --- |
| Tailscale Serve | devices on the user's tailnet, as far as its access rules allow |
| Tailscale Funnel | anyone with the link |
| Cloudflare Quick Tunnel with invited emails | people who confirm an invited email address |
| Cloudflare Quick Tunnel, public | anyone with the link |
| Cloudflare named tunnel | shown as public; LocalDeck cannot see protection set up at Cloudflare |
| Own domain, protected | only people allowed in Cloudflare Access, and only while that protection is still there |
| Own domain, "Anyone with the link" | anyone with the link |
| SSH forward of a remote port | only this computer, on loopback |

Rules:

- Nothing is shared without the user starting it. The dialog says who will be able to open the address.
- The page sends a port's id. Rust takes the address from the port it found, so the page cannot share anything else.
- `cloudflared` and `tailscale` run with separate arguments, never through a shell. Invited emails are checked first, so that none can be read as an option.
- A Quick Tunnel ignores `~/.cloudflared/config.yml`, because its rules would publish another service than the chosen one. A named tunnel uses the config only when it names that tunnel.
- LocalDeck never installs a tool and never signs in by itself. Where a tool is signed out, a click in the dialog runs the tool's own login command, opens the address it prints in the browser, waits and can be cancelled; its output is not kept. A command that needs `sudo` (such as `tailscale set --operator`) is only shown with Copy.
- **Own domain:** the user types an address in their Cloudflare account. `cloudflared` creates a tunnel and a DNS record for it; an existing record is never overwritten, and if Cloudflare answers with another name than the one asked for, nothing is shared. LocalDeck does not delete DNS records (and `cloudflared` cannot); after Stop the address stays in the account, and the dialog says so. The account certificate and tunnel credentials stay in `cloudflared`'s own files, never in LocalDeck's database or logs.
- **Cloudflare Access:** before connecting, LocalDeck requires a Cloudflare Access sign-in redirect for the exact hostname. It also configures `cloudflared` to verify the signed Access token for that team and application on each request and reject other hostnames. LocalDeck repeats the check while sharing and stops a share that loses protection. The other choice is clearly labelled Public.
- LocalDeck never runs `pkill`, `tailscale serve reset` or any `sudo`. It stops one foreign tunnel at a time, and only after asking. On a server it takes back only Serve/Funnel addresses that match its stored record (machine identity, port, path, target and public flag).
- Looking up named tunnels contacts Cloudflare. It happens only while the Tunnels page is open, never from the scanner. An own-domain reservation contacts Cloudflare only when the user asks for it.
- Tokens and credentials are not kept with a tunnel. They are removed from its log lines before those are stored. Logs are bounded and stay in memory. Sign-in output, which can contain a one-time address, is neither kept nor logged.
- Only addresses that LocalDeck holds for a known tunnel or in the last remote snapshot are opened in the browser.
- SSH forwarding binds only `127.0.0.1` on this computer, has no `-g` and no remote listening socket, and ends with LocalDeck.
- Public exposure by an agent needs its own per-server switch and, when turned on in the app, one explicit confirmation that agents may do it without asking again.

## Remotes

- Only the system's `ssh` connects, without prompts and with host key checking as the user configured it. Every connection and script call passes `BatchMode=yes`, `ForwardAgent=no`, `ForwardX11=no`, `PermitLocalCommand=no`, `RemoteCommand=none`, `ClearAllForwardings=yes` and `ControlPersist=no`; the control command that adds one forward (`-O forward`) runs over the already-open shared socket with `-F /dev/null`, so it asks for no config. `-o` overrides cannot be injected because the target is validated and passed after `--`.
- No password or key is stored. The user's `~/.ssh/config`, agent and jump hosts are used as they are; the only stored thing about identity is the 32-character hash of the server's machine id.
- Scripts are fixed and part of LocalDeck; values go through stdin (see above). They never use `sudo`. The probe runs under `ulimit -t 10` where available, and every call has a timeout and a kill path. Output is capped at 4 MB.
- A target is checked before use (no leading `-`, no spaces, limited characters) and passed as one argument after `--`.
- What a server prints is untrusted: bounded, parsed without trusting its shape, section marks are random per call, and output is never run. Only `http` and `https` addresses can be opened.
- Remote process ids have their own type of record and can't reach a local process API. Force stop exists only as a separate, confirmed action on an owned target; an agent never gets it.
- **Identity:** the first refresh records a hash of `/etc/machine-id` (or host name where absent). Every refresh, every mutating script, every long-lived tool and every SSH forward checks it inside the same connection; a different answer stops the action and asks the user to remove and re-add the remote. Mutations also re-read the server first and check target, ownership and `Controls` availability at call time; stale snapshot data never drives a change.
- **Ownership:** only what LocalDeck can identify is controlled: Compose projects, systemd units, containers, projects LocalDeck started, and projects with a command the user chose from their files. A process started by hand or inside someone else's unit is read-only with the reason. System units only when root or polkit already lets this account manage units without a password. Unit names are validated and come from fixed patterns; no unit editing.
- **Waiting:** after asking, LocalDeck waits for a fresh look to show the wanted state. `Done` means observed; `Unconfirmed` means asked but not seen (including a dropped connection), never "stopped". Actions on the same target exclude each other; waits can be cancelled. Concurrent SSH calls per remote are capped at four with an idle connection closed after 75 s and all closed on quit.
- **Logs:** read on demand, bounded to 500 lines and 256 KB per log, at most 16 parts per project and 3 MB overall, with a 75 s timeout. Journal output is read as JSON lines so a message with a line break cannot forge an entry. Podman/Docker logs use the engines' own commands. Known credentials are removed by `redact`, which is best effort; tunnel credentials and Cloudflare process arguments (`--token`, credentials contents, URL passwords) are also masked on the server before they leave it. The UI says logs can still contain secrets.
- **Activity:** stores target, action, result, one-sentence detail, agent flag and time, at most 500 per remote; no snapshots, no environment or command lines, no credentials.
- **SSH forwarding:** a child `ssh` held by the tunnel supervisor, loopback only, no `-g`, no remote listen, config ignored for the forward call (`-F /dev/null`), ends with LocalDeck.
- A server is contacted only while its pages can be seen, when refreshed or acted on, or when an agent asks. A hidden page pauses the 30 s poll.

## Agent access

- Off by default, and turned on only in the app. A backup can't turn it on.
- A Unix socket in a folder only the user can enter (`0700` folder, `0600` socket, a lock file so only one app answers). No TCP port, so a web page can't reach it. Request size is capped at 1 MB and concurrency at 16 calls.
- The level is checked at every call. The user's confirmation in the agent's application is not a boundary LocalDeck relies on.
- **Per-server permissions:** five switches per remote — Read logs; Start, stop and restart; SSH port forwarding; Private tunnels; Public exposure — all off by default. They narrow agents only, never the user. `services/remote/access.rs` checks them in Rust on every remote MCP call, and any of them also requires Settings → Agent access at Control. Viewing a remote's projects, ports, services, tunnels and a free port is allowed at Read. Changing the switches requires the app. Turning Public exposure on asks once, because agents may then publish a port without prompting again.
- Answers hold no command lines, arguments or environment. Local logs and remote logs are cleaned of known credentials, which can't catch every secret.
- Names and logs come from programs and servers. An agent is told to treat them as data, which lowers the risk of injected instructions but doesn't remove it.
- An agent can't force-kill, change settings, run a free command or open a tunnel on this computer; on a server it can only use the capabilities switched on there, and the account must allow them.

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

- DB lives in application data, with WAL and foreign keys; writes go through one Rust owner.
- Use parameterized statements.
- Append-only migrations checked by `PRAGMA user_version`; an older app refuses a newer schema instead of guessing.
- Keep event retention bounded: 500 local events, 500 remote events per server, 200 remembered projects per server.
- Never store arbitrary process environment variables or command output; they can contain secrets.
- Remote snapshots, CPU/memory samples and tunnel logs are memory only. The server's identity hash, user decisions, bounded activity, published Tailscale address records and own-domain records are the only things stored about a remote.
- Settings fall back to defaults when a stored value is invalid; undecodable remote agent permissions allow nothing.

## Sensitive process data

Commands can contain tokens/secrets.

- The UI may show command text for diagnostics, but command lines of other programs are never sent to MCP or stored in activity, and are never part of a remote snapshot. On a remote, command lines are read only for `cloudflared` processes to find tunnels, with `--token`, credentials contents and URL passwords masked before the text leaves the server.
- Raw commands are not stored in activity. A primary start command chosen by the user from the project's scripts is stored as that override.
- Do not log entire environment variables; avoid tracing sensitive arguments at info level.
- Known credentials are removed from logs shown by LocalDeck (projects, services, containers, tunnels), but redaction is best effort: any program can print an unknown secret.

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
- keep React rerenders bounded using stable store selectors/components;
- remote pages poll every 30 s only while visible; hidden pages pause; concurrent refreshes coalesce into one probe and one answer;
- remote logs are read only when the log is opened, bounded as described above;
- one batched SSH probe per refresh instead of one call per project or port; at most four calls per connection and one idle connection per remote, closed after 75 s;
- update checks: first look 30 s after start, then at most once per 24 h (retry after a failed check in 1 h), a 60 s loop that only reads the clock and the setting; no check at all when the toggle is off.

### Measured on a real Linux server (0.4.0)

These values were measured while building 0.4.0; they are observations, not promises:

| What | Measured |
| --- | --- |
| One call over the shared SSH connection | about 0.1 s |
| One call that opens a new SSH connection | about 0.67 s |
| A full remote refresh with the connection already open | about 0.35 s |
| The first read of a remote (connection opened, probe run) | about 0.9 s |
| The batched probe against the 0.3.0 probe | about 1.4 times as long |

The probe reads more than 0.3.0's did (services, containers, capabilities, tools, usage), while one shared SSH connection now serves the refresh and the calls that follow it, instead of opening a connection for each call. Local discovery is unchanged by the remote path and was not measured as regressed.

## Dependency review

For 0.3.0, rechecked by 2027-02-01 or before the next release, whichever comes first: the remaining
high and critical Bun advisories concerned the shadcn CLI dependency tree (only its static CSS is
imported) and Happy DOM with ws (trusted test fixtures only). Neither runs in the packaged app. Do not
run the CLI against untrusted registries or load external pages in the test environment. The
outstanding critical cross-spawn issue concerns Windows batch files, outside both supported platforms.

0.4.0 adds the direct Rust dependencies `tauri-plugin-updater`, `reqwest` and `rustls` (with
`minisign-verify` and `ring` underneath). Recheck Rust and Bun advisories before the next release;
the updater plugin and its signature verification stay pinned in `Cargo.lock`.

## Failure behavior

A failed subsystem should degrade gracefully where possible.

Examples:

- socket scanning failure → projects/processes may still display, with Ports diagnostic.
- SQLite transient failure → surface persistence failure; do not fabricate remembered state.
- inaccessible process cwd → process can remain partial/unassigned.
- HTTP probe timeout → port remains TCP/unknown rather than generating repeated errors.

Use tracing for developer diagnostics, but avoid noisy 2-second logs in normal operation.
