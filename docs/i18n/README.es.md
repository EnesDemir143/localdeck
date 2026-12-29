<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="../images/logo-dark.svg"><img src="../images/logo-light.svg" width="112" alt="LocalDeck"></picture>
</p>

<h1 align="center">LocalDeck</h1>

<p align="center">
  <b>Mira y controla todos los proyectos que se ejecutan en tu equipo.</b><br>
  Una aplicación de escritorio que convierte procesos y puertos sueltos en proyectos.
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
  <b>Español</b> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.pt-BR.md">Português (Brasil)</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ko.md">한국어</a>
</p>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="../images/hero-dark.png"><img src="../images/hero-light.png" width="840" alt="La ventana de LocalDeck: proyectos en marcha y detenidos en la barra lateral, y la página de un proyecto con su CPU, memoria, dirección, puertos y componentes"></picture>
</p>

<p align="center">
  <a href="#funciones">Funciones</a> ·
  <a href="#instalación">Instalación</a> ·
  <a href="#atajos">Atajos</a> ·
  <a href="#qué-reconoce">Qué reconoce</a> ·
  <a href="#privacidad">Privacidad</a> ·
  <a href="#límites">Límites</a> ·
  <a href="#documentación">Documentación</a>
</p>

Inicia un servidor de desarrollo y LocalDeck lo encuentra. Reúne en un solo proyecto los procesos y puertos que van juntos, muestra lo que consumen y recuerda el proyecto cuando se detiene. Puedes abrirlo, iniciarlo, reiniciarlo o detenerlo sin buscar la pestaña correcta del terminal.

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="../images/how-it-works-dark.svg"><img src="../images/how-it-works-light.svg" width="840" alt="Siete procesos sin relación aparente se convierten en un proyecto con componentes web, API y worker, mientras PostgreSQL queda sin asignar"></picture>
</p>

Tu sistema solo conoce PID y sockets. LocalDeck averigua a qué proyecto pertenecen a partir del árbol de procesos, la carpeta de trabajo y los archivos del propio proyecto. Si no hay pruebas, lo dice: un servidor PostgreSQL que usan todos los proyectos queda sin asignar.

<table>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/ports-dark.png"><img src="../images/ports-light.png" width="420" alt="La página Ports muestra cada puerto en escucha con su proyecto, componente y proceso"></picture><br><sub><b>Puertos:</b> mira qué proyecto ocupa el puerto 3000</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/palette-dark.png"><img src="../images/palette-light.png" width="420" alt="La paleta de comandos encuentra un proyecto y todo lo que se puede hacer con él"></picture><br><sub><b>⌘K:</b> encuentra cualquier proyecto, puerto o acción</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/profiles-dark.png"><img src="../images/profiles-light.png" width="420" alt="El menú Restart ofrece el comando principal, dos perfiles de inicio y un puerto libre"></picture><br><sub><b>Perfiles de inicio:</b> reinicia un comando o varios a la vez</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/tray-dark.png"><img src="../images/tray-light.png" width="420" alt="El panel de la barra de menús muestra los proyectos en marcha y los que se pueden iniciar"></picture><br><sub><b>Barra de menús:</b> abre, reinicia o detén sin salir del editor</sub></td>
  </tr>
</table>

<p align="center"><sub>Las imágenes muestran la interfaz real de la aplicación con proyectos inventados. La interfaz está en inglés.</sub></p>

## Funciones

- **Encuentra los proyectos por sí mismo:** no hay nada que configurar. LocalDeck revisa los procesos locales y los puertos en escucha cada dos segundos, más o menos, mientras su ventana está visible, y con menos frecuencia en segundo plano
- **Un componente, no cuatro procesos:** `bun → sh → vite → esbuild` es una sola fila, con su CPU, memoria y puerto
- **Sabe quién usa el puerto 3000:** la página Ports muestra cada puerto TCP en escucha con su proyecto, componente y proceso
- **Iniciar, reiniciar y detener:** desde la página del proyecto, la paleta de comandos o la bandeja. Stop siempre cierra de forma ordenada, y Force Stop es un paso aparte que pregunta antes
- **Perfiles de inicio:** inicia juntos la aplicación web, la API y el worker, o ninguno si uno no se puede lanzar
- **Puertos libres:** si un puerto está ocupado, inicia el proyecto en el siguiente libre
- **Abre lo que necesitas:** la dirección, la carpeta, el editor o el terminal del proyecto, y puedes elegirlos por proyecto o para todos
- **Avisa cuando algo falla:** notificaciones de caídas, conflictos de puertos y componentes perdidos, y un reinicio automático opcional que se rinde tras cinco intentos
- **Recuerda:** proyectos detenidos, fijados, los nombres que les pones y los últimos 500 eventos

## Instalación

Descarga LocalDeck desde la [última versión](https://github.com/aliyilmazco/localdeck/releases/latest).

| Sistema | Archivo | Estado |
| --- | --- | --- |
| macOS | `.dmg` | Compilado y en uso en Apple Silicon. En Intel debería funcionar, pero no se ha probado |
| Linux (X11 o Wayland) | `.deb`, `.rpm`, `.AppImage` (x86-64) | Se abrió en una prueba automática en Ubuntu 22.04, pero aún no se ha usado en un escritorio real |
| Windows | – | No compatible |

macOS bloquea la aplicación la primera vez porque Apple no la ha notarizado. Ábrela una vez y luego elige **Ajustes del Sistema → Privacidad y seguridad → Abrir igualmente**.

Para compilarla tú mismo necesitas [Bun](https://bun.sh) 1.2 o posterior, [Rust](https://rustup.rs) estable y [los paquetes del sistema que pide Tauri](https://v2.tauri.app/start/prerequisites/):

```bash
git clone https://github.com/aliyilmazco/localdeck.git
cd localdeck
bun install
bun run tauri build
```

La aplicación queda en `src-tauri/target/release/bundle/`. La primera compilación tarda unos minutos. Para probar LocalDeck sin empaquetarlo, ejecuta `bun run tauri dev`.

## Atajos

| Acción | macOS | Linux |
| --- | --- | --- |
| Buscar cualquier proyecto, puerto o acción | `⌘K` | `Ctrl+K` |
| Buscar en la barra lateral, o en los puertos si están abiertos | `⌘F` | `Ctrl+F` |
| Abrir uno de los nueve primeros proyectos | `⌘1` – `⌘9` | `Ctrl+1` – `Ctrl+9` |
| Abrir los ajustes | `⌘,` | `Ctrl+,` |

En los ajustes también puedes elegir un atajo para todo el sistema que abre la paleta de comandos desde cualquier aplicación.

## Qué reconoce

Un proyecto es la raíz de Git, la raíz del workspace o el manifiesto más cercano por encima de un proceso en marcha. No hace falta ningún archivo de configuración.

| | |
| --- | --- |
| **Tecnologías** | Next.js, Nuxt, Astro, Remix, SvelteKit, React, Vue, Svelte, Vite, NestJS, Laravel, Django, FastAPI, Flask, Tauri, Bun, Node.js, Deno, TypeScript, Rust, PHP, Python, Go, Docker |
| **Comandos de inicio** | scripts de `package.json` (Bun, pnpm, Yarn, npm), Makefile, justfile, Composer, Cargo, Docker Compose, scripts de Python (uv, Poetry) |
| **Editores** | VS Code, Cursor, Zed, WebStorm, IntelliJ IDEA, PhpStorm, PyCharm, RustRover, GoLand |
| **Terminales** | Terminal, iTerm2, Warp, Ghostty, kitty, Alacritty y WezTerm en macOS, y los más comunes en Linux |

## Privacidad

- No hay cuenta, telemetría ni servidor de LocalDeck. Las únicas peticiones que envía van a puertos que ya están abiertos en tu propio equipo, para ver si hablan HTTP.
- Los proyectos, los ajustes y el historial se guardan en un archivo SQLite en tu equipo. Los datos de CPU, memoria y procesos nunca se escriben en el disco.
- Los comandos salen de los archivos de tu proyecto y se ejecutan sin shell. Una copia de seguridad importada no puede añadir comandos.

## Límites

- El sistema oculta algunos detalles de los procesos de otros usuarios. LocalDeck los marca como acceso limitado y no adivina.
- Stop pide a cada componente que termine. Si alguno sobrevive, tú decides si forzarlo.
- Los proyectos iniciados desde LocalDeck siguen en marcha cuando sales de la aplicación.
- En Linux, el icono de la bandeja depende del entorno de escritorio. Si no hay bandeja, al cerrar la ventana se cierra la aplicación.
- LocalDeck no es un gestor de Docker, un visor de registros ni un terminal.

## Documentación

| Guía (en inglés) | Qué explica |
| --- | --- |
| [Desarrollo](../development.md) | preparación, pruebas, estructura del proyecto y funcionamiento |
| [Visión del producto](../product/01-product-vision.md) | el problema, los usuarios y los principios |
| [Detección](../engine/01-discovery-and-classification.md) | cómo se deducen los proyectos, los componentes y los puertos |
| [Arquitectura](../architecture/01-system-architecture.md) | de qué se encarga Rust y qué muestra React |
| [Seguridad y rendimiento](../quality/02-security-and-performance.md) | seguridad de los procesos, reglas de sondeo y límites de recursos |

## Créditos

LocalDeck lo empezó [Ogün Baysal](https://github.com/ogunbaysal/localdeck). Este repositorio es un fork que lo sigue desarrollando.

## Licencia

[MIT](../../LICENSE)
