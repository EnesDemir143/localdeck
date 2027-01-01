<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="../images/logo-dark.svg"><img src="../images/logo-light.svg" width="112" alt="LocalDeck"></picture>
</p>

<h1 align="center">LocalDeck</h1>

<p align="center">
  <b>내 컴퓨터에서 실행 중인 모든 프로젝트를 한곳에서 보고 관리하세요.</b><br>
  흩어진 프로세스와 포트를 프로젝트로 정리해 주는 데스크톱 앱입니다.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/macOS%20%7C%20Linux-0F172A" alt="macOS | Linux">
  <a href="https://v2.tauri.app"><img src="https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&amp;logoColor=white" alt="Tauri 2"></a>
  <img src="https://img.shields.io/badge/Rust-stable-B7410E?logo=rust&amp;logoColor=white" alt="Rust">
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-MIT-green" alt="MIT"></a>
</p>

<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="README.tr.md">Türkçe</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.pt-BR.md">Português (Brasil)</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="README.ja.md">日本語</a> ·
  <b>한국어</b>
</p>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="../images/hero-dark.png"><img src="../images/hero-light.png" width="840" alt="LocalDeck 창: 사이드바에 실행 중인 프로젝트와 중지된 프로젝트가 있고, 옆에는 한 프로젝트의 CPU, 메모리, 주소, 포트, 구성 요소가 표시됨"></picture>
</p>

<p align="center">
  <a href="#기능">기능</a> ·
  <a href="#설치">설치</a> ·
  <a href="#업데이트">업데이트</a> ·
  <a href="#단축키">단축키</a> ·
  <a href="#인식하는-항목">인식하는 항목</a> ·
  <a href="#개인정보-보호">개인정보 보호</a> ·
  <a href="#제한-사항">제한 사항</a> ·
  <a href="#문서">문서</a>
</p>

개발 서버를 시작하면 LocalDeck이 찾아냅니다. 함께 움직이는 프로세스와 포트를 프로젝트 하나로 묶고, 사용 중인 자원을 보여 주며, 중지된 뒤에도 프로젝트를 기억합니다. 알맞은 터미널 탭을 찾지 않아도 프로젝트를 열고, 시작하고, 다시 시작하고, 중지할 수 있습니다.

다른 사람에게 보여 줘야 하나요? 포트에 링크를 만드세요. 내 Tailscale 네트워크에서만 열리는 비공개 링크, Cloudflare를 통한 공개 링크, 또는 Cloudflare Access 뒤에 있는 내 도메인의 주소로 공유할 수 있고, 열린 터널은 한곳에서 볼 수 있습니다.

서버에서 돌아가는 프로젝트도 있나요? SSH로 서버를 추가하면 다른 기기로 바꾸듯 전환할 수 있습니다. 서버가 허용하는 범위에서 프로젝트를 시작하고, 중지하고, 다시 시작하고, 로그를 읽고, 포트를 공유할 수 있습니다. 허용하면 코딩 에이전트도 무엇이 어디서 실행 중인지 짐작하지 않고 LocalDeck에 물어볼 수 있습니다.

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="../images/how-it-works-dark.svg"><img src="../images/how-it-works-light.svg" width="840" alt="서로 관련 없어 보이는 프로세스 일곱 개가 웹, API, 워커 구성 요소를 가진 프로젝트 하나로 묶이고, PostgreSQL은 미지정으로 남음"></picture>
</p>

시스템은 PID와 소켓만 압니다. LocalDeck은 프로세스 트리, 작업 폴더, 프로젝트 자체의 파일을 근거로 어느 프로젝트에 속하는지 알아냅니다. 근거가 없으면 없다고 말합니다. 모든 프로젝트가 함께 쓰는 PostgreSQL 서버는 미지정으로 남습니다.

<table>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/ports-dark.png"><img src="../images/ports-light.png" width="420" alt="Ports 페이지에 수신 대기 중인 모든 포트가 프로젝트, 구성 요소, 프로세스와 함께 표시됨"></picture><br><sub><b>포트:</b> 3000번 포트를 어느 프로젝트가 쓰는지 확인</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/palette-dark.png"><img src="../images/palette-light.png" width="420" alt="명령 팔레트에서 프로젝트와 그 프로젝트로 할 수 있는 작업을 모두 찾음"></picture><br><sub><b>⌘K:</b> 프로젝트, 포트, 작업 찾기</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/profiles-dark.png"><img src="../images/profiles-light.png" width="420" alt="Restart 메뉴에 기본 명령, 실행 프로필 두 개, 빈 포트 선택지가 있음"></picture><br><sub><b>실행 프로필:</b> 명령 하나 또는 여러 개를 함께 다시 시작</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/tray-dark.png"><img src="../images/tray-light.png" width="420" alt="메뉴 막대 패널에서 실행 중인 프로젝트, 포트, 터널을 검색한다"></picture><br><sub><b>메뉴 막대:</b> 편집기를 벗어나지 않고 열기, 다시 시작, 중지</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/tunnels-dark.png"><img src="../images/tunnels-light.png" width="420" alt="Tunnels 페이지는 각 터널의 주소, 열 수 있는 사람, QR 코드, 로그를 보여 준다"></picture><br><sub><b>터널:</b> 모든 주소와 열 수 있는 사람</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/share-dark.png"><img src="../images/share-light.png" width="420" alt="공유 창에서 Cloudflare Quick Tunnel, 내 도메인의 주소, Tailscale Serve, Tailscale Funnel을 고를 수 있다"></picture><br><sub><b>공유:</b> 포트에 비공개 또는 공개 링크를 만든다</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/remotes-dark.png"><img src="../images/remotes-light.png" width="420" alt="studio 서버에 있는 Storefront 프로젝트 페이지: 주소, 서비스, 상태, CPU, 메모리와 다시 시작, 중지, 공유, 로그 보기 작업이 표시됨"></picture><br><sub><b>원격 서버:</b> 서버에 있는 프로젝트도 클릭 한 번으로 확인</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/agents-dark.png"><img src="../images/agents-light.png" width="420" alt="Agent access 설정에 Off, Read, Control 선택지와 Claude Code를 연결하는 명령이 있음"></picture><br><sub><b>에이전트 접근:</b> 코딩 에이전트에 허용할 작업 결정</sub></td>
  </tr>
</table>

<p align="center"><sub>이미지는 가상의 프로젝트를 넣은 실제 앱 화면입니다. 앱 화면은 영어로 표시됩니다.</sub></p>

## 기능

- **프로젝트를 스스로 찾습니다:** 설정할 것이 없습니다. 창이 보이는 동안에는 약 2초마다, 백그라운드에서는 더 드물게 로컬 프로세스와 수신 대기 포트를 확인합니다
- **프로세스 네 개가 아니라 구성 요소 하나:** `bun → sh → vite → esbuild`는 CPU, 메모리, 포트와 함께 한 줄로 표시됩니다
- **3000번 포트의 주인을 압니다:** Ports 페이지에 수신 대기 중인 모든 TCP 포트가 프로젝트, 구성 요소, 프로세스와 함께 나옵니다
- **시작, 다시 시작, 중지:** 프로젝트 페이지, 명령 팔레트, 트레이에서 할 수 있습니다. Stop은 항상 정상 종료를 요청하고, Force Stop은 먼저 확인을 받는 별도 단계입니다
- **실행 프로필:** 웹 앱, API, 워커를 함께 시작하고, 하나라도 실행할 수 없으면 아무것도 시작하지 않습니다
- **빈 포트:** 포트가 사용 중이면 다음 빈 포트에서 프로젝트를 시작합니다
- **포트를 링크로 공유합니다:** 내 Tailscale 네트워크 안에서만, Cloudflare 또는 Tailscale을 통해 공개적으로, 또는 Cloudflare Access 뒤에 있는 내 도메인의 주소로 공유할 수 있습니다. Cloudflare 링크는 초대한 이메일로만 제한할 수도 있습니다. 공유마다 주소, QR 코드, 로그가 있습니다. 이 컴퓨터의 공유는 LocalDeck을 종료하면 끝납니다. 서버에서는 Serve와 Funnel이 중지할 때까지 남습니다
- **이미 있는 터널을 실행합니다:** Cloudflare의 이름 있는 터널(named tunnel)을 찾아 시작하고 중지합니다. LocalDeck 밖에서 시작한 터널도 목록에 나오며, 중지하기 전에 먼저 확인을 받습니다. 서버에 설정된 이름 있는 터널은 그 서버에서 실행할 수 있습니다
- **서버에서도 동작합니다:** SSH 설정에 있는 Linux 서버를 추가하고 사이드바 맨 위에서 전환하세요. 서버의 프로젝트, 컨테이너, 포트, 주소를 보고, 계정이 허용하는 범위에서 시작·중지·다시 시작하고, 로그를 읽고, 어떤 작업을 했는지 확인할 수 있습니다. 서버에는 아무것도 설치하지 않으며 LocalDeck은 `sudo`를 절대 쓰지 않습니다
- **스스로 업데이트합니다:** 새 버전이 있으면 알리고 동의한 뒤 설치합니다. macOS와 AppImage는 스스로를 바꿉니다. `.deb`는 릴리스 페이지를 엽니다
- **Linux 서비스와 컨테이너를 관리합니다:** Linux에서는 Services 페이지에 systemd 서비스와 Docker 및 Podman 컨테이너가 표시되고, 계정이 허용하는 범위에서 시작·중지·다시 시작할 수 있습니다. macOS에는 없습니다
- **코딩 에이전트의 질문에 답합니다:** [MCP 서버](#코딩-에이전트-연동)가 내 컴퓨터와 서버에서 어느 프로젝트가 어느 포트를 쓰는지 Claude Code 같은 에이전트에 알려 줍니다. 허용하면 에이전트가 프로젝트를 시작하고, 다시 시작하고, 중지할 수도 있고, 서버에서는 그 서버에 대해 켠 것만 할 수 있습니다
- **메뉴 막대에서 쓸 수 있습니다:** macOS에서는 창을 열지 않고도 패널에서 프로젝트, 포트, 터널을 찾아 다룰 수 있습니다
- **필요한 것을 엽니다:** 프로젝트의 주소, 폴더, 편집기, 터미널을 열며, 프로젝트별로 또는 전체에 대해 고를 수 있습니다
- **문제가 생기면 알려 줍니다:** 비정상 종료, 포트 충돌, 사라진 구성 요소를 알림으로 알리고, 원하면 다섯 번까지 시도하는 자동 재시작을 켤 수 있습니다
- **기억합니다:** 중지된 프로젝트, 고정한 항목, 직접 붙인 이름, 최근 이벤트 500개

## 설치

[최신 릴리스](https://github.com/EnesDemir143/localdeck/releases/latest)에서 macOS 및 Linux용 LocalDeck을 내려받으세요.

| 시스템 | 파일 | 상태 |
| --- | --- | --- |
| macOS(Apple Silicon 및 Intel) | `.dmg` | 유니버설 다운로드 하나. Apple Silicon에서 사용 중이며 Intel은 시험하지 않았습니다 |
| Linux(x86-64) | `.deb`, `.AppImage` | 둘 다 릴리스 워크플로에서 Ubuntu 22.04에서 열어 확인했습니다. 다른 배포판과 Wayland는 시험하지 않았습니다 |
| Windows | – | 지원하지 않음 |

`.deb`는 Debian과 Ubuntu용입니다. AppImage는 다른 배포판용이며 FUSE가 필요하고, `--appimage-extract-and-run`으로 실행할 수도 있습니다.

Apple의 공증을 받지 않은 앱이라 macOS가 처음 실행을 막습니다. 한 번 연 다음 “시스템 설정 → 개인정보 보호 및 보안 → 그래도 열기”를 선택하세요.

직접 빌드하려면 [Bun](https://bun.sh) 1.2 이상, 안정 버전 [Rust](https://rustup.rs), [Tauri에 필요한 시스템 패키지](https://v2.tauri.app/start/prerequisites/)가 필요합니다.

```bash
git clone https://github.com/EnesDemir143/localdeck.git
cd localdeck
bun install
bun run tauri build
```

앱은 `src-tauri/target/release/bundle/`에 만들어집니다. 첫 빌드는 몇 분 걸립니다. 패키지로 만들지 않고 써 보려면 `bun run tauri dev`를 실행하세요.

### 공유에 필요한 것

공유에는 직접 설치한 명령줄 도구를 사용합니다. 둘 다 선택 사항입니다. LocalDeck은 둘 다 설치하지 않습니다. 도구가 없거나 로그인되어 있지 않으면 알려 주며, 로그인할 수 있으면 클릭 후 브라우저에서 도구 자체의 로그인 페이지를 열고 끝내거나 취소할 때까지 기다립니다.

| 도구 | 용도 |
| --- | --- |
| [`cloudflared`](https://developers.cloudflare.com/tunnel/downloads/) | 계정 없이 쓰는 공개 링크(Quick Tunnel), 초대한 이메일만 여는 링크(2026.9.2 이상), 이미 있는 이름 있는 터널, Cloudflare 계정에 있는 내 도메인의 주소 |
| [`tailscale`](https://tailscale.com/download) | 내 Tailscale 네트워크에서만 열 수 있는 링크(Serve)와 공개 링크(Funnel) |

### 원격 서버에 필요한 것

`ssh`와 비밀번호를 묻지 않는 키로 이미 접속할 수 있는 Linux 서버가 필요합니다. 사이드바 맨 위에서 **Add remote…**를 선택한 다음, SSH 설정에 있는 호스트를 고르거나 `user@host`를 입력하세요. 새 서버를 신뢰할지 묻는 경우처럼 `ssh`가 질문을 한다면 먼저 터미널에서 한 번 접속하세요.

LocalDeck은 내 계정으로 접속하고, `sudo`를 절대 쓰지 않으며, 서버에 아무것도 설치하지 않습니다. 계정이 볼 수 없는 내용은 숨겨지고, 제어할 수 없는 작업은 이유와 함께, 가능하다면 서버에서 실행할 명령과 함께 표시됩니다. 제어에는 서버에 이미 설치된 도구를 사용합니다. systemd와 그 저널, Docker 또는 Podman, Tailscale, `cloudflared`입니다. 프로젝트를 시작하려면 로그아웃 후에도 남는 systemd 사용자 서비스 관리자가 필요합니다(`loginctl enable-linger <user>`). Tailscale Serve와 Funnel에는 `tailscale set --operator=<user>`가 필요합니다. 직접 시작한 프로젝트는 표시만 됩니다.

## 업데이트

LocalDeck은 하루에 한 번 GitHub에 새 버전이 있는지 묻습니다. **Settings → About**에서 이 확인을 끄고, 직접 확인하고, 현재 버전을 볼 수 있습니다. 새 버전이 제시되면 Settings 위에 항목이 나타나 설명을 엽니다. Update를 선택하기 전에는 아무것도 내려받거나 설치하지 않습니다. 설치 전에 LocalDeck의 서명으로 내려받은 파일을 검증하고, 동의하면 앱이 다시 시작됩니다.

macOS와 AppImage에서는 LocalDeck이 스스로를 바꿉니다. `.deb` 설치와 소스에서 빌드한 것은 앱이 바꾸지 않으며, 새 버전을 보여 주고 릴리스 페이지를 엽니다. LocalDeck은 관리자 비밀번호를 묻지 않습니다. 쓸 수 있는 위치에 앱을 두세요. 스스로를 바꿀 수 없으면 그렇다고 알려 줍니다. 0.3.0에는 업데이터가 없었으므로 0.4.0은 한 번 직접 설치하며, 그 뒤로는 업데이트가 앱 안에서 옵니다.

macOS 앱은 Apple 개발자 인증서로 서명되어 있지 않습니다. 업데이트 후 macOS가 폴더 접근 권한을 다시 물을 수 있습니다.

## 코딩 에이전트 연동

LocalDeck에는 [MCP](https://modelcontextprotocol.io) 서버가 내장되어 있습니다. **Settings → Agent access**에서 켜기 전까지는 꺼져 있으며, 사용하는 에이전트에 맞는 명령도 그곳에 있습니다. macOS에서 Claude Code를 쓴다면 다음과 같습니다.

```bash
claude mcp add localdeck -- /Applications/LocalDeck.app/Contents/MacOS/localdeck mcp
```

| 접근 수준 | 에이전트가 할 수 있는 일 |
| --- | --- |
| Off | 없음 |
| Read | 프로젝트, 포트, 터널, 원격 서버 보기, 빈 포트 찾기, LocalDeck에서 시작한 프로젝트의 출력 읽기 |
| Control | 추가로 이 컴퓨터의 프로젝트 시작, 다시 시작, 중지 |

서버에서 프로젝트, 포트, 서비스, 터널을 보고 빈 포트를 묻는 것은 Read로 남습니다. 로그를 읽거나, 무언가를 시작·중지하거나, SSH로 이 컴퓨터에 포트를 열거나, 터널을 실행하려면 **Settings → Agent access**가 Control이어야 하고 **Remote settings → Agent permissions**의 해당 스위치가 켜져 있어야 합니다. 기본값은 모두 꺼짐입니다: Read logs, Start, stop and restart, SSH port forwarding, Private tunnels, Public exposure. Public exposure를 켤 때 한 번 확인합니다.

에이전트는 프로세스를 강제 종료하거나, 설정을 바꾸거나, 임의의 명령을 실행하거나, 이 컴퓨터에서 터널을 열 수 없습니다. 서버에서는 그곳에서 켠 것 중 계정이 허용하는 것만 할 수 있습니다. LocalDeck이 실행 중이어야 하며, 내 사용자 계정의 프로그램만 연결할 수 있습니다.

## 단축키

| 작업 | macOS | Linux |
| --- | --- | --- |
| 프로젝트, 포트, 작업 찾기 | `⌘K` | `Ctrl+K` |
| 사이드바 검색, 포트가 열려 있으면 포트 검색 | `⌘F` | `Ctrl+F` |
| 처음 아홉 개 프로젝트 중 하나 열기 | `⌘1` – `⌘9` | `Ctrl+1` – `Ctrl+9` |
| 설정 열기 | `⌘,` | `Ctrl+,` |

설정에서 어느 앱에서든 명령 팔레트를 여는 시스템 전역 단축키도 고를 수 있습니다.

## 인식하는 항목

프로젝트는 실행 중인 프로세스 위쪽에서 가장 가까운 Git 루트, 워크스페이스 루트 또는 매니페스트입니다. 설정 파일은 필요 없습니다.

| | |
| --- | --- |
| **기술** | Next.js, Nuxt, Astro, Remix, SvelteKit, React, Vue, Svelte, Vite, NestJS, Laravel, Django, FastAPI, Flask, Tauri, Bun, Node.js, Deno, TypeScript, Rust, PHP, Python, Go, Docker |
| **시작 명령** | `package.json` 스크립트(Bun, pnpm, Yarn, npm), Makefile, justfile, Composer, Cargo, Docker Compose, Python 스크립트(uv, Poetry) |
| **편집기** | VS Code, Cursor, Zed, WebStorm, IntelliJ IDEA, PhpStorm, PyCharm, RustRover, GoLand |
| **터미널** | macOS의 Terminal, iTerm2, Warp, Ghostty, kitty, Alacritty, WezTerm과 Linux의 주요 터미널 |

## 개인정보 보호

- 계정도, 원격 측정도, LocalDeck 서버도 없습니다. LocalDeck이 스스로 보내는 요청은 내 컴퓨터에서 이미 열려 있는 포트로만 가며, HTTP로 응답하는지 확인하기 위한 것입니다. 자동 확인이 켜져 있는 동안에는 하루에 한 번 GitHub에 새 버전이 있는지 묻습니다.
- 업데이트는 동의한 뒤에만 이 저장소의 GitHub 릴리스 페이지에서 내려받고, 설치 전에 LocalDeck의 서명으로 검증합니다. `.deb`는 대신 릴리스 페이지를 엽니다.
- 포트를 공유하면 그 트래픽은 Cloudflare나 Tailscale을 거칩니다. 직접 공유를 시작했을 때만 그렇습니다. 내 도메인은 로그인하지 않고 Cloudflare Access가 보호하는지 확인하며, 공유하는 동안에도 확인합니다. Cloudflare와 Tailscale 로그인은 내가 클릭했을 때 브라우저에서만 이루어집니다. 공개 링크는 링크를 가진 사람이면 누구나 열 수 있습니다.
- 이름 있는 터널은 Tunnels 페이지가 열려 있는 동안에만 Cloudflare에서 조회합니다. 내 도메인은 요청할 때만 만듭니다.
- 추가한 서버에는 그 서버를 보고 있는 동안이나 나 또는 에이전트가 무언가를 요청할 때만 접속합니다. LocalDeck은 내 `ssh`와 키를 사용하며, 서버와 프로젝트에 대해 정한 것, 서버에서 한 일, 게시한 주소를 저장하고 키나 비밀번호는 저장하지 않습니다.
- 연결한 에이전트는 접근 수준이 허용하는 정보를 보고, 이를 자체 AI 서비스에 전달합니다. 프로세스의 명령줄은 절대 포함되지 않습니다. 이름과 로그에는 여전히 비밀이 있을 수 있습니다. 알려진 종류는 제거하지만 모든 비밀을 잡아낼 수는 없습니다.
- 프로젝트, 설정, 서버, 프로젝트에 대한 결정, 활동, 터널 주소는 내 컴퓨터의 SQLite 파일에 저장됩니다. CPU, 메모리, 프로세스, 서버 스냅샷은 디스크에 기록하지 않습니다.
- LocalDeck에서 시작한 프로젝트의 출력은 나만 읽을 수 있는 파일에 다음 시작 전까지 보관됩니다. 5MB를 넘으면 잘립니다. 터널과 서비스 로그는 길이를 제한해 표시하며 디스크에 기록하지 않습니다.
- 명령은 프로젝트 자체의 파일에서 가져오며 셸 없이 실행됩니다. 가져온 백업으로는 명령을 추가할 수 없습니다.

## 제한 사항

- 시스템은 다른 사용자의 프로세스 정보를 일부 숨깁니다. LocalDeck은 이를 제한된 접근으로 표시하고 추측하지 않습니다.
- Stop은 각 구성 요소에 종료를 요청합니다. 남은 것이 있으면 강제로 끝낼지는 직접 결정합니다. 서버에서는 Force stop이 별도의 단계이며 따로 확인합니다.
- LocalDeck에서 시작한 프로젝트는 앱을 종료해도 계속 실행됩니다. 이 컴퓨터의 공유와 터널은 앱과 함께 끝나지만, 내 도메인의 DNS 레코드는 Cloudflare 계정에 남습니다. 서버에서 Tailscale Serve와 Funnel은 중지할 때까지 남고, 그곳의 Quick Tunnel은 LocalDeck과 함께 끝납니다. LocalDeck이 강제로 종료되면 열린 공유가 남을 수 있으며, 다음 실행 시 LocalDeck 밖에서 시작한 것으로 목록에 나옵니다.
- Cloudflare Quick Tunnel은 가동 시간을 보장하지 않고, server-sent events를 전달하지 않으며, 동시에 200개의 요청을 처리합니다.
- Tailscale Serve와 Funnel을 통한 공유는 아직 실제 Tailscale 네트워크에서 시험하지 않았습니다. 내 도메인에서는 LocalDeck이 시작할 때와 공유하는 동안 Cloudflare Access를 확인합니다.
- 서버에서 LocalDeck이 시작·중지·다시 시작할 수 있는 것은 식별할 수 있는 것뿐입니다. 시작 명령이나 실행 프로필이 있는 프로젝트, 컨테이너, systemd 서비스입니다. 직접 시작한 프로세스는 읽기 전용으로 표시됩니다. `sudo`를 절대 쓰지 않으며, 시스템 서비스는 polkit이 이미 이 계정에 비밀번호 없는 작업을 허용할 때만 다룹니다.
- Linux에서는 Services 페이지에서 계정이 쓸 수 있는 systemd 사용자 서비스와 Docker 또는 Podman 컨테이너를 제어합니다. 시스템 서비스는 polkit이 이미 비밀번호 없이 허용할 때만입니다.
- 로그에는 비밀이 있을 수 있습니다. 알려진 종류는 프로젝트, 서비스, 터널 로그에서 제거하지만 모든 비밀을 잡아낼 수는 없습니다.
- Linux에서는 트레이 아이콘이 데스크톱 환경에 따라 달라집니다. 트레이가 없으면 창을 닫을 때 앱이 종료됩니다.
- LocalDeck은 터미널도, 완전한 Docker 관리 도구도, 서버 관리 패널도 아닙니다. 이미 설치된 도구로 식별할 수 있는 서비스와 컨테이너를 제어하고 그 로그와 자신이 만든 터널의 로그를 보여 주며, 임의의 파일은 보여 주지 않습니다. 원격 셸도 없습니다.

## 문서

| 안내서(영어) | 내용 |
| --- | --- |
| [개발](../development.md) | 준비, 테스트, 프로젝트 구조, 동작 방식 |
| [제품 비전](../product/01-product-vision.md) | 해결하려는 문제, 사용자, 원칙 |
| [탐지](../engine/01-discovery-and-classification.md) | 프로젝트, 구성 요소, 포트를 알아내는 방법 |
| [아키텍처](../architecture/01-system-architecture.md) | Rust가 맡는 부분과 React가 보여 주는 부분 |
| [보안과 성능](../quality/02-security-and-performance.md) | 프로세스 안전, 포트 확인 규칙, 자원 한도 |
| [테스트](../quality/01-testing-and-acceptance.md) | 대역 도구와 테스트가 확인하는 것 |
| [플랫폼](../platform/01-macos-linux.md) | macOS와 Linux 차이, 패키지, 업데이트 |

## 만든 사람

LocalDeck은 [Ogün Baysal](https://github.com/ogunbaysal/localdeck)이 시작했고, [aliyilmazco](https://github.com/aliyilmazco/localdeck)가 포크에서 개발을 이어 갔습니다. 이 저장소는 그 포크를 다시 포크한 것으로, 터널 기능을 더했습니다.

`cloudflared` 설정과 출력을 읽는 부분과 메뉴 막대 패널의 배치는 [PortKiller](https://github.com/productdevbook/port-killer)를 바탕으로 했습니다.

## 라이선스

[MIT](../../LICENSE). 다른 사람의 저작물에 대한 고지는 [THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md)에 있습니다.
