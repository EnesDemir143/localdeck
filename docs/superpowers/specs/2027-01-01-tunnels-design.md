# Tunnels: design and plan

Status: approved scope, extended in 0.4.0 by the
[remote control design](2027-01-01-remote-control-and-updates-design.md). Extends the v0.1 design;
where v0.1 lists a log viewer as a non-goal, the log of a tunnel is the one exception.

## Scope

| In | Out |
| --- | --- |
| Cloudflare Quick Tunnel, public or limited to invited emails | ngrok |
| Existing Cloudflare Named Tunnels: find, run, stop, log | Creating arbitrary named tunnels; an own-domain address creates one tunnel and one DNS record only |
| Tailscale Serve and Funnel | Tailscale Services, TCP forwarding, file serving |
| Tunnels started outside LocalDeck: shown, stopped only after asking | Kubernetes port forwarding |
| Address, copy, QR code, log | Keeping shares alive after LocalDeck quits (except persisted Serve/Funnel on a server, see below) |
| A denser menu-bar panel with search, ports and tunnels | Installing any tool |
| An address on the user's own domain, behind Cloudflare Access or public (0.4.0) | |
| Signing `cloudflared` and `tailscale` in through their own browser login (0.4.0) | |
| Sharing and opening ports of a server through its tools or SSH (0.4.0) | |

LocalDeck runs the user's own `cloudflared` and `tailscale`. Nothing is bundled.

Own domain, sign-in, ports of a server and their permissions moved into scope in 0.4.0; the present
rules are in the [remote control design](2027-01-01-remote-control-and-updates-design.md#sharing) and
the [security constraints](../../quality/02-security-and-performance.md#sharing). Tailscale Serve and
Funnel on a server are persistent there by Tailscale's own design and are taken back only when they
match LocalDeck's record; on this machine they remain foreground children.

## Decisions

1. **One update path.** `AppSnapshot.tunnels` carries everything; a change asks for a scan. The log is
   the only thing fetched separately, because it is long and rarely looked at.
2. **A share is a child process.** Quick and named tunnels are `cloudflared` children. Serve and Funnel
   run in Tailscale's *foreground* mode, whose configuration disappears with the process. So no share
   can silently survive as persistent configuration, and all four providers have one life cycle.
3. **Shares end with LocalDeck.** On quit every child gets `SIGTERM`, then `SIGKILL` after 2 s. If
   LocalDeck is killed instead, the next launch lists the leftovers as started outside LocalDeck.
4. **Quick tunnels ignore `~/.cloudflared/config.yml`** (`--config /dev/null`). Its ingress rules
   win over `--url` and would publish a different service than the chosen one.
5. **A named tunnel uses the local config only if that config names it.** Otherwise it also runs with
   `--config /dev/null`, so it never serves another tunnel's rules.
6. **Never touch what LocalDeck did not start**, except one explicit, confirmed stop of one tunnel. No
   `pkill`, no `tailscale serve reset`.
7. **Account calls only on demand.** `cloudflared tunnel list` contacts Cloudflare. It runs while the
   Tunnels page is open, never from the scanner.
8. **Log lines marked `ERR` are not failures.** cloudflared logs `ERR` for harmless things. A tunnel
   has failed when its process ends without having been asked to.
9. **Dev-server host checks.** Vite and friends refuse unknown host names. For Quick Tunnels LocalDeck
   can send `--http-host-header`; it is on by default for those stacks. Tailscale has no such option,
   so the dialog says what to allow.

## Facts checked on 2027-01-01

- cloudflared 2026.12.2: `tunnel --config /dev/null --no-autoupdate --metrics 127.0.0.1:0
  [--http-host-header H] [--allowed-mail M]… --url URL` works. It logs to stderr as
  `<rfc3339>Z INF|WRN|ERR message`; fatal argument errors are plain lines without that prefix.
- The address is printed inside a box (`|  https://x.trycloudflare.com   |`) before the first
  `Registered tunnel connection`. Only after that line does the address answer.
- The metrics server answers `GET /quicktunnel` → `{"hostname":"…"}` and `GET /ready` →
  `{"status":200,"readyConnections":1,…}`.
- A share made through LocalDeck's own code was public after about 5 s and gone 0.2 s after Stop. With
  `--allowed-mail`, a stranger gets Cloudflare's sign-in page and nothing of the local server.
- `--allowed-mail` needs cloudflared 2026.9.2. Quick tunnels have no SSE and 200 concurrent requests.
- `tailscale serve|funnel --yes --https=PORT TARGET` prints `Available within your tailnet:` or
  `Available on the internet:`, an empty line, then `https://host.ts.net[:port]/`, and stays in the
  foreground. If the tailnet has not enabled the feature it prints a `https://login.tailscale.com/…`
  address and either waits or exits with 0.
- Funnel listens on 443, 8443 and 10000 only. `tailscale serve status --json` is a `ServeConfig`
  (`TCP`, `Web`, `AllowFunnel`, `Foreground` keyed by session).
- Inside `Tailscale.app` the command line needs `TAILSCALE_BE_CLI=1`.

Not checked: Serve and Funnel against a live tailnet, because Tailscale was switched off on the
development machine.

## Contract

- Rust models: `src-tauri/src/models/tunnel.rs`, exported to `src/types/generated/`.
- Internal types shared by the providers: `src-tauri/src/services/tunnels/types.rs`.
- Commands: `src-tauri/src/commands/tunnels.rs`; typed wrappers in `src/lib/tauri.ts`.
- Shared frontend rules: `src/features/tunnels/tunnel-model.ts`.

## Identity

| Tunnel | `id` |
| --- | --- |
| Started by LocalDeck for a port | `share:<n>` |
| Named tunnel | `named:<uuid>` |
| cloudflared process without a known name | `process:<pid>` |
| Serve or Funnel entry of someone else | `tailscale:<host>:<port><mount>` |

A named tunnel is one row, whether stopped, run by LocalDeck or run by something else on this machine.

## Slices

1. Core: child supervision, state, log, commands, quit.
2. Cloudflare: arguments, output, discovery.
3. Tailscale: arguments, output, discovery.
4. Tunnels page, log, QR code, sidebar, command palette.
5. Share dialog on the project page and the Ports page.
6. Menu-bar panel, modelled on Port Killer's and adapted to `DESIGN.md`.
7. Notices, documentation, macOS release.

## Tests

- Unit: argument lists, output parsing with recorded output, discovery merging, state transitions.
- Integration (`src-tauri/tests/tunnels.rs`): the real commands and supervisor against stand-in
  `cloudflared` and `tailscale` scripts.
- Frontend: behaviour through the fake backend.
- By hand: one real Quick Tunnel to a throwaway local server.
