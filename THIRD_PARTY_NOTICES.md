# Third-party notices

LocalDeck is released under the [MIT License](LICENSE). This file covers work by others that parts of LocalDeck are adapted from, and the separate programs it can use.

## PortKiller

<https://github.com/productdevbook/port-killer>

Adapted from PortKiller:

- reading the configuration and the output of `cloudflared`
- the layout of the menu-bar panel

PortKiller is released under this licence:

```text
MIT License

Copyright (c) 2025 PortKiller Contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Programs LocalDeck can use

| Program | Licence |
| --- | --- |
| [`cloudflared`](https://github.com/cloudflare/cloudflared) | Apache-2.0 |
| [`tailscale`](https://github.com/tailscale/tailscale) | BSD-3-Clause |
| [`ssh`](https://www.openssh.com) (OpenSSH) | BSD and similar |
| [`docker`](https://github.com/moby/moby) | Apache-2.0 |
| [`podman`](https://github.com/containers/podman) | Apache-2.0 |
| systemd (`systemctl`, `journalctl`, `systemd-run`, `loginctl`) | LGPL-2.1-or-later |

LocalDeck runs these programs only if they are on your computer already. On a Linux machine and on a remote it also asks `systemctl`, `journalctl`, `systemd-run`, `docker`, `podman` and `tailscale`, if they are there. None of them are part of LocalDeck, and none of their code is copied into it. Their own licences apply to them, and the terms of Cloudflare and Tailscale apply to the services behind them.

## Libraries

LocalDeck is built with open-source libraries, listed with their versions in `src-tauri/Cargo.lock` and `bun.lock`. The MCP server uses [`rmcp`](https://github.com/modelcontextprotocol/rust-sdk), the official Rust SDK of the Model Context Protocol, under the Apache License 2.0. The updater uses [`tauri-plugin-updater`](https://github.com/tauri-apps/plugins-workspace), the official Tauri updater plugin, under Apache-2.0 or MIT, and [`minisign-verify`](https://github.com/jedisct1/rust-minisign-verify), under MIT. Requests over HTTPS use [`reqwest`](https://github.com/seanmonstar/reqwest) (MIT or Apache-2.0), [`rustls`](https://github.com/rustls/rustls) (Apache-2.0, ISC or MIT) and [`ring`](https://github.com/briansmith/ring) (Apache-2.0 and ISC).

Cloudflare, Tailscale and the other names used here are trademarks of their owners. LocalDeck is not affiliated with or endorsed by any of them.
