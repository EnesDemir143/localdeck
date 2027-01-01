# Technical References

These references are implementation aids, not replacements for the LocalDeck specification. APIs and versions can change; inspect the current repository/toolchain and current official docs during implementation.

## Tauri 2

IPC:
https://v2.tauri.app/concept/inter-process-communication/

Tray configuration:
https://v2.tauri.app/reference/config/

Autostart plugin:
https://v2.tauri.app/plugin/autostart/

Global shortcut plugin (optional v0.1 feature):
https://v2.tauri.app/plugin/global-shortcut/

## Rust system/process information

`sysinfo`:
https://docs.rs/sysinfo/latest/sysinfo/

As of the design date, current `sysinfo` exposes process information and supports macOS/Linux. Newer releases can have higher minimum Rust versions, so choose a version compatible with the project's actual Rust toolchain rather than blindly forcing latest.

## Rust socket information

`netstat2`:
https://docs.rs/netstat2/latest/netstat2/

It provides cross-platform socket information and associated PID data where supported, using lower-level OS mechanisms rather than requiring a continuously executed CLI command.

## Tunnels

Cloudflare Quick Tunnels:
https://developers.cloudflare.com/tunnel/get-started/quick-tunnels/

Tailscale Serve:
https://tailscale.com/docs/reference/tailscale-cli/serve

Tailscale Funnel:
https://tailscale.com/docs/features/tailscale-funnel

What was checked against the real tools, and with which versions, is listed in the [tunnels design](../superpowers/specs/2027-01-01-tunnels-design.md#facts-checked-on-2027-01-01).

## Updates

Tauri updater plugin:
https://v2.tauri.app/plugin/updater/

Tauri updater signing and artifacts:
https://v2.tauri.app/distribute/

minisign signature format:
https://jedisct1.github.io/minisign/

The release workflow (`.github/workflows/release.yml`) and `scripts/update-manifest.ts` are the source of truth for the manifest fields and the file names of this repository's releases.

## Remotes and SSH

OpenSSH `ssh_config` (host key checking, `ControlMaster`, `ControlPath`, `ClearAllForwardings`):
https://man.openbsd.org/ssh_config

OpenSSH `ssh` (multiplexing control commands such as `-O forward`):
https://man.openbsd.org/ssh

`systemd-run` (transient units):
https://www.freedesktop.org/software/systemd/man/latest/systemd-run.html

`loginctl` (`enable-linger`):
https://www.freedesktop.org/software/systemd/man/latest/loginctl.html

Docker CLI reference (`logs`, `stop`, `kill`, `start`):
https://docs.docker.com/reference/cli/docker/container/

Podman documentation:
https://docs.podman.io/

Cloudflare Tunnels and Access:
https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/
https://developers.cloudflare.com/cloudflare-one/access-controls/

## SQLite

`rusqlite`:
https://docs.rs/rusqlite/latest/rusqlite/

SQLite belongs behind the Rust application layer in LocalDeck; do not use direct frontend SQL bindings for this design.

## Frontend

shadcn/ui:
https://ui.shadcn.com/

Zustand:
https://zustand.docs.pmnd.rs/

Tailwind CSS:
https://tailwindcss.com/docs

## Verification note

If an API signature differs from assumptions in the design docs, prefer the current official API while preserving the documented behavioral contract.
