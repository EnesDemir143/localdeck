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
  <a href="#updates">Updates</a> ·
  <a href="#tastenkürzel">Tastenkürzel</a> ·
  <a href="#was-es-erkennt">Was es erkennt</a> ·
  <a href="#datenschutz">Datenschutz</a> ·
  <a href="#grenzen">Grenzen</a> ·
  <a href="#dokumentation">Dokumentation</a>
</p>

Starte einen Dev-Server, und LocalDeck findet ihn. Es fasst zusammengehörige Prozesse und Ports zu einem Projekt zusammen, zeigt ihren Verbrauch und merkt sich das Projekt auch nach dem Stoppen. Du kannst es öffnen, starten, neu starten oder stoppen, ohne den richtigen Terminal-Tab zu suchen.

Willst du es jemandem zeigen? Gib einem Port einen Link: privat in deinem Tailscale-Netz, öffentlich über Cloudflare oder auf deiner eigenen Domain hinter Cloudflare Access. Sieh alle offenen Tunnel an einem Ort.

Laufen einige deiner Projekte auf einem Server? Füge ihn über SSH hinzu und wechsle wie zu einem anderen Gerät zu ihm; starte, stoppe und starte neu, was der Server erlaubt, lies seine Logs und teile seine Ports. Und wenn du es erlaubst, kann dein Coding-Agent LocalDeck fragen, was wo läuft, statt zu raten.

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
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/share-dark.png"><img src="../images/share-light.png" width="420" alt="Der Dialog zum Teilen bietet Cloudflare Quick Tunnel, eine Adresse auf deiner eigenen Domain, Tailscale Serve und Tailscale Funnel"></picture><br><sub><b>Teilen:</b> einem Port einen privaten oder öffentlichen Link geben</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/remotes-dark.png"><img src="../images/remotes-light.png" width="420" alt="Die Seite des Projekts Storefront auf einem Server namens studio: Adresse, Dienste, Status, CPU, Speicher und Aktionen zum Neustarten, Stoppen, Teilen und Lesen der Logs"></picture><br><sub><b>Remotes:</b> die Projekte auf deinen Servern, nur einen Klick entfernt</sub></td>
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
- **Gibt einen Port per Link frei:** privat in deinem Tailscale-Netz, öffentlich über Cloudflare oder Tailscale oder auf deiner eigenen Domain hinter Cloudflare Access. Ein Cloudflare-Link lässt sich auch auf eingeladene E-Mail-Adressen beschränken. Jede Freigabe hat eine Adresse, einen QR-Code und ein Log. Eine Freigabe auf diesem Rechner endet mit LocalDeck; auf einem Server bleiben Serve und Funnel, bis du sie stoppst
- **Nutzt deine vorhandenen Tunnel:** findet deine benannten Cloudflare-Tunnel (Named Tunnels), startet und stoppt sie. Auch außerhalb von LocalDeck gestartete Tunnel werden angezeigt, und vor dem Stoppen fragt es nach. Auf einem Server eingerichtete Named Tunnels lassen sich dort starten
- **Arbeitet auch auf deinen Servern:** füge einen Linux-Server aus deiner SSH-Konfiguration hinzu und wechsle oben in der Seitenleiste zu ihm. Du siehst seine Projekte, Container, Ports und Adressen, startest, stoppst und startest neu, was das Konto darf, liest Logs und siehst, was getan wurde. Auf dem Server wird nichts installiert, und LocalDeck verwendet nie `sudo`
- **Aktualisiert sich selbst:** meldet eine neue Version und installiert sie, nachdem du zugestimmt hast. macOS und die AppImage ersetzen sich selbst; eine `.deb` führt zur Release-Seite
- **Steuert Linux-Dienste und Container:** unter Linux listet eine Seite Services Systemd-Dienste sowie Docker- und Podman-Container und startet, stoppt oder startet neu, was dein Konto darf. Unter macOS nicht
- **Antwortet deinem Coding-Agent:** Ein [MCP-Server](#für-coding-agenten) sagt Claude Code und anderen, welches Projekt auf welchem Port läuft – hier und auf deinen Servern. Wenn du es erlaubst, können sie Projekte auch starten, neu starten und stoppen und auf einem Server nur das tun, was du für diesen Server einschaltest
- **Funktioniert aus der Menüleiste:** Unter macOS findet und steuert ein Panel Projekte, Ports und Tunnel, ohne dass du das Fenster öffnest
- **Öffnet das Richtige:** Adresse, Ordner, Editor oder Terminal des Projekts, einstellbar pro Projekt oder für alle
- **Meldet sich, wenn etwas ausfällt:** Benachrichtigungen bei Abstürzen, Portkonflikten und verschwundenen Komponenten, dazu auf Wunsch ein automatischer Neustart, der nach fünf Versuchen aufgibt
- **Merkt sich:** gestoppte und angeheftete Projekte, eigene Namen und die letzten 500 Ereignisse

## Installation

Lade LocalDeck für macOS und Linux aus dem [neuesten Release](https://github.com/EnesDemir143/localdeck/releases/latest) herunter.

| System | Datei | Stand |
| --- | --- | --- |
| macOS (Apple Silicon und Intel) | `.dmg` | Ein universeller Download. Auf Apple Silicon im Einsatz; Intel wurde nicht getestet |
| Linux (x86-64) | `.deb`, `.AppImage` | Beide wurden im Release-Workflow auf Ubuntu 22.04 geöffnet. Andere Distributionen und Wayland wurden nicht getestet |
| Windows | – | Nicht unterstützt |

Die `.deb` ist für Debian und Ubuntu. Die AppImage ist für andere Distributionen und braucht FUSE, oder starte sie mit `--appimage-extract-and-run`.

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

Freigaben nutzen Kommandozeilenprogramme, die du selbst installierst. Beide sind optional. LocalDeck installiert keines von beiden. Fehlt ein Programm oder ist es nicht angemeldet, sagt LocalDeck das; kann es sich anmelden, öffnet es nach einem Klick die eigene Anmeldeseite des Programms in deinem Browser und wartet, bis du fertig bist oder abbrichst.

| Programm | Wofür |
| --- | --- |
| [`cloudflared`](https://developers.cloudflare.com/tunnel/downloads/) | Öffentliche Links ohne Konto (Quick Tunnel), Links für eingeladene E-Mail-Adressen (ab 2026.9.2), deine vorhandenen benannten Tunnel und eine Adresse auf deiner eigenen Domain in deinem Cloudflare-Konto |
| [`tailscale`](https://tailscale.com/download) | Links, die nur dein Tailscale-Netz öffnen kann (Serve), und öffentliche Links (Funnel) |

### Was Remotes brauchen

Ein Linux-Server, den du bereits mit `ssh` und einem Schlüssel ohne Rückfrage erreichst. Wähle oben in der Seitenleiste **Add remote…** und nimm einen Host aus deiner SSH-Konfiguration oder gib `user@host` ein. Wenn `ssh` eine Frage stellen würde, etwa ob du einem neuen Server vertrauen willst, verbinde dich zuerst einmal in einem Terminal.

LocalDeck verbindet sich als dein eigenes Konto, verwendet nie `sudo` und installiert nichts auf dem Server. Was das Konto nicht sehen darf, bleibt verborgen, und was es nicht steuern darf, wird mit dem Grund und, wo es einen gibt, dem Befehl angezeigt, den du dort ausführst. Zur Steuerung dienen die bereits installierten Werkzeuge: systemd mit seinem Journal, Docker oder Podman, Tailscale und `cloudflared`. Um ein Projekt zu starten, braucht es einen Systemd-Benutzerdienst, der nach dem Abmelden bleibt (`loginctl enable-linger <user>`); Tailscale Serve und Funnel brauchen `tailscale set --operator=<user>`. Ein von Hand gestartetes Projekt wird nur angezeigt.

## Updates

LocalDeck fragt einmal täglich bei GitHub nach, ob es eine neuere Version gibt. In **Settings → About** kannst du das abschalten, von Hand prüfen und die aktuelle Version sehen. Wird eine Version angeboten, öffnet ein Eintrag über Settings im Seitenbereich ihre Hinweise; nichts wird heruntergeladen oder installiert, bevor du Update wählst. Der Download wird vor der Installation an der Signatur von LocalDeck geprüft, und die App startet neu, wenn du zustimmst.

Unter macOS und in der AppImage ersetzt LocalDeck sich selbst. Eine `.deb`-Installation und ein Selbstbau werden von der App nicht geändert: Sie zeigt die neue Version und öffnet deren Release-Seite. LocalDeck fragt nie nach einem Administratorkennwort. Behalte die App dort, wo du schreiben darfst; eine App, die sich nicht ersetzen kann, sagt das. Version 0.3.0 hatte keine Aktualisierung, daher wird 0.4.0 einmal von Hand installiert; danach kommen Updates in der App an.

Die macOS-App ist nicht mit einem Apple-Entwicklerzertifikat signiert. Nach einem Update kann macOS erneut nach dem Ordnerzugriff fragen.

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

Auf einem Server bleibt das Ansehen seiner Projekte, Ports, Dienste und Tunnel und die Frage nach einem freien Port unter Lesen. Logs zu lesen, etwas zu starten oder zu stoppen, einen Port hier per SSH zu öffnen oder einen Tunnel laufen zu lassen, braucht **Settings → Agent access** auf Steuern und den passenden Schalter unter **Remote settings → Agent permissions**; alle sind standardmäßig aus: Read logs; Start, stop and restart; SSH port forwarding; Private tunnels; Public exposure. Schaltest du Public exposure ein, wird einmal gefragt.

Ein Agent kann niemals einen Prozess erzwingen, Einstellungen ändern, eigene Befehle ausführen oder auf diesem Rechner einen Tunnel öffnen. Auf einem Server kann er nur tun, was du dort eingeschaltet hast, und nur, was das Konto darf. LocalDeck muss laufen, und nur Programme deines eigenen Benutzerkontos können sich verbinden.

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

- Es gibt kein Konto, keine Telemetrie und keinen LocalDeck-Server. Von sich aus sendet LocalDeck nur Anfragen an Ports, die auf deinem eigenen Rechner bereits offen sind, um zu prüfen, ob sie HTTP sprechen, und fragt — solange die automatische Prüfung an ist — einmal täglich bei GitHub nach einer neueren Version.
- Ein Update wird nur nach deiner Zustimmung von der Release-Seite dieses Repositorys auf GitHub geladen und vor der Installation an der Signatur von LocalDeck geprüft. Eine `.deb` öffnet stattdessen die Release-Seite.
- Gibst du einen Port frei, läuft sein Datenverkehr über Cloudflare oder Tailscale. Das geschieht nur, wenn du es startest. Eine eigene Domain wird ohne Anmeldung geprüft, ob Cloudflare Access sie schützt, und solange sie geteilt wird; bei Cloudflare und Tailscale wird nur nach deinem Klick in deinem Browser angemeldet. Einen öffentlichen Link kann jeder öffnen, der ihn hat.
- Deine benannten Tunnel werden nur bei Cloudflare abgefragt, solange die Seite Tunnels offen ist. Deine eigene Domain wird nur erstellt, wenn du danach fragst.
- Ein hinzugefügter Server wird nur kontaktiert, während du ihn ansiehst oder wenn du oder ein Agent ihn etwas tun lassen. LocalDeck verwendet dein eigenes `ssh` und deine Schlüssel und speichert, was du über den Server und seine Projekte entschieden hast, was es dort getan hat und welche Adressen es veröffentlicht hat – keine Schlüssel oder Passwörter.
- Ein verbundener Agent sieht, was seine Zugriffsstufe erlaubt, und gibt es an seinen eigenen KI-Dienst weiter. Befehlszeilen werden nie mitgesendet. Namen und Logs können trotzdem Geheimnisse enthalten: Bekannte Arten werden entfernt, aber nicht jedes Geheimnis kann gefunden werden.
- Projekte, Einstellungen, Server, deine Entscheidungen zu ihren Projekten, Aktivitäten und Tunnel-Adressen liegen in einer SQLite-Datei auf deinem Rechner. CPU-, Speicher-, Prozess- und Server-Snapshots werden nie auf die Festplatte geschrieben.
- Die Ausgabe eines über LocalDeck gestarteten Projekts liegt bis zu seinem nächsten Start in einer Datei, die nur du lesen kannst. Oberhalb von 5 MB wird sie gekürzt. Logs von Tunneln und Diensten werden begrenzt angezeigt und nicht auf die Festplatte geschrieben.
- Befehle stammen aus den Dateien deines Projekts und laufen ohne Shell. Ein importiertes Backup kann keinen Befehl hinzufügen.

## Grenzen

- Das System verbirgt einige Details zu Prozessen anderer Benutzer. LocalDeck kennzeichnet sie als eingeschränkten Zugriff und rät nicht.
- Stop bittet jede Komponente, sich zu beenden. Bleibt eine übrig, entscheidest du, ob sie hart beendet wird. Auf einem Server ist Force stop ein eigener, separat bestätigter Schritt.
- Aus LocalDeck gestartete Projekte laufen weiter, wenn du die App beendest. Freigaben und Tunnel auf diesem Rechner enden mit ihr, außer dem DNS-Eintrag einer eigenen Domain, der in deinem Cloudflare-Konto bleibt. Auf einem Server bleiben Tailscale Serve und Funnel, bis du sie stoppst; ein Quick Tunnel dort endet mit LocalDeck. Wird LocalDeck hart beendet statt geschlossen, können Freigaben offen bleiben; beim nächsten Start erscheinen sie als außerhalb von LocalDeck gestartet.
- Ein Cloudflare Quick Tunnel hat keine zugesicherte Verfügbarkeit, überträgt keine Server-Sent Events und verarbeitet 200 Anfragen gleichzeitig.
- Das Teilen über Tailscale Serve und Funnel wurde noch nicht in einem echten Tailscale-Netz ausprobiert. Bei einer eigenen Domain prüft LocalDeck Cloudflare Access beim Start und während der Freigabe.
- Auf einem Server kann LocalDeck nur starten, stoppen und neu starten, was es erkennen kann: ein Projekt mit Startbefehl oder Startprofilen, Container und Systemd-Dienste. Ein von Hand gestarteter Prozess wird nur lesend angezeigt. Es verwendet nie `sudo`; Systemdienste nur, wo polkit es diesem Konto bereits ohne Kennwort erlaubt.
- Unter Linux steuert die Seite Services Systemd-Benutzerdienste sowie Docker- und Podman-Container, die dein Konto nutzen darf. Systemdienste nur, wo polkit es bereits ohne Kennwort erlaubt.
- Logs können Geheimnisse enthalten. Bekannte Arten werden aus Projekt-, Dienst- und Tunnel-Logs entfernt, aber das erfasst nicht jedes Geheimnis.
- Unter Linux hängt das Tray-Symbol von der Desktop-Umgebung ab. Ohne Tray beendet das Schließen des Fensters die App.
- LocalDeck ist kein Terminal, kein vollständiger Docker-Manager und kein Server-Verwaltungspanel. Es steuert die Dienste und Container, die es mit den bereits installierten Werkzeugen erkennen kann, und zeigt deren Logs sowie die seiner Tunnel, keine beliebigen Dateien. Eine Remote-Shell gibt es nicht.

## Dokumentation

| Anleitung (Englisch) | Inhalt |
| --- | --- |
| [Entwicklung](../development.md) | Einrichtung, Tests, Projektstruktur und Funktionsweise |
| [Produktvision](../product/01-product-vision.md) | das Problem, die Nutzer und die Grundsätze |
| [Erkennung](../engine/01-discovery-and-classification.md) | wie Projekte, Komponenten und Ports ermittelt werden |
| [Architektur](../architecture/01-system-architecture.md) | was Rust verwaltet und was React anzeigt |
| [Sicherheit und Leistung](../quality/02-security-and-performance.md) | Prozesssicherheit, Regeln für Portprüfungen und Ressourcengrenzen |
| [Tests](../quality/01-testing-and-acceptance.md) | was die Stellvertreter und Tests abdecken |
| [Plattform](../platform/01-macos-linux.md) | Unterschiede zwischen macOS und Linux, Pakete und Updates |

## Mitwirkende

LocalDeck wurde von [Ogün Baysal](https://github.com/ogunbaysal/localdeck) begonnen und im Fork von [aliyilmazco](https://github.com/aliyilmazco/localdeck) weiterentwickelt. Dieses Repository ist ein Fork davon und ergänzt die Tunnel.

Das Lesen der Konfiguration und der Ausgabe von `cloudflared` sowie der Aufbau des Menüleisten-Panels sind von [PortKiller](https://github.com/productdevbook/port-killer) übernommen und angepasst.

## Lizenz

[MIT](../../LICENSE). Hinweise zu Arbeiten anderer stehen in [THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md).
