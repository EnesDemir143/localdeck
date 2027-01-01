# Remote control and in-app updates: design and plan

Status: approved scope. One release, 0.4.0, in two parts:

- **In-app updates.** The app notices new GitHub releases and installs them with the user's
  consent. Must work wherever LocalDeck runs: macOS and Linux.
- **Remote control.** For a saved Linux server, the user gets what This Mac already has,
  where the server's permissions allow it.

0.3.0 has no updater, so 0.4.0 is installed by hand once; later versions arrive in the app.

Both extend the canonical design and the remotes, tunnels and MCP specs. LocalDeck itself runs on
macOS and Linux; the remote side of 0.4.0 is the same Linux target as the existing remotes work, and
does not install anything on it.

---

## Part 1 — In-app updates

### Goal

When a release is published on GitHub Releases, an installed LocalDeck says so and updates itself
after the user agrees. No manual DMG or package download for later releases.

### Shape

```text
release published ──> signed artifacts + latest.json ──> app checks ──> user accepts ──> verify ──> install ──> restart
```

- Tauri v2 updater plugin (`tauri-plugin-updater`), endpoint on the repository's GitHub Releases.
- The release workflow creates updater artifacts and a `latest.json`. The private signing key lives
  in GitHub Actions secrets; only the public key is in `tauri.conf.json`.
- The updater signing key is **not** Apple code signing. Ad-hoc signing stays as it is. Gatekeeper
  behaviour on macOS after self-update must be tested on a real machine; if the ad-hoc signature
  blocks relaunch, we report that instead of working around it.
- The check uses the same client on both platforms; the install step differs.

### Platform reality

| Install | Update check | Self-install |
| --- | --- | --- |
| macOS `.dmg` / `.app` | yes | yes, app bundle replaced on restart |
| Linux AppImage | yes | yes, AppImage file replaced |
| Linux `.deb` / `.rpm` | yes | no; show the release link and download manually |

Tauri's updater can install a `.deb` or `.rpm` too, but when the system's own permission dialog is
refused it asks for the password in a window of its own and hands it to `sudo`. LocalDeck never asks
for a password, so for packages the UI says "new version available" and links to the release; it must
never claim the package was updated.

`latest.json` names Linux entries by bundle (`linux-x86_64-appimage`, `linux-x86_64-deb`). A plain
`linux-x86_64` would offer the AppImage to a `.deb` install.

The release workflow today builds only macOS. 0.4.0 adds a Linux build job that publishes at least
an AppImage and a `.deb`, includes their checksums in `SHA256SUMS.txt` and adds their entries to
`latest.json`. Exact supported artifact formats are checked against the Tauri docs while
implementing.

### UX

- Sidebar, above Settings: small "Update available" chip. It expands into a card with the new
  version, short release notes (rendered as plain text), Update, Skip this version.
- Settings → About: current version, Check for updates, automatic check toggle, last checked time.
- Update flow states: idle, checking, up to date, available, downloading, verifying, ready to
  restart, failed. No error dialogs when offline; say "could not check" quietly.
- Never install without the user accepting. Before restarting, warn that LocalDeck's tunnels and SSH
  forwards close and that MCP clients need to reconnect; projects are not owned by LocalDeck and keep
  running.
- One OS notification per version at most, optional.
- Skip this version is remembered in the data folder.

### Performance

- Background check once per 24 hours, after a short startup delay; never blocks launch.
- Manual check always works and bypasses the interval.
- Download is on demand only; no probing of release URLs on every start.

### Security

- Signature verification stays on (minisign public key in config); fails closed.
- HTTPS only; the manifest endpoint is fixed to this repository. GitHub answers a release download
  with a redirect to `release-assets.githubusercontent.com`, so redirects are followed to GitHub's own
  hosts and nowhere else.
- Version comparison rejects downgrades.
- Release notes are plain text, never HTML.
- The signing key is never committed; publishing stays behind the release workflow.

### Tests

- Unit: version compare, skip/frequency rules, manifest parsing.
- UI: every state and both install modes (self-install vs manual link), reduced motion, keyboard.
- Workflow: a check that produced updater artifacts carry valid signatures and that `latest.json`
  contains every published platform.
- Real end-to-end: a build of the previous version with a test endpoint finds, installs and restarts
  into the next one; on macOS and on Ubuntu (AppImage). `releases/latest` leaves pre-releases out, so
  they can't stand in for it. No real end-to-end run without the user's machine being ready for restart.

---

## Part 2 — Remote control

### Goal

For a saved server, LocalDeck offers the same operations as This Mac wherever the server's own
permissions allow, without installing an agent on it and without storing SSH keys or passwords.

Not in scope: an agent on the server, automatic `sudo`, a remote shell, managing processes LocalDeck
cannot identify, Windows servers, terminal multiplexers.

### Parity

| Feature | This Mac | Remote 0.3.0 | Remote 0.4.0 |
| --- | :---: | :---: | :---: |
| Automatic discovery | yes | yes | yes |
| CPU and memory | yes | partial | yes |
| Port ownership | yes | yes | yes |
| Start / stop / restart | yes | no | yes |
| Stopped projects | yes | no | yes |
| Favourites, renaming | yes | no | yes |
| Launch profiles | yes | no | yes |
| Free port suggestion | yes | no | yes |
| Tailscale Serve | yes | read | yes |
| Tailscale Funnel | yes | read | yes |
| Cloudflare quick tunnel | yes | no | yes |
| Cloudflare named tunnel | yes | no | yes |
| QR and copy address | yes | partial | yes |
| Docker / Podman control | none | read | yes |
| systemd control | none | read | yes |
| Project and service logs | MCP | no | yes |
| Activity history | yes | no | yes |
| Command palette | yes | partial | yes |
| SSH port forwarding | none | no | yes |
| MCP control | yes | read | yes |

Docker, Podman and systemd control is built for This Mac on Linux too, not only for remotes.

### Capabilities and honest states

Each refresh records which tools the server has and what the SSH user may do with them: `systemctl`
(user or system scope), `journalctl`, `docker`, `podman`, `tailscale`, `cloudflared`. A missing or
denied tool is an explicit unsupported state, not an empty list.

### What can be controlled

- **Projects.** Only where there is ownership evidence: a Compose project, a systemd unit, a
  discovered launch profile, or a process group LocalDeck itself started. An unknown process stays
  read-only. The remote model must keep groups that are stopped, otherwise Stop removes the entry
  and it can never be started again (`services/remote/compose.rs` drops groups with no live
  component today). Where a project is managed by systemd, manage the unit, never signal its PID.
- **Containers.** Docker and Podman containers and groups. "Stop" is the engine's graceful stop;
  "force" is separate and separately confirmed. Rootless Podman works through the user's own
  session.
- **systemd.** User units by default. System units only when polkit already lets this user act
  without a password; never `sudo`. Fixed unit names and allowlist; no unit editing.
- **Logs.** `journalctl`, `docker logs`, `podman logs` and LocalDeck-started project logs, always
  bounded and capped. Redaction is best effort and the UI says so; secrets can appear in the log of
  any program.
- **Tunnels.**
  - Tailscale Serve (tailnet only) and Funnel (public) through `tailscale serve`/`funnel`, never
    `tailscale serve reset`.
  - Cloudflare quick tunnels and previously configured named tunnels when `cloudflared` is present.
  - A quick tunnel is a process; it lives while LocalDeck holds it. The end of an SSH connection does
    not end a process on the server, so a small wrapper there ends it when its input closes.
    Persisted Serve/Funnel state
    is tagged in the database with the server identity, port and target so closing only removes
    what LocalDeck added. State changed by someone else is shown as external and left alone.
  - The same HTTPS port cannot be both Serve and Funnel; conflicts are shown before acting.
  - Public exposure has its own permission and an explicit warning.
- **SSH forwarding.** Open a remote port on loopback only, over a connection of its own: a child process
  that LocalDeck holds and that ends with it. No `-g`, no remote listening sockets.
  `ClearAllForwardings`, which every call uses so that the forwards from the user's own config stay
  closed, would clear a `-L` too. So the connection is opened without any forward and shares itself
  through a socket; then `ssh -F /dev/null -S <socket> -O forward -L 127.0.0.1:<free>:localhost:<port>`
  adds this one and reports whether the port is open. That call reads no config, because it would ask
  for the forwards in it as well. A port that is not on the server's loopback is reached at the address
  it is bound to.
- **Starting.** A project is started as a transient user unit (`systemd-run --user`), so it outlives
  the connection, its log is in the journal and stopping it is stopping the unit. Where the account
  has no user manager that stays after logout, starting is unsupported and the reason is shown.
- **Free port.** Derived from the current listener set and a short lease check over SSH; a suggestion,
  not a reservation.

### Sharing

The Share dialog stays as it is and gains a fourth way, sign-in, and ports of a remote. This extends
the tunnels design, which left creating named tunnels and DNS records out.

- **Your own domain.** With the user's Cloudflare account, LocalDeck creates a tunnel and a DNS record
  for the address the user types, and runs it. An existing record is never overwritten. `cloudflared`
  can't delete a record, so Stop ends the connection and the address stays in the account; the dialog
  says so. If Cloudflare answers with another name than the one asked for, nothing is shared.
- **Who can open it.** By default only people allowed in Cloudflare Access. The user makes that rule in
  Cloudflare's dashboard; LocalDeck takes no API token. Before the server is connected, LocalDeck opens
  the address without signing in and expects to be sent to a sign-in page on `cloudflareaccess.com`.
  Without that, nothing is shared. While the share runs the check is repeated, and a share that has
  lost its protection is stopped. "Anyone with the link" is the other choice and says Public.
- **Signing in.** Where a tool is signed out, the dialog offers it: `cloudflared tunnel login` and
  Tailscale's own login open in the browser, and the dialog waits and can be cancelled. Nothing is
  signed in without that click. What needs `sudo`, such as `tailscale set --operator`, is shown with a
  copy button and never run.
- **On a remote** the first choice is opening the port on this machine through SSH, which publishes
  nothing. Serve and Funnel stay on until stopped; a quick tunnel ends with LocalDeck. A new address on
  the user's own domain is not offered there: it would need the account certificate, which manages
  every tunnel of the account, on the server. Named tunnels that are set up there can be run.

### Permissions

The `You` / `Agents` two-column matrix was dropped: the user already has SSH access and the app has
no separate permission layer for the person using it, same as This Mac. Per-server switches govern
**only MCP agents**, all off by default:

| Agent permission (server) | Default |
| --- | --- |
| Read logs | off |
| Start, stop and restart | off |
| SSH port forwarding | off |
| Private tunnels (Serve, named tunnel) | off |
| Public exposure (Funnel, quick tunnel) | off |

- The user's own actions in the app are always available; destructive or public ones ask for
  confirmation first (stop, force, public exposure), exactly like local projects.
- Agents always need `Settings → Agent access` at `Control` on top of these switches; the switches
  can only narrow it. Viewing a remote stays under `Agent access` `Read`, as in 0.3.0.
- Enforced in Rust on every MCP call. An MCP public-exposure call requires the explicit per-server
  switch; LocalDeck does not treat the agent's own user prompt as consent. Turning public exposure
  on in the app confirms that agents may do it without asking again.
- Changing these switches requires the app.

### Security constraints

- Reuse the user's `~/.ssh/config` and agent; `BatchMode=yes`, strict host-key checking, no
  `StrictHostKeyChecking=no`, no password or key storage, no forwarding of the agent to the server.
- Commands are fixed templates, arguments validated and passed as separate arguments; no shell string
  built from names, labels or log content. Server output is untrusted data.
- A remote identity check before mutating actions guards against a reused IP or host key change. It
  compares a hash of the stable machine id, or of the host name where there is none, in the same
  connection as the action.
- Actions re-verify target, ownership and permission at call time from a fresh scan; stale snapshot
  data never drives a mutation. After an action, wait for the server's state to match and report the
  outcome. A dropped SSH connection is "unknown", never "stopped".
- Remote PIDs never go to local process APIs. Force kill over SSH exists only as a separate,
  confirmed action on an owned target; LocalDeck never sends SIGKILL by default.
- Activity keeps target, action, time and result; no snapshots, no environment or command lines from
  other programs, no credentials.
- Concurrency and output sizes are bounded; every SSH call has a timeout and a kill path.

### MCP additions

Existing ten tools stay unchanged. New tools, all gated by the remote permission above and agent
access:

`get_remote_project`, `list_remote_ports`, `list_remote_services`, `read_remote_logs`,
`suggest_remote_free_port`, `start_remote_project`, `restart_remote_project`, `stop_remote_project`,
`control_remote_service`, `list_remote_tunnels`, `share_remote_port`, `stop_remote_tunnel`,
`forward_remote_port`, `stop_remote_forward`.

No free command, no settings change, no force kill unless explicitly added as its own confirmed
tool. `localdeck-mcp` skill and routing get updated with their rules.

### UI

Same device switcher, same screens as This Mac, not a separate server admin panel.

- Remote project page: containers/services/processes, logs, start/stop/restart, address list,
  Share/Open locally, CPU/RAM when available.
- Remote Ports, Tunnels, Activity and per-server Settings pages.
- Remote Settings → **Agent permissions**: one switch per agent capability above, all off by default,
  no column or switch for the user's own actions. Turning Public exposure on confirms once that
  agents may use it.
- Reuse Share form, QR, log viewer and confirmation components where they fit; do not fork them.
- Unsupported actions are visible but disabled with a reason; no fake success.
- Long operations show pending state and can be cancelled; refresh results drive the final badge.

### Data

- Per-remote preferences: alias, order, favourites, launch profiles, permissions.
- Activity bounded like local activity; no runtime snapshots saved.
- Tunnel ownership records; no SSH secrets.

### Performance

- One batched SSH probe per refresh, not one per project/port; coalesce concurrent refreshes.
- Polling pauses when the remote view is hidden; logs read only when opened; container stats batched
  and optional.
- Reuse a bounded SSH connection pool with a short idle window if measurements show a benefit;
  otherwise plain per-call connections with concurrency capped at a small number.
- Target: remote snapshot comparable to local refresh, no regression on local discovery. Measure on
  a real server before keeping an optimisation.

### Files (expected)

```text
src-tauri/src/
├── models/remote.rs, models/remote_access.rs
├── services/remote/
│   ├── ssh.rs, probe.sh, probe.rs, compose.rs, containers.rs
│   ├── access.rs, actions.rs, systemd.rs, logs.rs, forwarding.rs
│   └── tunnels/{mod.rs, tailscale.rs, cloudflared.rs}
├── commands/remotes.rs
├── persistence/remotes.rs
└── mcp/{view.rs, tools/{remote_read.rs, remote_control.rs}}
src/features/remotes/{RemoteProjectPage,RemotePortsPage,RemoteTunnelsPage,RemoteSettingsPage,RemoteActivityPage,...}.tsx
docs/superpowers/specs/2027-01-01-remote-control-design.md
```

Thin MCP handlers call the same Rust services as the UI; no second action implementation.

### Tests

- Unit: probe parsers for each tool's formats, permission matrix, command templates and escaping,
  ownership, tunnel conflicts, redaction.
- Integration: fake `ssh` stand-in (as the existing remote tests do) for every action, failure and
  timeout; MCP with a real client per permission level; forbidden paths (settings, free command,
  unknown process, other server).
- UI: browser checks at desktop and phone width for remote pages, permissions, pending/error states.
- Real server: read-only verification on `cx33-agent`. Mutating checks on a disposable Linux machine
  or with the user's explicit go-ahead, never an unannounced stop or internet exposure of their
  services.
- Performance: measured refresh and action latency on the real server.

### Delivery

1. Design spec, models, permissions, persistence.
2. Batched capability probing, stable groups, metrics.
3. Project start/stop/restart and logs with ownership; systemd, Docker, Podman.
4. Tailscale serve/funnel, Cloudflare, SSH forwarding.
5. Remote pages, share dialog, settings, activity.
6. MCP remote tools and permission enforcement.
7. Docs, translations, tests, review, release.

Work split for implementation: the main agent owns the design, shared contracts, integration, reviews
and release. Subagents on DeepSeek V4.1 Flash at maximum effort implement the
independent slices from the contract: permissions and persistence; runtime and metrics; service
control; tunnels; forwarding; logs and activity; remote UI; sharing UI; MCP tools. Parallel only
where files do not overlap; the shared files and merges stay with the main agent. Each slice leaves
its own tests.

Atomic commits per feature; README, translated READMEs, About text, CHANGELOG and release notes are
updated with the version bump. Nothing is released before 0.4.0 is complete.

### Open points to settle while implementing

- Whether ad-hoc signed macOS builds survive self-replacement without Gatekeeper prompts, and whether
  macOS asks for folder permissions again afterwards.
- Whether Cloudflare Access answers for an address whose tunnel is not connected yet. If not, the check
  runs against a tunnel that leads to an error page instead of the project.
