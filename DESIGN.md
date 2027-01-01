# LocalDeck design system

A compact, native-feeling developer utility: a glass sidebar, a solid page, neutral greys and one
blue. Not a marketing dashboard.

This file describes how the interface looks and behaves today, taken from the code. Screens and
navigation are defined in `docs/product/03-ux-information-architecture.md`; where the two disagree,
that document wins. Token values live in `src/index.css`; change them there, then here.

## Tokens

### Colour

| Token | Light | Dark | Use |
| --- | --- | --- | --- |
| `background` | `oklch(0.945 0 0)` | `oklch(0.26 0 0)` | sidebar; translucent on macOS (72% / 70%) |
| `content` | `oklch(0.975 0 0)` | `oklch(0.225 0 0)` | solid surface under every page |
| `card` | `oklch(1 0 0)` | white 5% | row blocks (`panel`), inputs |
| `popover` | `oklch(0.99 0 0 / 96%)` | `oklch(0.27 0 0 / 96%)` | menus, dialogs, toasts (76% / 74% on macOS) |
| `foreground` | `oklch(0.22 0 0)` | `oklch(0.97 0 0)` | primary text |
| `muted-foreground` | `oklch(0.4 0 0)` | `oklch(0.85 0 0)` | secondary text, idle icons |
| `secondary` | black 7% | white 10% | secondary buttons, badges |
| `accent` | black 8% | white 12% | hover and open state; **not** a brand colour |
| `border` | black 11% | white 11% | hairlines |
| `input` | black 18% | white 18% | control borders |
| `primary` | `oklch(0.58 0.2 258)` | `oklch(0.62 0.19 258)` | the one main action, the selected sidebar row |
| `link` | `oklch(0.5 0.19 258)` | `oklch(0.83 0.1 250)` | URLs and ports that open something |
| `live` | `oklch(0.74 0.2 150)` | same | running dot |
| `partial` | `oklch(0.78 0.17 68)` | same | partial dot |
| `success` | `oklch(0.52 0.14 152)` | `oklch(0.82 0.16 152)` | status text |
| `warning` | `oklch(0.56 0.14 60)` | `oklch(0.85 0.14 78)` | warning text and icons |
| `destructive` | `oklch(0.55 0.21 25)` | `oklch(0.72 0.17 22)` | errors, Force Stop, Force Kill |

`live` and `partial` fill dots only. Their text colours are `success` and `warning`.

### Type

System sans for the interface, system mono for machine text. No web fonts.

| Class | Size / line | Use |
| --- | --- | --- |
| `text-xs` | 12 / 16 px | metadata, hints, table heads |
| `text-sm` | 13 / 19.2 px | default body and controls |
| `text-base` | 14 / 20.8 px | empty-state titles, the Ports answer line |
| `text-xl` | Tailwind default | page title (`font-bold tracking-tight`), metric figures (`font-semibold`) |

- Section headings are `text-sm font-semibold`, in sentence case.
- Paths, commands, PIDs, log lines and ports in diagnostic tables use `Mono` or `font-mono`.
- Numbers that change or line up use `tabular-nums`.

### Shape and depth

- The base radius is 8px: `rounded-sm` 4.8, `md` 6.4, `lg` 8, `xl` 10.4, `2xl` 12.8.
- Buttons, sidebar rows and menu items use `md`; inputs `lg`; panels and menus `xl`; dialogs `2xl`.
- Controls lie flat (`--shadow-xs` is empty). Only `glass-float` casts a shadow.
- Glass shows in the sidebar, the tray panel and floating layers. Pages are always solid. Linux has
  no window glass, so nothing may depend on translucency to be readable.

### Window

Default 1040 × 700, minimum 720 × 480. The sidebar is 240px, the menu-bar panel 340px.
Below 720px of available space, Navigation switches between the sidebar and the page.
Pages are one column, `max-w-4xl`,
with 28px side padding. Check every screen at the minimum size.

## Utilities

- `panel`: rows that belong together; one card with hairlines between rows. Never nest panels.
- `glass-float`: menus, dialogs and popovers.
- `focus-visible`: shows only while the keyboard moves focus. Keep the built-in rings.

## Components

Reuse these before adding anything. Import from `@/components/shared` or `@/components/ui`.

| Need | Use |
| --- | --- |
| Page title, count, filters, actions | `PageHeader` |
| Heading above a list | `SectionHeader` |
| List of related rows | `<ul className="panel">`; rows are `min-h-10.5`, `pl-3.5 pr-2` |
| Label and value | `dl.panel` rows as in `overview-section.tsx` |
| Setting | `SettingsSection` + `SettingRow` |
| Diagnostic table | `panel px-1.5` around `Table`, details expand in place as on Ports |
| Project state | `StatusBadge`, `StatusDot` |
| Button that can be unavailable | `ActionButton` with `disabledReason` |
| Copy something | `CopyButton`; it confirms in place, without a toast |
| Confirm a risky action | `ConfirmDialog`, or `useConfirmedActions` for project actions |
| Nothing to show | `EmptyState` |
| A failed load | `ErrorState` with a retry |
| Run a backend command | `runAction`, which reports success and failure |
| Icons | `lucide-react` only |

### Buttons

| Variant | Use |
| --- | --- |
| `default` | the one main action of a page or dialog |
| `outline` | every other named action |
| `ghost` | icon buttons and quiet actions inside rows |
| `destructive` | forceful or irreversible actions only, never a graceful Stop |

Heights: `xs` 24, `sm` 28, `default` 32. Headers and rows use `sm`; dense diagnostics use `xs`.
An icon-only button needs both `aria-label` and `title`.

## Rules

1. Projects come first. A port or process is shown with its project when the evidence supports it,
   and as unassigned when it does not.
2. Colour means something: a project's icon, a status, a problem, a link, the selection, the main
   action. Never decoration.
3. Status is never colour alone. Pair the dot with a word or an accessible label.
4. Main actions stay visible, named and in the same place. Secondary details go in tooltips.
5. A disabled action says why.
6. Sidebar rows carry one fact: a problem, a transition, or a port. Nothing else.
7. Graceful and forceful actions are visibly different, and a graceful one never escalates silently.
8. Say what is known. Use "probably HTTP", "Owner not visible", "Checking…"; never invent a state.
9. Keep the last good data on screen when a refresh fails, and say that it is old.
10. No gradients, no coloured glows, no generated art, no cards inside cards.
11. Motion is short and functional: 100ms fade and zoom on floating layers, a pulse while stopping.

## Writing

- English, sentence case, short. Button labels are verbs: Open, Stop, Copy URL.
- An ellipsis ends a label that opens a dialog ("Change…") or names work in progress ("Stopping…").
- A confirmation title asks the question, its text states the consequence, its button repeats the verb.
- An error says what failed and what to do next. Raw tool output is a detail, not the message.

## Accessibility

- Everything works from the keyboard. Lists that act like menus support the arrow keys and `Esc`.
- Sections have `aria-label` or `aria-labelledby`. Decorative icons are `aria-hidden`.
- Changing results use `role="status"` or `aria-live="polite"`; failures use `role="alert"`.
- Text contrast should be at least 4.5:1 in both themes. On `content` and `card` every text token
  meets it. Known gaps: white on `primary` (4.4 light, 3.7 dark), and `warning` (4.1) and `success`
  (4.4) on the light sidebar. Contrast over macOS glass depends on what is behind it; check by eye.

## Remotes

How another machine follows the rules above. What it does is in
`docs/superpowers/specs/2027-01-01-remotes-design.md` and Part 2 of
`docs/superpowers/specs/2027-01-01-remote-control-and-updates-design.md`.

- **The device switcher** is a `ghost` button as wide as the sidebar, above the search: device icon, name,
  chevron. Its menu checks the current device. A target stands under a name only when two names are equal.
  `Move up` and `Move down` change the place of the current remote and leave the menu open.
- **Every page names its server**: a project says `on box` beside its status, a list says `10 ports on box`. The
  user's own name for it goes before the host name. A question before something forceful names it too.
- **The same page as at home**, with the same actions in the same places. None of them reaches this machine.
  A project has a plain folder, or a container when it has no folder: its own icon stays on the server.
- **The sidebar** groups projects as Pinned, Running and Stopped. Below are Services, Ports, Tunnels, Activity and
  `Remote settings`; LocalDeck's own Settings stay last.
- Activity and `Remote settings` work while the server can't be reached.

### Actions

| State | Shown as |
| --- | --- |
| Under way | the action in words (`Stopping…`) with a pulsing dot, and `Stop waiting` |
| Done | the new state, once the server was read again, and a short toast |
| Not confirmed | a `warning` toast "Not confirmed: Stop web" with the reason. Never as done |
| Given up | "Stopped waiting", and that it may still happen |
| Not available | disabled with the reason. A command that helps stands below, with a `CopyButton` |

- Stop and Restart ask nothing, as at home. `Force stop…` is in the menu, `destructive` and confirmed.
- Processes are only listed. What is controlled is the project, container or service they belong to.

### Services

- One list for units and containers, here (Linux only) and on a remote: `ServiceList`. Groups: Needs attention,
  Running, Stopped. A row has Log, Start or Stop, and a menu with the rest.
- What the account may not do stands below the list, in `text-xs`, never as an empty list.
- A log is read when it is opened and on Refresh, stays at its end until the user scrolls up, and says that secrets
  can still appear in it.

### Addresses

Always published ones, with their reach in words. `localhost` only for a port that is forwarded to this machine.

| Something listens behind it | Dot | Text | Open |
| --- | --- | --- | --- |
| Yes | `live` | Active | yes |
| No | `partial` | Nothing is listening on :11470 | no |
| Can't be told | hollow | Not known if something is listening | yes |

- A port without an address reads "Not reachable from here", one without an owner "Owner not visible".
- Stopping an address that LocalDeck published is confirmed by its name. Any other says "Set up outside
  LocalDeck" and can't be stopped here.

### Agent permissions

One switch per capability, all off, with a line that says which level `Settings › Agent access` is on. Turning on
Public exposure is confirmed. The user's own actions have no switch.

### Reading

- The first look says `Connecting to box…`. Later ones are quiet unless the user asked.
- A failed look keeps the facts, and says above them why and how old they are. Without any facts the reason takes
  the page, with Retry. Where a command helps, it is shown with a `CopyButton`.
- What could not be read stands below the lists, in `text-xs` and `muted-foreground`.

## Updates

How a new version follows the rules above. What it does is in Part 1 of
`docs/superpowers/specs/2027-01-01-remote-control-and-updates-design.md`.

- **The chip** is a row directly above Settings in the sidebar, on every device, filled with `secondary`. It is
  only there for a newer version that wasn't skipped, or one being installed. It says one thing in words, with
  the version or the percentage beside it.
- **Its card** floats beside the sidebar (`glass-float`), so the project list keeps its room at 720 × 480. Opening
  it focuses the card, not a button. `Esc` closes it.
- **Settings → About** has the same details and actions, also for a skipped version, and the daily check.
- **Release notes** are plain text with their line breaks, never HTML, and scroll when they are long.

| State | Chip | Text | Actions |
| --- | --- | --- | --- |
| Available | Update available | Available. You have 0.4.0. | Update, Skip this version |
| Downloading | Downloading… | Downloading… 12 of 30 MB, with a bar | none |
| Verifying | Verifying… | Verifying… | none |
| Ready | Update ready | Ready. It is installed when LocalDeck restarts. | Restart to update |
| Failed | Update failed | the reason, in one sentence | Try again, Skip this version |
| Skipped | none | You skipped this version. (Settings only) | Update |

- Without a known size the bar pulses, and stands still with reduced motion. It never shows a made-up share.
- An installation that can't replace itself gets `Open release page` instead of `Update`, and is never said to be
  updated.
- The restart is confirmed: tunnels and SSH connections close, MCP clients reconnect, projects keep running.
- A check that fails is a quiet sentence in Settings: no toast, no dialog, no colour.

## Tunnels

How sharing a port follows the rules above. What it does is in
`docs/superpowers/specs/2027-01-01-tunnels-design.md`, and under "Sharing" in
`docs/superpowers/specs/2027-01-01-remote-control-and-updates-design.md`.

### Reach is the first thing to show

Who can open the address matters more than which tool provides it. Show reach in words, always, next
to the address. The provider is secondary text.

| Provider | Reach label | Tone |
| --- | --- | --- |
| Tailscale Serve | Tailnet only | neutral (`muted-foreground`) |
| Cloudflare Quick Tunnel | Public | `warning` |
| Cloudflare Quick Tunnel with allowed emails | Invited emails only | neutral |
| Own domain, protected by Cloudflare Access | Allowed people only | neutral |
| Own domain for anyone, any other Named Tunnel | Public | `warning` |
| Tailscale Funnel | Public | `warning` |
| Port of a remote through SSH | This Mac only, or This computer only | neutral |

A named tunnel that was set up elsewhere may sit behind Cloudflare Access too. LocalDeck has not checked
that, so it still says Public and does not claim the address is protected.

### Where it appears

- **Project page:** `Share…` is an `outline` action on an HTTP port's row, after `Open`. `Open` stays
  the main action. A shared port shows its address and reach under the local one, in the same panel.
- **Ports page:** the same `Share…` in the expanded port detail.
- **Menu-bar panel:** live tunnels and named ones that can be run, with Copy, Open, Stop and Run. New
  shares start in the main window.
- **Sidebar:** a `Tunnels` place between Ports and Activity. Project rows keep their single fact and
  get no tunnel badge.
- **Tunnels page:** `PageHeader`, then one panel. A row shows status, address, reach, project and
  port, then Copy, Open and Stop. QR code and log expand in place, like a port's details. Ports of remotes
  that are open here follow under "From your remotes", as `:8080 on box` and without a QR code. What a remote
  shares itself is listed on that remote's pages only.

### Status

| State | Dot | Text |
| --- | --- | --- |
| Connecting | `partial`, pulsing | Connecting… |
| Active | `live` | Active |
| Local port closed | `partial` | Nothing is listening on :3000 |
| Stopping | `live`, pulsing | Stopping… |
| Failed | `destructive` | the reason, in one sentence |

Show an address as Active only after the provider confirms it. A tunnel that LocalDeck did not start
is labelled "Started outside LocalDeck".

### Behaviour

- The Share dialog is the confirmation. It says who will be able to reach the server, and its button
  repeats that: `Share publicly`, `Share with invited emails`, `Share on tailnet`. Not destructive styling.
- The most private way that is ready is chosen first. What was chosen stays when a tool comes or goes.
- **An own domain** is for allowed people unless the user says otherwise. Its button is `Continue` then,
  because nothing is shared yet: the same dialog goes on to `Protect shop.example.com`, a list of steps with an
  icon and a word each, the result of the last check, and `Share with allowed people`, which stays disabled
  until the address is protected. The check repeats quietly while the window has the focus; only a changed
  result is announced. Closing or `Back` shares nothing.
- **On a remote** the dialog is called `Share :8080 on box`. `Open on this Mac` comes first and is chosen. What
  stays on after LocalDeck quits says so. A way that doesn't work for this port is disabled with its reason.
- Stopping a tunnel LocalDeck started needs no confirmation. Stopping one it did not start does.
- A missing or signed-out CLI is a normal state: say what is missing, offer the command with a
  `CopyButton`, and keep the other providers usable. Never install or sign in silently.
- Where the browser can sign a tool in, `Sign in…` stands beside the reason. Then it says "Waiting for Cloudflare
  in your browser…" with `Cancel`. A login that failed is a quiet sentence. A tool on a remote is never signed in
  from here; its command says on which server to run it.
- The QR code is black on white in both themes, with a quiet zone, so cameras can read it.
- The log is `font-mono text-xs`, selectable, bounded, and follows the end until the user scrolls up.
  Tokens and credentials never appear in it.
