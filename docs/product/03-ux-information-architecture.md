# UX & Information Architecture

## Navigation

One window, two panes:

- the **sidebar** is always there: the device, its projects, then the places that are not a project (Ports, Tunnels, Activity, Settings);
- the **page** beside it shows the selected project or place.

LocalDeck opens on this machine, on the first running project. There is no separate projects page and no top-level Processes page.

## Sidebar

```text
This Mac                    ⌄
Search                     ⌘K

Running                     +
  LocalDeck              1420
  Anılarım               3000

Stopped
  HealthNode                ▷
  XON CRM

Ports
Tunnels
Activity
Settings
```

Tunnels shows a small count of the live ones. Project rows get no tunnel badge.

### Row rules

Show:

- the project's own icon, found among its files, or a plain folder when it has none;
- its name;
- one thing worth knowing at a glance: a problem, a transition (Partial, Stopping…), or else the port its URL uses;
- Start, on a stopped project that has a start command.

Everything else belongs to the project's page: no metrics, process lists or raw commands in the sidebar. Pinned projects come first in their group.

A right click on a row offers what can be done with that project right now: open it, start, restart or stop it, pin, ignore or forget it.

### Device switcher

The button on top names the device the window is about: This Mac (This computer on Linux), or a remote. Its menu lists this machine and every remote, then `Add remote…` and, on a remote, `Remove <name>…`, which asks first and only forgets it in LocalDeck. Switching opens the device's first project and clears the search. The page decides the device; Settings belong to none and keep the last one.

On a remote the sidebar lists its projects, running and partial, then Ports, Tunnels with the number of addresses that work, and Settings. Activity, adding a project and the right-click menu are about this machine and are not there. Search finds projects by name, path and port.

## Remotes

A remote is a server read over the user's own `ssh`. Its pages look like the local ones and only read.

- **Project**: status and server, path, memory and processes; its addresses with who can open them; containers; processes. A port that isn't published reads "Not reachable from here".
- **Ports**: port, project, owner and listening addresses, with a search.
- **Tunnels**: every published address and where it leads. One that leads nowhere says so and can only be copied.

A remote is read when it is chosen, every 30 seconds while the window can be seen, and on Refresh. When that fails the last facts stay, with their age and the reason. Without any, the page shows the reason, the command that helps where there is one, and Retry.

**Add remote** lists the hosts of the user's SSH config, online ones first, and has a field for `user@host`. It connects once and then opens the remote. Cancelling doesn't undo a connection on its way: if it succeeds, the remote is in the switcher.

## Project detail

Prefer one scrollable detail page over a tab-heavy interface.

Recommended order:

1. Header/actions.
2. Overview metrics.
3. Ports, while it runs.
4. Components, while it runs.
5. Launch profiles.
6. Recent activity: the latest events, and a way to all of them.
7. Collapsible Processes diagnostic section, while it runs.

Example:

```text
[icon]  LocalDeck                     [ Open ] [ Restart ] [ Stop ] [ ··· ]
        ● Running  2h 31m  React · Tauri · Rust
        ~/Projects/localdeck

4.2%     286 MB     4
CPU      Memory     Processes

Address          http://localhost:1420
Start command    bun run tauri dev                              [ Change… ]

Ports
localhost:1420   node · Frontend                                  [ Open ]

Components
▶ Frontend   Web                          1.2% CPU · 124 MB · 3 processes
▶ Desktop    Desktop                      3.0% CPU · 138 MB · 1 process

Recent activity
Port 1420 opened                                                    18:04

▶ Processes (4)
```

The main actions keep their place whatever the project is called or built with. While a project is stopping, Force Stop takes the place of Stop.

A project without a start command is offered one, a click away: the script it is already running, or else one with a usual name such as `dev`.

## Global Ports screen

This retains the original port-inspection value while keeping LocalDeck project-centric.

Columns:

```text
PORT    PROJECT       COMPONENT      PROCESS       TYPE
1420    LocalDeck     Frontend       vite          HTTP
3000    Anılarım      Web            next          HTTP
5432    —             —              postgres      TCP
```

The PostgreSQL row above is intentionally unassigned when LocalDeck cannot prove project ownership.

Selecting a port should reveal:

- local address;
- protocol/state;
- owning PID(s) when available;
- project/component if known;
- URL if HTTP;
- open/copy/reveal/terminate actions as applicable.

The screen must answer "what owns port 3000?" immediately.

## Sharing a port

`Share…` stands on every HTTP port: on the project page after Open, which stays the main action, and in the port's details on the Ports page. It opens a dialog with the ways to share, each with who can open the address. A way whose tool is missing or not ready stays visible and says why. The dialog is the confirmation; there is no second one.

A shared port shows its address, who can open it, Copy and Stop under the local address.

## Tunnels page

One list, live tunnels first: shares, named tunnels, and tunnels started outside LocalDeck, which are labelled so.

- A row shows the status, the address, who can open it, the project and the port.
- Copy, Open and Stop or Run are visible. The QR code and the log expand in place.
- A tunnel LocalDeck started stops at once. Stopping any other asks first.
- Running a named tunnel that is already connected from another machine asks first, because visitors would be split between both.
- A tool that is missing or signed out gets one notice, with a command to copy where there is one.

Who can open an address is always said in words: Public, Invited emails only, or Tailnet only. Look and wording are in [`DESIGN.md`](../../DESIGN.md).

## Status model

### Running

The project has active runtime processes/components.

### Partial

The project is active but a previously-known/expected primary component is absent or only a subset of its known runtime is active. Do not fabricate "expected" components solely from stack metadata.

### Stopped

The project is remembered but currently has no attributed running processes.

### Attention

A meaningful actionable condition exists, such as:

- port conflict/ambiguous ownership;
- a LocalDeck-managed command exited unexpectedly;
- process action failed due to permissions;
- a known primary runtime disappeared unexpectedly.

Attention must supplement, not replace, the runtime state internally if the implementation benefits from separate state fields.

## Actions

Project overflow menu may contain:

- Open URL.
- Open Folder.
- Open in preferred editor.
- Open Terminal.
- Start.
- Restart.
- Stop.
- Project details/settings.

Individual process actions:

- Terminate.
- Force Kill.
- Copy command.
- Open working directory.

Force Kill must be visually/descriptively distinct from graceful termination.

## Search

Sidebar search should match:

```text
localdeck
3000
localhost:3000
next
~/Projects/localdeck
```

## Command palette

Examples:

```text
Open LocalDeck
Restart Anılarım
Stop PUQ
Open localhost:3000
Reveal process on :5173
Open Anılarım in Cursor
Switch to box
Add remote…
```

On a remote it offers that remote's pages, projects and addresses instead of this machine's.

A separate OS-global shortcut is optional.

## Keyboard

```text
⌘K        command palette
⌘F        search: the sidebar, or the ports while they are open
⌘1 – ⌘9   the first nine projects of the device, as listed
↑ ↓       the row above or below in the sidebar
⌘,        Settings
```

Linux uses `Ctrl` instead of `⌘`. Settings lists the shortcuts.

## Tray/menu bar

### macOS

Use a native tray/menu-bar item as a glance/quick-action surface.

A left click opens a compact LocalDeck panel in the app's own look. It behaves like a menu: it never takes the user out of the app they are in, and it closes on `Esc` or a click elsewhere. Every opening starts clean. A right click opens the native menu.

- **Search** on top has the keyboard when the panel opens. It finds projects, ports, processes and tunnels; the number beside it says how many rows are listed. `Esc` cancels an open question, then clears the search, then closes the panel.
- **The list** scrolls between search and menu, and shows only sections that have rows:
  - Running projects with their port or, like in the sidebar, what needs attention. A chevron shows a project's ports under it.
  - Other ports: listening ports without a project. `⌘T` switches to a list of all listening ports instead of projects; the choice is remembered.
  - Tunnels: live ones, and named ones that can be started here, each with its address and who can reach it. A new share starts in the main window.
  - Start: a few stopped projects with a start command.
- **A row** opens its page in the main window. Its quick actions appear on hover or keyboard focus: open, copy address, restart, stop, terminate.
- **Confirmation in place**: terminating a process, stopping a tunnel started outside LocalDeck and stopping all projects ask in the row itself before anything happens. All of these are graceful. A port whose owner is not certain can't be terminated here.
- **The menu** at the bottom:

| Command | Shortcut |
| --- | --- |
| Refresh | `⌘R` |
| Show All Ports / Show Projects | `⌘T` |
| Stop All Projects | `⌘K` |
| Open LocalDeck | `⌘O` |
| Tunnels… | |
| Settings… | `⌘,` |
| Quit LocalDeck | `⌘Q` |

### Linux

Use tray support where the environment supports it, but do not depend on identical left-click semantics across desktop environments. The native menu is the only tray surface.

Tray content should remain compact:

```text
LocalDeck
────────────
● LocalDeck     :1420
● Anılarım      :3000 :4000
────────────
Open LocalDeck
Quit
```

Do not build a second complex application inside the tray for v0.1.

## Empty state

When no project is running:

```text
No running projects

Start one of your development projects
and LocalDeck will detect it automatically.

Previously discovered
○ LocalDeck
○ Anılarım
```

Manual project addition may exist as a secondary escape hatch, never as the main onboarding path.

## Visual direction

Use shadcn/ui as primitives, not as a visual identity by itself.

Direction:

- compact: secondary details live in tooltips, but a page's main actions are always visible and named;
- native-feeling: system glass behind the sidebar and the tray panel on macOS, opaque on Linux;
- pages sit on a solid surface, so what is behind the window never makes them hard to read;
- related rows share one block with hairlines between them; controls have small corner radii;
- colour only where it says something: the project's own icon, status dots, warnings, and blue for links, the selection and the one main action;
- no decoration: no gradients, no generated icons;
- restrained shadows;
- light and dark themes;
- system sans-serif for UI;
- monospace for paths, commands, PIDs, and ports.

The interface should feel closer to a focused developer utility than a marketing dashboard.
