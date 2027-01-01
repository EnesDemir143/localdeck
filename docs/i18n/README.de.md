<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="../images/logo-dark.svg"><img src="../images/logo-light.svg" width="112" alt="LocalDeck"></picture>
</p>

<h1 align="center">LocalDeck</h1>

<p align="center">
  <b>Alle Projekte sehen und steuern, die auf deinem Rechner laufen.</b><br>
  Eine Desktop-App, die aus losen Prozessen und Ports Projekte macht.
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
  <b>Deutsch</b> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.pt-BR.md">Português (Brasil)</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ko.md">한국어</a>
</p>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="../images/hero-dark.png"><img src="../images/hero-light.png" width="840" alt="Das LocalDeck-Fenster: laufende und gestoppte Projekte in der Seitenleiste, daneben die Seite eines Projekts mit CPU, Speicher, Adresse, Ports und Komponenten"></picture>
</p>

<p align="center">
  <a href="#funktionen">Funktionen</a> ·
  <a href="#installation">Installation</a> ·
  <a href="#tastenkürzel">Tastenkürzel</a> ·
  <a href="#was-es-erkennt">Was es erkennt</a> ·
  <a href="#datenschutz">Datenschutz</a> ·
  <a href="#grenzen">Grenzen</a> ·
  <a href="#dokumentation">Dokumentation</a>
</p>

Starte einen Dev-Server, und LocalDeck findet ihn. Es fasst zusammengehörige Prozesse und Ports zu einem Projekt zusammen, zeigt ihren Verbrauch und merkt sich das Projekt auch nach dem Stoppen. Du kannst es öffnen, starten, neu starten oder stoppen, ohne den richtigen Terminal-Tab zu suchen.

Willst du es jemandem zeigen? Gib einem Port einen Link, privat in deinem Tailscale-Netz oder öffentlich über Cloudflare, und sieh alle offenen Tunnel an einem Ort.

Laufen einige deiner Projekte auf einem Server? Füge ihn über SSH hinzu und wechsle wie zu einem anderen Gerät zu ihm. Und wenn du es erlaubst, kann dein Coding-Agent LocalDeck fragen, was wo läuft, statt zu raten.

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="../images/how-it-works-dark.svg"><img src="../images/how-it-works-light.svg" width="840" alt="Aus sieben einzelnen Prozessen wird ein Projekt mit Web-, API- und Worker-Komponente, PostgreSQL bleibt ohne Zuordnung"></picture>
</p>

Dein System kennt nur PIDs und Sockets. LocalDeck leitet aus dem Prozessbaum, dem Arbeitsordner und den Dateien des Projekts ab, wozu sie gehören. Fehlt der Beleg, sagt es das auch: Ein PostgreSQL-Server, den alle Projekte nutzen, bleibt ohne Zuordnung.

<table>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/ports-dark.png"><img src="../images/ports-light.png" width="420" alt="Die Seite Ports zeigt jeden lauschenden Port mit Projekt, Komponente und Prozess"></picture><br><sub><b>Ports:</b> sehen, welches Projekt auf Port 3000 läuft</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/palette-dark.png"><img src="../images/palette-light.png" width="420" alt="Die Befehlspalette findet ein Projekt und alles, was man damit tun kann"></picture><br><sub><b>⌘K:</b> jedes Projekt, jeden Port und jede Aktion finden</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/profiles-dark.png"><img src="../images/profiles-light.png" width="420" alt="Das Menü Restart bietet den Hauptbefehl, zwei Startprofile und einen freien Port"></picture><br><sub><b>Startprofile:</b> einen oder mehrere Befehle zusammen neu starten</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/tray-dark.png"><img src="../images/tray-light.png" width="420" alt="Das Panel in der Menüleiste durchsucht laufende Projekte, Ports und Tunnel"></picture><br><sub><b>Menüleiste:</b> öffnen, neu starten oder stoppen, ohne den Editor zu verlassen</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/tunnels-dark.png"><img src="../images/tunnels-light.png" width="420" alt="Die Seite Tunnels zeigt jeden Tunnel mit Adresse, Reichweite, QR-Code und Protokoll"></picture><br><sub><b>Tunnel:</b> jede Adresse und wer sie öffnen kann</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/share-dark.png"><img src="../images/share-light.png" width="420" alt="Der Dialog zum Teilen bietet Cloudflare Quick Tunnel, Tailscale Serve und Tailscale Funnel"></picture><br><sub><b>Teilen:</b> einem Port einen privaten oder öffentlichen Link geben</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/remotes-dark.png"><img src="../images/remotes-light.png" width="420" alt="Der Gerätewechsler über der Seitenleiste zeigt diesen Mac und zwei Server. Daneben ist ein Projekt auf einem Server mit Adresse, Containern und Prozessen"></picture><br><sub><b>Remotes:</b> die Projekte auf deinen Servern, nur einen Klick entfernt</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/agents-dark.png"><img src="../images/agents-light.png" width="420" alt="Die Einstellungen für den Agentenzugriff: aus, lesen oder steuern, und der Befehl zum Verbinden von Claude Code"></picture><br><sub><b>Agentenzugriff:</b> festlegen, was Coding-Agenten tun dürfen</sub></td>
  </tr>
</table>

<p align="center"><sub>Die Bilder zeigen die echte Oberfläche der App mit erfundenen Projekten. Die Oberfläche ist auf Englisch.</sub></p>

## Funktionen

- **Findet Projekte von selbst:** Es gibt nichts einzurichten. LocalDeck prüft lokale Prozesse und lauschende Ports etwa alle zwei Sekunden, solange das Fenster sichtbar ist, und im Hintergrund seltener
- **Eine Komponente statt vier Prozesse:** `bun → sh → vite → esbuild` ist eine Zeile mit CPU, Speicher und Port
- **Weiß, wer auf Port 3000 läuft:** Die Seite Ports zeigt jeden lauschenden TCP-Port mit Projekt, Komponente und Prozess
- **Starten, neu starten, stoppen:** auf der Projektseite, in der Befehlspalette oder über das Tray-Symbol. Stop beendet immer sauber, Force Stop ist ein eigener Schritt und fragt vorher nach
- **Startprofile:** Web-App, API und Worker starten zusammen, oder gar nicht, wenn sich einer davon nicht starten lässt
- **Freie Ports:** Ist ein Port belegt, startet das Projekt auf dem nächsten freien
- **Gibt einen Port per Link frei:** privat in deinem Tailscale-Netz oder öffentlich über Cloudflare oder Tailscale. Ein Cloudflare-Link lässt sich auch auf eingeladene E-Mail-Adressen beschränken. Jede Freigabe hat eine Adresse, einen QR-Code und ein Log und endet, wenn du LocalDeck beendest
- **Nutzt deine vorhandenen Tunnel:** Findet deine benannten Cloudflare-Tunnel (Named Tunnels), startet und stoppt sie. Auch außerhalb von LocalDeck gestartete Tunnel werden angezeigt, und vor dem Stoppen fragt es nach
- **Zeigt auch deine Server:** Füge einen Linux-Server aus deiner SSH-Konfiguration hinzu und wechsle oben in der Seitenleiste zu ihm. Du siehst seine Projekte, Container, Ports und Tailscale-Adressen sowie Adressen, die ins Leere führen. Dort wird nichts installiert oder geändert
- **Antwortet deinem Coding-Agent:** Ein [MCP-Server](#für-coding-agenten) sagt Claude Code und anderen, welches Projekt auf welchem Port läuft – hier und auf deinen Servern. Wenn du es erlaubst, können sie Projekte auch starten, neu starten und stoppen
- **Funktioniert aus der Menüleiste:** Unter macOS findet und steuert ein Panel Projekte, Ports und Tunnel, ohne dass du das Fenster öffnest
- **Öffnet das Richtige:** Adresse, Ordner, Editor oder Terminal des Projekts, einstellbar pro Projekt oder für alle
- **Meldet sich, wenn etwas ausfällt:** Benachrichtigungen bei Abstürzen, Portkonflikten und verschwundenen Komponenten, dazu auf Wunsch ein automatischer Neustart, der nach fünf Versuchen aufgibt
- **Merkt sich:** gestoppte und angeheftete Projekte, eigene Namen und die letzten 500 Ereignisse

## Installation

Lade LocalDeck für macOS aus dem [neuesten Release](https://github.com/EnesDemir143/localdeck/releases/latest) herunter.

| System | Datei | Stand |
| --- | --- | --- |
| macOS | `.dmg` | Auf Apple Silicon gebaut und im Einsatz. Intel sollte funktionieren, ist aber nicht getestet |
| Linux (X11 oder Wayland) | – | Mit den Schritten unten aus dem Quellcode bauen. Noch nicht auf einem echten Desktop benutzt |
| Windows | – | Nicht unterstützt |

Dieser Fork veröffentlicht nur Pakete für macOS. Die [Pakete von aliyilmazco/localdeck](https://github.com/aliyilmazco/localdeck/releases) gibt es auch für Linux, sie enthalten aber keine Tunnel.

macOS blockiert die App beim ersten Start, weil Apple sie nicht notarisiert hat. Öffne sie einmal und wähle dann **Systemeinstellungen → Datenschutz & Sicherheit → Dennoch öffnen**.

Zum Selberbauen brauchst du [Bun](https://bun.sh) 1.2 oder neuer, stabiles [Rust](https://rustup.rs) und [die Systempakete für Tauri](https://v2.tauri.app/start/prerequisites/):

```bash
git clone https://github.com/EnesDemir143/localdeck.git
cd localdeck
bun install
bun run tauri build
```

Die App liegt danach in `src-tauri/target/release/bundle/`. Der erste Build dauert ein paar Minuten. Zum Ausprobieren ohne Paket genügt `bun run tauri dev`.

### Was du zum Freigeben brauchst

Freigaben nutzen Kommandozeilenprogramme, die du selbst installierst. Beide sind optional. LocalDeck installiert nichts und meldet sich nirgends an. Fehlt ein Programm oder ist es nicht angemeldet, sagt LocalDeck das.

| Programm | Wofür |
| --- | --- |
| [`cloudflared`](https://developers.cloudflare.com/tunnel/downloads/) | Öffentliche Links ohne Konto (Quick Tunnel), Links für eingeladene E-Mail-Adressen (ab 2026.9.2) und deine vorhandenen benannten Tunnel |
| [`tailscale`](https://tailscale.com/download) | Links, die nur dein Tailscale-Netz öffnen kann (Serve), und öffentliche Links (Funnel) |

### Was Remotes brauchen

Ein Server, den du bereits mit `ssh` und einem Schlüssel erreichst und auf dem Linux läuft. Wähle oben in der Seitenleiste im Menü **Add remote…** und nimm einen Host aus deiner SSH-Konfiguration oder gib `user@host` ein. Wenn `ssh` eine Frage stellen würde, etwa ob du einem neuen Server vertrauen willst, verbinde dich zuerst einmal in einem Terminal.

LocalDeck liest den Server, während du ihn ansiehst, als der Benutzer, mit dem du dich verbindest. Was dieser Benutzer nicht sehen darf, etwa die Prozesse anderer, bleibt verborgen. Container werden über Docker oder Podman gefunden, Adressen über Tailscale Serve und Funnel.

## Für Coding-Agenten

LocalDeck hat einen eingebauten [MCP](https://modelcontextprotocol.io)-Server. Er ist ausgeschaltet, bis du ihn unter **Settings → Agent access** einschaltest; dort findest du auch den Befehl für deinen Agenten. Für Claude Code auf macOS:

```bash
claude mcp add localdeck -- /Applications/LocalDeck.app/Contents/MacOS/localdeck mcp
```

| Zugriff | Was ein Agent tun kann |
| --- | --- |
| Aus | Nichts |
| Lesen | Projekte, Ports, Tunnel und Remotes sehen, einen freien Port finden und die Ausgabe von Projekten lesen, die über LocalDeck gestartet wurden |
| Steuern | Zusätzlich Projekte auf diesem Rechner starten, neu starten und stoppen |

Ein Agent kann niemals einen Prozess erzwingen, einen Tunnel öffnen, Einstellungen ändern, eigene Befehle ausführen oder etwas auf einem Server ändern. LocalDeck muss laufen, und nur Programme deines eigenen Benutzerkontos können sich verbinden.

## Tastenkürzel

| Aktion | macOS | Linux |
| --- | --- | --- |
| Projekt, Port oder Aktion finden | `⌘K` | `Ctrl+K` |
| In der Seitenleiste suchen, oder in den Ports, wenn sie offen sind | `⌘F` | `Ctrl+F` |
| Eines der ersten neun Projekte öffnen | `⌘1` – `⌘9` | `Ctrl+1` – `Ctrl+9` |
| Einstellungen öffnen | `⌘,` | `Ctrl+,` |

In den Einstellungen lässt sich auch ein systemweites Kürzel festlegen, das die Befehlspalette aus jeder App öffnet.

## Was es erkennt

Ein Projekt ist die nächste Git-Wurzel, Workspace-Wurzel oder Manifestdatei oberhalb eines laufenden Prozesses. Eine Konfigurationsdatei ist nicht nötig.

| | |
| --- | --- |
| **Technologien** | Next.js, Nuxt, Astro, Remix, SvelteKit, React, Vue, Svelte, Vite, NestJS, Laravel, Django, FastAPI, Flask, Tauri, Bun, Node.js, Deno, TypeScript, Rust, PHP, Python, Go, Docker |
| **Startbefehle** | `package.json`-Skripte (Bun, pnpm, Yarn, npm), Makefile, justfile, Composer, Cargo, Docker Compose, Python-Skripte (uv, Poetry) |
| **Editoren** | VS Code, Cursor, Zed, WebStorm, IntelliJ IDEA, PhpStorm, PyCharm, RustRover, GoLand |
| **Terminals** | Terminal, iTerm2, Warp, Ghostty, kitty, Alacritty und WezTerm unter macOS, die gängigen unter Linux |

## Datenschutz

- Es gibt kein Konto, keine Telemetrie und keinen LocalDeck-Server. Von sich aus sendet LocalDeck nur Anfragen an Ports, die auf deinem eigenen Rechner bereits offen sind, um zu prüfen, ob sie HTTP sprechen.
- Gibst du einen Port frei, läuft sein Datenverkehr über Cloudflare oder Tailscale. Das geschieht nur, wenn du es startest. Einen öffentlichen Link kann jeder öffnen, der ihn hat.
- Nur solange die Seite Tunnels offen ist, werden deine benannten Tunnel bei Cloudflare abgefragt.
- Ein hinzugefügter Server wird nur kontaktiert, während du ihn ansiehst oder wenn ein Agent fragt. LocalDeck verwendet dein eigenes `ssh` und deine Schlüssel und speichert nur Adresse und Namen des Servers.
- Ein verbundener Agent sieht, was seine Zugriffsstufe erlaubt, und gibt es an seinen eigenen KI-Dienst weiter. Befehlszeilen werden nie mitgesendet.
- Projekte, Einstellungen, Server und Verlauf liegen in einer SQLite-Datei auf deinem Rechner. CPU-, Speicher- und Prozessdaten werden nie auf die Festplatte geschrieben.
- Die Ausgabe eines über LocalDeck gestarteten Projekts liegt bis zu seinem nächsten Start in einer Datei, die nur du lesen kannst. Oberhalb von 5 MB wird sie gekürzt.
- Befehle stammen aus den Dateien deines Projekts und laufen ohne Shell. Ein importiertes Backup kann keinen Befehl hinzufügen.

## Grenzen

- Das System verbirgt einige Details zu Prozessen anderer Benutzer. LocalDeck kennzeichnet sie als eingeschränkten Zugriff und rät nicht.
- Stop bittet jede Komponente, sich zu beenden. Bleibt eine übrig, entscheidest du, ob sie hart beendet wird.
- Aus LocalDeck gestartete Projekte laufen weiter, wenn du die App beendest. Freigaben und Tunnel nicht. Wird LocalDeck hart beendet, können sie offen bleiben; beim nächsten Start erscheinen sie als außerhalb von LocalDeck gestartet.
- Ein Cloudflare Quick Tunnel hat keine zugesicherte Verfügbarkeit, überträgt keine Server-Sent Events und verarbeitet 200 Anfragen gleichzeitig.
- Das Teilen über Tailscale Serve und Funnel wurde noch nicht in einem echten Tailscale-Netz ausprobiert.
- Remotes sind nur Linux-Server und nur zum Ansehen: Dort kann nichts gestartet oder gestoppt werden.
- Unter Linux hängt das Tray-Symbol von der Desktop-Umgebung ab. Ohne Tray beendet das Schließen des Fensters die App.
- LocalDeck ist kein Docker-Manager, kein Server-Panel und kein Terminal. Das einzige Log, das es zeigt, ist das eines selbst gestarteten Tunnels.

## Dokumentation

| Anleitung (Englisch) | Inhalt |
| --- | --- |
| [Entwicklung](../development.md) | Einrichtung, Tests, Projektstruktur und Funktionsweise |
| [Produktvision](../product/01-product-vision.md) | das Problem, die Nutzer und die Grundsätze |
| [Erkennung](../engine/01-discovery-and-classification.md) | wie Projekte, Komponenten und Ports ermittelt werden |
| [Architektur](../architecture/01-system-architecture.md) | was Rust verwaltet und was React anzeigt |
| [Sicherheit und Leistung](../quality/02-security-and-performance.md) | Prozesssicherheit, Regeln für Portprüfungen und Ressourcengrenzen |

## Mitwirkende

LocalDeck wurde von [Ogün Baysal](https://github.com/ogunbaysal/localdeck) begonnen und im Fork von [aliyilmazco](https://github.com/aliyilmazco/localdeck) weiterentwickelt. Dieses Repository ist ein Fork davon und ergänzt die Tunnel.

Das Lesen der Konfiguration und der Ausgabe von `cloudflared` sowie der Aufbau des Menüleisten-Panels sind von [PortKiller](https://github.com/productdevbook/port-killer) übernommen und angepasst.

## Lizenz

[MIT](../../LICENSE). Hinweise zu Arbeiten anderer stehen in [THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md).
