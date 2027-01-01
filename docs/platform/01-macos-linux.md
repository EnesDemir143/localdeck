# macOS & Linux Platform Design

## Supported platforms

v0.1:

- macOS
- Linux

Windows is explicitly out of scope.

## Shared-first approach

Prefer cross-platform crates/providers for process and socket facts, then isolate differences.

Do not scatter platform-specific branching across UI and engine algorithms.

## Process facts

Use a process provider backed initially by `sysinfo` where it supplies the required information.

Expect partial/missing metadata because:

- OS permissions differ;
- process lifetime races with scanning;
- some metadata is unavailable for processes owned by other users;
- macOS distribution/sandboxing can restrict process inspection.

The app must degrade to `Partial`/`Unavailable` access rather than panic.

## Socket facts

Use `netstat2` or an equivalent low-level cross-platform library to discover sockets without repeatedly shelling out to `lsof`.

- Linux implementation may use netlink/procfs internally.
- macOS implementation may use process socket APIs internally.
- Associated PIDs can be absent/ambiguous; preserve that state.

`lsof` may be used only as an explicitly justified diagnostic/fallback, not as the always-running primary scanner.

## Signals

### Graceful terminate

On Unix-like targets, normal terminate should request graceful shutdown (typically SIGTERM).

### Force kill

Force kill may use SIGKILL only after explicit user action.

A normal Stop action must not automatically escalate to SIGKILL after a timeout.

If graceful termination leaves processes alive, surface a follow-up Force Kill option.

## Project stop semantics

Do not signal every process on the machine whose cwd happens to match a string.

Use the current attributed process/component tree and select appropriate project root processes.

Guard against PID reuse/race conditions as reasonably possible by refreshing/checking before destructive actions.

## Spawning

LocalDeck-managed start commands should use:

```text
program + args[] + cwd
```

rather than an arbitrary shell string when possible.

Track spawned processes as `LocalDeckManaged`.

If a managed command exits unexpectedly, LocalDeck may create an Attention/activity event. Do not implement an auto-restart supervisor in v0.1.

## Open folder / editor / terminal

Hide OS-specific behavior behind services.

### Editor

Detect common installed editors where practical:

- Visual Studio Code
- Cursor
- Zed
- JetBrains IDEs when reliably discoverable

The user can select a preferred editor.

If an editor cannot be found, return a structured error and offer settings rather than executing unknown commands.

### Terminal

"Open Terminal" means open a system/user terminal at the project root.

Implementation may use OS conventions/app launching. Do not embed a terminal in LocalDeck.

### Browser

Use Tauri/OS opening mechanisms for confirmed primary URLs rather than executing arbitrary browser shell strings.

## Tunnel tools

`cloudflared` and `tailscale` are looked for where the user's shell would find them. On macOS, `tailscale` may exist only inside `Tailscale.app`, where it needs `TAILSCALE_BE_CLI=1` to act as a command-line tool.

## Tray

Tauri tray support is acceptable for both desktop targets.

Important UX difference:

- macOS can provide the expected menu-bar experience. A left click opens LocalDeck's own panel, a right click the native menu. The panel is a non-activating `NSPanel`: neither opening it nor clicking in it takes the user out of their app or brings the main window up. Only choosing a project or "Open LocalDeck" there does.
- Linux tray capabilities vary by desktop environment and left-click menu behavior is not identical. Linux trays report neither clicks nor the icon's position, so they show the native menu.

The main window must remain fully usable even when a Linux desktop does not provide the exact macOS tray interaction.

## Autostart

Use the official Tauri autostart plugin or current Tauri-supported equivalent.

Autostart must be optional and controllable in Settings.

## Services and containers

On Linux, Docker, Podman and systemd control is built for this machine too, not only for remotes. The `/services` page and sidebar entry appear on Linux only; on macOS the route redirects to `/`.

- **systemd:** user services of the account by default; system services only where the account is root or polkit already lets it manage units without a password. Starting a stopped service and stopping/restarting a unit use the account's own `systemctl`; no `sudo` is ever run and no unit is created or edited.
- **Docker and Podman:** containers of the user's engine session, rootless Podman through the user's own session. Stop is the engine's graceful stop; Force stop is separate and asks first.
- **Logs:** `journalctl`, `docker logs` and `podman logs` on demand, bounded and passed through the same redaction as tunnel logs.
- A missing or denied tool or permission is an explicit unavailable state with the reason and, where there is one, the command to copy. There is no `sudo`.

macOS has no systemd or container page in LocalDeck.

## Distribution

Do not claim App Store compatibility. Full process inspection is a poor fit for strict sandbox distribution. The translucent macOS windows also need Tauri's `macOSPrivateApi`, which the App Store does not accept.

The release workflow (`.github/workflows/release.yml`) produces, for version `X.Y.Z`:

| Platform | Files | Notes |
| --- | --- | --- |
| macOS (Apple Silicon and Intel) | `LocalDeck_X.Y.Z_universal.dmg`, `LocalDeck_X.Y.Z_universal.app.tar.gz` | Universal binary built with `--target universal-apple-darwin`; ad-hoc signed, not notarized |
| Linux x86-64 (Debian, Ubuntu) | `LocalDeck_X.Y.Z_amd64.deb` | Built on Ubuntu 22.04; installed on a clean Ubuntu 22.04 container and opened under Xvfb in the workflow |
| Linux x86-64 (other distributions) | `LocalDeck_X.Y.Z_amd64.AppImage` | Built on Ubuntu 22.04 (oldest glibc with WebKitGTK 4.1); opened under Xvfb in the workflow |
| Release files | `.sig` beside each updatable package, `latest.json`, `SHA256SUMS.txt` | `latest.json` names `darwin-aarch64`, `darwin-x86_64`, `linux-x86_64-appimage` and `linux-x86_64-deb`; the `.dmg` is published too but the updater uses the `.app.tar.gz` |

The AppImage needs FUSE on the user's system; without it, `--appimage-extract-and-run` works. The `.deb` depends on the system WebKitGTK 4.1 stack (`libwebkit2gtk-4.1-0`, `libgtk-3-0`, `libayatana-appindicator3-1` and related packages). There is no RPM package.

Real desktop use has only been on Apple Silicon macOS. The Linux packages were opened headlessly under Xvfb in the release workflow; Wayland, real Linux desktops and tray behaviour there have not been tried. Intel Macs have not been run.

## Updates

The updater (`tauri-plugin-updater`) works the same way on both platforms for the check; only the install differs:

| Installation | Check | Install |
| --- | --- | --- |
| macOS `.app` bundle (from the `.dmg`) | yes | yes: the app replaces its bundle on restart |
| Linux AppImage | yes | yes: the AppImage file is replaced on restart |
| Linux `.deb` | yes | no: the UI says a new version is available and opens the release page |
| Build from source | yes | no: same as `.deb` |

- The updater public key and the fixed manifest endpoint live in `src-tauri/tauri.conf.json`; `requireSignedVersion` makes the signature cover the version. The private signing key exists only in the release workflow's secrets, never in the repository or the app.
- Tauri's updater could install a `.deb`/`.rpm` by passing a password to `sudo`; LocalDeck deliberately does not use that path because it never asks for an administrator's password.
- A self-updating installation must be writable by the user: on macOS an app bundle outside a mounted disk image or read-only folder; on Linux an AppImage in a writable folder. Otherwise the card says LocalDeck can't replace itself where it is.
- The updater signing key is separate from Apple code signing. macOS builds are ad-hoc signed and not notarized, so macOS may ask again for folder access after an update. Whether Gatekeeper lets an ad-hoc signed app relaunch after replacing itself has not been checked on a real Mac yet; the design requires reporting that, not working around it.

## File paths

Treat paths as paths, not UTF-8 assumptions.

- Rust APIs may expose OS strings.
- Serialize display-safe/lossy representations where necessary while retaining a usable internal path.
- Tests should include spaces and non-ASCII project names/paths.
