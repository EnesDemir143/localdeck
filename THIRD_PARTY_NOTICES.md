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

LocalDeck runs these programs only if you have installed them yourself. They are not part of LocalDeck, and none of their code is copied into it. Their own licences apply to them, and the terms of Cloudflare and Tailscale apply to the services behind them.

Cloudflare, Tailscale and the other names used here are trademarks of their owners. LocalDeck is not affiliated with or endorsed by any of them.
