# Changelog

All notable changes to LocalDeck are recorded here.

## [Unreleased]

## [0.4.0] - 2027-01-01

Update LocalDeck in the app, and work on your Linux servers.

### What is new

- **In-app updates:** a chip above Settings and **Settings → About** tell you when a newer version is out. Downloading and installing happen only after you agree, the download is checked against LocalDeck's signature, and the app restarts into it. macOS and the AppImage replace themselves; a `.deb` opens the release page. Check by hand, turn the daily check off or skip a version
- **Control of Linux servers:** start, stop and restart projects, containers and systemd services where the account allows; read their logs; see stopped projects, CPU and memory; pin, rename and set start commands and launch profiles; find a free port; see what was done under Activity
- **Open a server's port here:** from the Share dialog, open a port of a server on this computer's localhost through SSH. Only this computer can reach it, and nothing is published
- **Share a port of a server:** Tailscale Serve or Funnel, a Cloudflare Quick Tunnel (optionally limited to invited emails), or a named tunnel set up there. Serve and Funnel stay on the server until you stop them; a quick tunnel ends with LocalDeck
- **Your own domain:** share a port on an address in your Cloudflare account; LocalDeck creates one tunnel and one DNS record for it and never overwrites an existing record. Stop keeps the address in the account. By default it connects the address only while Cloudflare Access protects it, and stops it if that protection is lost; "Anyone with the link" is the other choice
- **Sign in from the Share dialog:** where Cloudflare or Tailscale is signed out, the dialog and the Tunnels page open the tool's own sign-in page in your browser after a click and wait; nothing signs in by itself. Commands that need `sudo` are shown with Copy, never run
- **Per-server agent permissions:** five switches per server, all off by default: Read logs; Start, stop and restart; SSH port forwarding; Private tunnels; Public exposure. They govern agents only, need **Settings → Agent access** on Control, and never limit you
- **14 new agent tools:** `get_remote_project`, `list_remote_ports`, `list_remote_services`, `read_remote_logs`, `suggest_remote_free_port`, `start_remote_project`, `restart_remote_project`, `stop_remote_project`, `control_remote_service`, `list_remote_tunnels`, `share_remote_port`, `stop_remote_tunnel`, `forward_remote_port` and `stop_remote_forward`. Every call is checked against the server's switches; there is no force kill, settings change or free command
- **Services on this computer:** on Linux, systemd services and Docker or Podman containers get a Services page with start, stop, restart, force stop where allowed, and logs. System services only where polkit already lets your account act without a password
- **Linux packages:** a `.deb` and an AppImage for x86-64 beside the universal macOS disk image

### Fixed

- A tunnel that runs on a server stays out of this computer's menu-bar panel and is listed, and can be opened, on the server's Tunnels page

### What you need for it

- **Updates:** a connection to GitHub. macOS and AppImage installations can replace themselves; a `.deb` needs the package from the release page
- **Servers:** a Linux server you reach with `ssh` and a key that needs no prompt. Control uses the tools already on the server: systemd and its journal, Docker or Podman where installed, Tailscale and `cloudflared`. LocalDeck never uses `sudo`
- **Starting projects on a server:** systemd with a user manager that stays after logout (`loginctl enable-linger <user>`)
- **Tailscale Serve and Funnel:** on this machine and on a server, Tailscale has to allow you to change Serve (`sudo tailscale set --operator=<user>`, or Tailscale's own rule)
- **Agent access:** LocalDeck has to be running and **Settings → Agent access** has to be on Control for anything an agent changes; each server's switches are off until you turn them on

### Good to know

- Version 0.3.0 cannot update itself, so 0.4.0 is installed by hand once; later versions arrive in the app
- macOS may ask again for folder access after an update, because the app has no Apple developer signature
- A `.deb` installation shows new versions but is updated by hand; it never asks for a password
- On a server LocalDeck does what the account may do and never uses `sudo`. A project started by hand there is only shown, and a system service can be controlled only where polkit already allows it without a password
- Serve and Funnel on a server need `tailscale set --operator`; starting projects needs systemd and a user manager that stays after logout (`loginctl enable-linger <user>`). A quick tunnel there ends with LocalDeck, while Serve and Funnel stay until you stop them
- A DNS record for your own domain stays in your Cloudflare account after Stop; `cloudflared` cannot delete it. If Cloudflare answers with another name than the one you asked for, nothing is shared
- Logs can contain secrets. LocalDeck masks known credentials on the server and in the viewer, but that is best effort and can't catch every secret
- After this update, version 0.3.0 can no longer open LocalDeck's data: the database moved to schema version 4

### Install

| System | File |
| --- | --- |
| macOS (Apple Silicon and Intel) | `LocalDeck_0.4.0_universal.dmg` |
| Linux (Debian, Ubuntu, x86-64) | `LocalDeck_0.4.0_amd64.deb` |
| Linux (other distributions, x86-64) | `LocalDeck_0.4.0_amd64.AppImage` |

`SHA256SUMS.txt` holds the checksums. `latest.json` is what the updater reads, and every package it offers has a `.sig` file.

**macOS:** the app is not notarized by Apple, so macOS blocks it the first time. Open it once, then choose **System Settings → Privacy & Security → Open Anyway**. Intel has not been tried.

**Linux:** the `.deb` installs on Debian and Ubuntu; the AppImage needs FUSE or `--appimage-extract-and-run`. Both were opened in the release workflow on Ubuntu 22.04. Other distributions and Wayland have not been tried.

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
