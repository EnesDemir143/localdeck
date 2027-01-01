# Changelog

All notable changes to LocalDeck are recorded here.

## [Unreleased]

## [0.3.0] - 2027-01-01

See what runs on your servers, and let your coding agent ask LocalDeck.

### What is new

- **Remotes:** choose a device at the top of the sidebar. Add a Linux server from your SSH config and see its projects, Docker and Podman containers, ports and Tailscale addresses, and which addresses lead nowhere
- **Agent access:** a built-in MCP server tells Claude Code and other agents which project is on which port, here and on your servers. If you allow it, they can also start, restart and stop projects on this machine. It is off until you turn it on in Settings
- The output of projects started from LocalDeck is kept until their next start, so that an agent can read why one failed

### Fixed

- Two starts of a project at the same moment no longer run it twice
- A restart right after a start no longer leaves the first instance running
- A tunnel tool that doesn't answer is ended together with everything it started
- More kinds of passwords and keys are removed from logs

### What you need for it

- **Remotes:** a Linux server you reach with `ssh` and a key that needs no prompt. Nothing is installed there, and LocalDeck only reads
- **Agent access:** LocalDeck has to be running. The command for your agent is in **Settings → Agent access**

### Good to know

- On a server you see what the account you connect with may see. Ports of other users show no owner.
- Nothing can be started or stopped on a server.
- With agent access on, an agent passes what it reads, such as project names and log lines, to its own AI service. Known kinds of credentials are removed from logs, but that can't catch every secret.
- After this update, version 0.2.0 can no longer open LocalDeck's data.

### Install

| System | File |
| --- | --- |
| macOS (Apple Silicon and Intel) | `LocalDeck_0.3.0_universal.dmg` |

`SHA256SUMS.txt` holds the checksum.

**macOS:** the app is not notarized by Apple, so macOS blocks it the first time. Open it once, then choose **System Settings → Privacy & Security → Open Anyway**. Intel has not been tried.

**Linux:** there is no package. [Build it from source](https://github.com/EnesDemir143/localdeck#install).

## [0.2.0] - 2027-01-01

Share a local port with a link, and run your existing tunnels. This is the first release of this fork.

### What is new

- Share a port from the project page or the Ports page: on your Tailscale network (Tailscale Serve), or publicly (Cloudflare Quick Tunnel, Tailscale Funnel)
- Limit a Cloudflare link to invited emails
- Find, run and stop your existing Cloudflare named tunnels
- A Tunnels page with every address, who can open it, its QR code and the log of each tunnel LocalDeck started
- Tunnels started outside LocalDeck are shown, and stopped only after asking
- A new menu-bar panel on macOS, with search, ports and tunnels

Shares end when LocalDeck quits.

### What you need for it

Sharing uses [`cloudflared`](https://developers.cloudflare.com/tunnel/downloads/) or [`tailscale`](https://tailscale.com/download). Both are optional. LocalDeck installs nothing and signs in to nothing. Invited emails need `cloudflared` 2026.9.2 or newer.

### Good to know

- Anyone with a public link can open the shared server while the share is active.
- A Quick Tunnel has no uptime promise, does not carry server-sent events and handles 200 requests at once.
- Tailscale Serve and Funnel have not been tried on a live Tailscale network yet.

### Install

| System | File |
| --- | --- |
| macOS (Apple Silicon and Intel) | `LocalDeck_0.2.0_universal.dmg` |

`SHA256SUMS.txt` holds the checksum.

**macOS:** the app is not notarized by Apple, so macOS blocks it the first time. Open it once, then choose **System Settings → Privacy & Security → Open Anyway**. Intel has not been tried.

**Linux:** there is no package. [Build it from source](https://github.com/EnesDemir143/localdeck#install).

## [0.1.0] - 2026-12-29

The first release of LocalDeck, a desktop app that groups your local dev servers, processes and ports into projects.

### What it does

- Finds running projects by itself and keeps the ones that stopped
- Shows CPU, memory, ports and components for each project
- Starts, restarts and stops projects, with launch profiles and free ports
- Lists every listening port with its project, component and process
- Opens the address, folder, editor or terminal of a project
- Command palette, menu bar panel, notifications and optional auto-restart

### Install

| System | File |
| --- | --- |
| macOS (Apple Silicon and Intel) | `LocalDeck_0.1.0_universal.dmg` |
| Debian, Ubuntu (x86-64) | `LocalDeck_0.1.0_amd64.deb` |
| Fedora, openSUSE (x86-64) | `LocalDeck-0.1.0-1.x86_64.rpm` |
| Other Linux (x86-64) | `LocalDeck_0.1.0_amd64.AppImage` |

`SHA256SUMS.txt` holds the checksums.

**macOS:** the app is not notarized by Apple, so macOS blocks it the first time. Open it once, then choose **System Settings → Privacy & Security → Open Anyway**.

**Linux:** the `.deb` and the AppImage were opened in an automated test on Ubuntu 22.04. The `.rpm` has not been tried.
