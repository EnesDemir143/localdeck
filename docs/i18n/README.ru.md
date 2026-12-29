<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="../images/logo-dark.svg"><img src="../images/logo-light.svg" width="112" alt="LocalDeck"></picture>
</p>

<h1 align="center">LocalDeck</h1>

<p align="center">
  <b>Все проекты, запущенные на вашем компьютере, на виду и под контролем.</b><br>
  Настольное приложение, которое собирает разрозненные процессы и порты в проекты.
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
  <b>Русский</b> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ko.md">한국어</a>
</p>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="../images/hero-dark.png"><img src="../images/hero-light.png" width="840" alt="Окно LocalDeck: запущенные и остановленные проекты в боковой панели и страница проекта с CPU, памятью, адресом, портами и компонентами"></picture>
</p>

<p align="center">
  <a href="#возможности">Возможности</a> ·
  <a href="#установка">Установка</a> ·
  <a href="#горячие-клавиши">Горячие клавиши</a> ·
  <a href="#что-он-распознаёт">Что он распознаёт</a> ·
  <a href="#конфиденциальность">Конфиденциальность</a> ·
  <a href="#ограничения">Ограничения</a> ·
  <a href="#документация">Документация</a>
</p>

Запустите сервер разработки, и LocalDeck его найдёт. Он собирает связанные процессы и порты в один проект, показывает, сколько ресурсов они тратят, и помнит проект после остановки. Проект можно открыть, запустить, перезапустить или остановить, не разыскивая нужную вкладку терминала.

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="../images/how-it-works-dark.svg"><img src="../images/how-it-works-light.svg" width="840" alt="Семь отдельных процессов превращаются в один проект с компонентами Web, API и Worker, а PostgreSQL остаётся без владельца"></picture>
</p>

Система знает только PID и сокеты. LocalDeck определяет, к какому проекту они относятся, по дереву процессов, рабочей папке и файлам самого проекта. Если доказательств нет, он так и говорит: сервер PostgreSQL, которым пользуются все проекты, остаётся без владельца.

<table>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/ports-dark.png"><img src="../images/ports-light.png" width="420" alt="Страница Ports показывает каждый прослушиваемый порт с проектом, компонентом и процессом"></picture><br><sub><b>Порты:</b> какой проект занимает порт 3000</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/palette-dark.png"><img src="../images/palette-light.png" width="420" alt="Палитра команд находит проект и всё, что с ним можно сделать"></picture><br><sub><b>⌘K:</b> поиск любого проекта, порта или действия</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/profiles-dark.png"><img src="../images/profiles-light.png" width="420" alt="В меню Restart есть основная команда, два профиля запуска и свободный порт"></picture><br><sub><b>Профили запуска:</b> перезапуск одной команды или сразу нескольких</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/tray-dark.png"><img src="../images/tray-light.png" width="420" alt="Панель в строке меню показывает запущенные проекты и те, что можно запустить"></picture><br><sub><b>Строка меню:</b> открыть, перезапустить или остановить, не выходя из редактора</sub></td>
  </tr>
</table>

<p align="center"><sub>На изображениях настоящий интерфейс приложения с вымышленными проектами. Интерфейс на английском языке.</sub></p>

## Возможности

- **Сам находит проекты:** настраивать ничего не нужно. LocalDeck проверяет локальные процессы и прослушиваемые порты примерно каждые две секунды, пока окно на виду, и реже в фоне
- **Один компонент вместо четырёх процессов:** `bun → sh → vite → esbuild` занимает одну строку с CPU, памятью и портом
- **Знает, кто занял порт 3000:** страница Ports показывает каждый прослушиваемый TCP-порт с проектом, компонентом и процессом
- **Запуск, перезапуск и остановка:** со страницы проекта, из палитры команд или из трея. Stop всегда завершает процессы корректно, а Force Stop вынесен в отдельный шаг и сначала спрашивает
- **Профили запуска:** веб-приложение, API и worker запускаются вместе, а если один запустить не удалось, не остаётся работать ни один
- **Свободные порты:** если порт занят, проект можно запустить на ближайшем свободном
- **Открывает то, что нужно:** адрес, папку, редактор или терминал проекта, с выбором для каждого проекта или для всех сразу
- **Сообщает о сбоях:** уведомления о падениях, конфликтах портов и пропавших компонентах, а также необязательный автоматический перезапуск, который сдаётся после пяти попыток
- **Помнит:** остановленные и закреплённые проекты, ваши названия и последние 500 событий

## Установка

Скачайте LocalDeck на странице [последнего выпуска](https://github.com/aliyilmazco/localdeck/releases/latest).

| Система | Файл | Состояние |
| --- | --- | --- |
| macOS | `.dmg` | Собрано и используется на Apple Silicon. На Intel должно работать, но не проверялось |
| Linux (X11 или Wayland) | `.deb`, `.rpm`, `.AppImage` (x86-64) | Открывался в автоматическом тесте на Ubuntu 22.04, но на настоящем рабочем столе ещё не использовался |
| Windows | – | Не поддерживается |

При первом запуске macOS блокирует приложение, потому что оно не нотаризовано Apple. Откройте его один раз, затем выберите **Системные настройки → Конфиденциальность и безопасность → Всё равно открыть**.

Чтобы собрать его самостоятельно, понадобятся [Bun](https://bun.sh) 1.2 или новее, стабильный [Rust](https://rustup.rs) и [системные пакеты, которые требует Tauri](https://v2.tauri.app/start/prerequisites/):

```bash
git clone https://github.com/aliyilmazco/localdeck.git
cd localdeck
bun install
bun run tauri build
```

Приложение появится в `src-tauri/target/release/bundle/`. Первая сборка занимает несколько минут. Чтобы попробовать LocalDeck без упаковки, выполните `bun run tauri dev`.

## Горячие клавиши

| Действие | macOS | Linux |
| --- | --- | --- |
| Найти проект, порт или действие | `⌘K` | `Ctrl+K` |
| Искать в боковой панели или в портах, если они открыты | `⌘F` | `Ctrl+F` |
| Открыть один из первых девяти проектов | `⌘1` – `⌘9` | `Ctrl+1` – `Ctrl+9` |
| Открыть настройки | `⌘,` | `Ctrl+,` |

В настройках можно также выбрать общесистемное сочетание клавиш, которое открывает палитру команд из любого приложения.

## Что он распознаёт

Проект — это ближайший корень Git, корень workspace или манифест выше запущенного процесса. Файл конфигурации не нужен.

| | |
| --- | --- |
| **Технологии** | Next.js, Nuxt, Astro, Remix, SvelteKit, React, Vue, Svelte, Vite, NestJS, Laravel, Django, FastAPI, Flask, Tauri, Bun, Node.js, Deno, TypeScript, Rust, PHP, Python, Go, Docker |
| **Команды запуска** | скрипты `package.json` (Bun, pnpm, Yarn, npm), Makefile, justfile, Composer, Cargo, Docker Compose, скрипты Python (uv, Poetry) |
| **Редакторы** | VS Code, Cursor, Zed, WebStorm, IntelliJ IDEA, PhpStorm, PyCharm, RustRover, GoLand |
| **Терминалы** | Terminal, iTerm2, Warp, Ghostty, kitty, Alacritty и WezTerm на macOS, а также распространённые терминалы Linux |

## Конфиденциальность

- Нет ни учётной записи, ни телеметрии, ни сервера LocalDeck. Запросы отправляются только на порты, которые уже открыты на вашем компьютере, чтобы понять, отвечают ли они по HTTP.
- Проекты, настройки и история хранятся в файле SQLite на вашем компьютере. Данные о CPU, памяти и процессах никогда не записываются на диск.
- Команды берутся из файлов вашего проекта и запускаются без оболочки. Импортированная резервная копия не может добавить команду.

## Ограничения

- Система скрывает часть сведений о процессах других пользователей. LocalDeck помечает их как ограниченный доступ и не строит догадок.
- Stop просит каждый компонент завершиться. Если какой-то остался, решение о принудительном завершении за вами.
- Проекты, запущенные из LocalDeck, продолжают работать после выхода из приложения.
- В Linux значок в трее зависит от среды рабочего стола. Если его нет, закрытие окна завершает приложение.
- LocalDeck не управляет Docker, не показывает журналы и не заменяет терминал.

## Документация

| Руководство (на английском) | О чём оно |
| --- | --- |
| [Разработка](../development.md) | подготовка, тесты, структура проекта и устройство |
| [Видение продукта](../product/01-product-vision.md) | проблема, пользователи и принципы |
| [Обнаружение](../engine/01-discovery-and-classification.md) | как определяются проекты, компоненты и порты |
| [Архитектура](../architecture/01-system-architecture.md) | за что отвечает Rust и что показывает React |
| [Безопасность и производительность](../quality/02-security-and-performance.md) | безопасность процессов, правила проверки портов и пределы ресурсов |

## Авторы

LocalDeck начал [Ogün Baysal](https://github.com/ogunbaysal/localdeck). Этот репозиторий — форк, в котором разработка продолжается.

## Лицензия

[MIT](../../LICENSE)
