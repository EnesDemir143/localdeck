<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="../images/logo-dark.svg"><img src="../images/logo-light.svg" width="112" alt="LocalDeck"></picture>
</p>

<h1 align="center">LocalDeck</h1>

<p align="center">
  <b>Voyez et contrôlez tous les projets qui tournent sur votre machine.</b><br>
  Une application de bureau qui transforme des processus et des ports épars en projets.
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
  <b>Français</b> ·
  <a href="README.pt-BR.md">Português (Brasil)</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ko.md">한국어</a>
</p>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="../images/hero-dark.png"><img src="../images/hero-light.png" width="840" alt="La fenêtre de LocalDeck : projets actifs et arrêtés dans la barre latérale, et la page d'un projet avec son CPU, sa mémoire, son adresse, ses ports et ses composants"></picture>
</p>

<p align="center">
  <a href="#fonctionnalités">Fonctionnalités</a> ·
  <a href="#installation">Installation</a> ·
  <a href="#raccourcis">Raccourcis</a> ·
  <a href="#ce-quil-reconnaît">Ce qu'il reconnaît</a> ·
  <a href="#confidentialité">Confidentialité</a> ·
  <a href="#limites">Limites</a> ·
  <a href="#documentation">Documentation</a>
</p>

Démarrez un serveur de développement et LocalDeck le trouve. Il regroupe dans un même projet les processus et les ports qui vont ensemble, montre ce qu'ils consomment et garde le projet en mémoire après son arrêt. Vous pouvez l'ouvrir, le démarrer, le redémarrer ou l'arrêter sans chercher le bon onglet de terminal.

Besoin de le montrer à quelqu'un ? Donnez à un port un lien, privé sur votre réseau Tailscale ou public via Cloudflare, et voyez tous les tunnels ouverts au même endroit.

Certains de vos projets tournent sur un serveur ? Ajoutez-le via SSH et basculez dessus comme vers un autre appareil. Et si vous l'autorisez, votre agent de code peut demander à LocalDeck ce qui tourne où au lieu de deviner.

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="../images/how-it-works-dark.svg"><img src="../images/how-it-works-light.svg" width="840" alt="Sept processus sans lien apparent deviennent un projet avec un composant web, une API et un worker, tandis que PostgreSQL reste non attribué"></picture>
</p>

Votre système ne connaît que des PID et des sockets. LocalDeck détermine à quel projet ils appartiennent à partir de l'arbre des processus, du dossier de travail et des fichiers du projet. Sans preuve, il le dit : un serveur PostgreSQL utilisé par tous les projets reste non attribué.

<table>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/ports-dark.png"><img src="../images/ports-light.png" width="420" alt="La page Ports liste chaque port en écoute avec son projet, son composant et son processus"></picture><br><sub><b>Ports :</b> voir quel projet occupe le port 3000</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/palette-dark.png"><img src="../images/palette-light.png" width="420" alt="La palette de commandes trouve un projet et tout ce que l'on peut en faire"></picture><br><sub><b>⌘K :</b> trouver un projet, un port ou une action</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/profiles-dark.png"><img src="../images/profiles-light.png" width="420" alt="Le menu Restart propose la commande principale, deux profils de lancement et un port libre"></picture><br><sub><b>Profils de lancement :</b> redémarrer une commande ou plusieurs ensemble</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/tray-dark.png"><img src="../images/tray-light.png" width="420" alt="Le panneau de la barre des menus cherche dans les projets lancés, les ports et les tunnels"></picture><br><sub><b>Barre des menus :</b> ouvrir, redémarrer ou arrêter sans quitter l'éditeur</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/tunnels-dark.png"><img src="../images/tunnels-light.png" width="420" alt="La page Tunnels liste chaque tunnel avec son adresse, qui peut l'ouvrir, son code QR et son journal"></picture><br><sub><b>Tunnels :</b> chaque adresse et qui peut l'ouvrir</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/share-dark.png"><img src="../images/share-light.png" width="420" alt="La fenêtre de partage propose Cloudflare Quick Tunnel, Tailscale Serve et Tailscale Funnel"></picture><br><sub><b>Partager :</b> donner à un port un lien privé ou public</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/remotes-dark.png"><img src="../images/remotes-light.png" width="420" alt="Le sélecteur d'appareil au-dessus de la barre latérale liste ce Mac et deux serveurs. À côté, un projet sur un serveur avec son adresse, ses conteneurs et ses processus"></picture><br><sub><b>Remotes :</b> les projets sur vos serveurs, à portée de clic</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/agents-dark.png"><img src="../images/agents-light.png" width="420" alt="Les réglages d'accès de l'agent : désactivé, lecture ou contrôle, et la commande qui connecte Claude Code"></picture><br><sub><b>Accès de l'agent :</b> décidez ce que les agents de code peuvent faire</sub></td>
  </tr>
</table>

<p align="center"><sub>Les images montrent la vraie interface de l'application avec des projets inventés. L'interface est en anglais.</sub></p>

## Fonctionnalités

- **Trouve les projets tout seul :** il n'y a rien à configurer. LocalDeck examine les processus locaux et les ports en écoute toutes les deux secondes environ quand sa fenêtre est visible, et moins souvent en arrière-plan
- **Un composant, pas quatre processus :** `bun → sh → vite → esbuild` tient sur une ligne, avec son CPU, sa mémoire et son port
- **Sait qui occupe le port 3000 :** la page Ports liste chaque port TCP en écoute avec son projet, son composant et son processus
- **Démarrer, redémarrer, arrêter :** depuis la page du projet, la palette de commandes ou l'icône de la barre. Stop ferme toujours proprement, et Force Stop est une étape à part qui demande confirmation
- **Profils de lancement :** démarre ensemble l'application web, l'API et le worker, ou aucun si l'un d'eux ne peut pas être lancé
- **Ports libres :** si un port est pris, démarre le projet sur le prochain port libre
- **Partage un port avec un lien :** privé sur votre réseau Tailscale, ou public via Cloudflare ou Tailscale. Un lien Cloudflare peut aussi être réservé aux adresses e-mail invitées. Chaque partage a son adresse, un QR code et un journal, et prend fin quand vous quittez LocalDeck
- **Utilise les tunnels que vous avez déjà :** trouve vos tunnels nommés Cloudflare (named tunnels), les démarre et les arrête. Les tunnels démarrés hors de LocalDeck sont aussi listés, et il demande confirmation avant d'en arrêter un
- **Montre aussi vos serveurs :** ajoutez un serveur Linux depuis votre configuration SSH et basculez dessus en haut de la barre latérale. Vous voyez ses projets, conteneurs, ports et adresses Tailscale, ainsi que les adresses qui ne mènent nulle part. Rien n'y est installé ni modifié
- **Répond à votre agent de code :** un [serveur MCP](#pour-les-agents-de-code) indique à Claude Code et aux autres quel projet utilise quel port, ici et sur vos serveurs. Si vous l'autorisez, ils peuvent aussi démarrer, redémarrer et arrêter des projets
- **S'utilise depuis la barre des menus :** sur macOS, un panneau trouve les projets, les ports et les tunnels et agit dessus sans ouvrir la fenêtre
- **Ouvre ce qu'il faut :** l'adresse, le dossier, l'éditeur ou le terminal du projet, au choix par projet ou pour tous
- **Prévient en cas de problème :** notifications pour les plantages, les conflits de ports et les composants disparus, et un redémarrage automatique facultatif qui abandonne après cinq essais
- **Se souvient :** des projets arrêtés, des épingles, des noms que vous donnez et des 500 derniers événements

## Installation

Téléchargez LocalDeck pour macOS depuis la [dernière version](https://github.com/EnesDemir143/localdeck/releases/latest).

| Système | Fichier | État |
| --- | --- | --- |
| macOS | `.dmg` | Compilé et utilisé sur Apple Silicon. Intel devrait fonctionner, mais n'a pas été essayé |
| Linux (X11 ou Wayland) | – | À compiler depuis les sources avec les étapes ci-dessous. Pas encore utilisé sur un vrai bureau |
| Windows | – | Non pris en charge |

Ce fork ne publie des paquets que pour macOS. Les [paquets d'aliyilmazco/localdeck](https://github.com/aliyilmazco/localdeck/releases) existent aussi pour Linux, mais sans les tunnels.

macOS bloque l'application la première fois, car elle n'est pas notariée par Apple. Ouvrez-la une fois, puis choisissez **Réglages Système → Confidentialité et sécurité → Ouvrir quand même**.

Pour la compiler vous-même, il faut [Bun](https://bun.sh) 1.2 ou plus récent, [Rust](https://rustup.rs) stable et [les paquets système demandés par Tauri](https://v2.tauri.app/start/prerequisites/) :

```bash
git clone https://github.com/EnesDemir143/localdeck.git
cd localdeck
bun install
bun run tauri build
```

L'application se trouve dans `src-tauri/target/release/bundle/`. La première compilation prend quelques minutes. Pour essayer LocalDeck sans l'empaqueter, lancez `bun run tauri dev`.

### Ce qu'il faut pour partager

Le partage passe par des outils en ligne de commande que vous installez vous-même. Les deux sont facultatifs. LocalDeck n'installe rien et ne se connecte à aucun compte. Si un outil manque ou n'est pas connecté, il le dit.

| Outil | À quoi il sert |
| --- | --- |
| [`cloudflared`](https://developers.cloudflare.com/tunnel/downloads/) | Liens publics sans compte (Quick Tunnel), liens réservés aux adresses e-mail invitées (2026.9.2 ou plus récent) et vos tunnels nommés existants |
| [`tailscale`](https://tailscale.com/download) | Liens que seul votre réseau Tailscale peut ouvrir (Serve) et liens publics (Funnel) |

### Ce dont les remotes ont besoin

Un serveur que vous pouvez déjà joindre avec `ssh` et une clé, sous Linux. Choisissez **Add remote…** dans le menu en haut de la barre latérale, puis sélectionnez un hôte dans votre configuration SSH ou saisissez `user@host`. Si `ssh` pose une question, par exemple pour approuver un nouveau serveur, connectez-vous d'abord une fois dans un terminal.

LocalDeck lit le serveur pendant que vous le consultez, avec l'utilisateur auquel vous vous connectez. Ce que cet utilisateur ne peut pas voir, comme les processus des autres, reste masqué. Les conteneurs sont trouvés via Docker ou Podman, et les adresses via Tailscale Serve et Funnel.

## Pour les agents de code

LocalDeck intègre un serveur [MCP](https://modelcontextprotocol.io). Il reste désactivé jusqu'à ce que vous l'activiez dans **Settings → Agent access**, où vous trouverez aussi la commande pour votre agent. Pour Claude Code sur macOS :

```bash
claude mcp add localdeck -- /Applications/LocalDeck.app/Contents/MacOS/localdeck mcp
```

| Accès | Ce qu'un agent peut faire |
| --- | --- |
| Désactivé | Rien |
| Lecture | Voir les projets, ports, tunnels et remotes, trouver un port libre et lire la sortie des projets démarrés depuis LocalDeck |
| Contrôle | Démarrer, redémarrer et arrêter aussi les projets sur cette machine |

Un agent ne peut jamais forcer l'arrêt d'un processus, ouvrir un tunnel, modifier les réglages, exécuter sa propre commande ni rien changer sur un serveur. LocalDeck doit être ouvert, et seuls les programmes de votre propre compte utilisateur peuvent se connecter.

## Raccourcis

| Action | macOS | Linux |
| --- | --- | --- |
| Trouver un projet, un port ou une action | `⌘K` | `Ctrl+K` |
| Chercher dans la barre latérale, ou dans les ports s'ils sont ouverts | `⌘F` | `Ctrl+F` |
| Ouvrir l'un des neuf premiers projets | `⌘1` – `⌘9` | `Ctrl+1` – `Ctrl+9` |
| Ouvrir les réglages | `⌘,` | `Ctrl+,` |

Les réglages permettent aussi de choisir un raccourci global qui ouvre la palette de commandes depuis n'importe quelle application.

## Ce qu'il reconnaît

Un projet est la racine Git, la racine de workspace ou le manifeste le plus proche au-dessus d'un processus actif. Aucun fichier de configuration n'est nécessaire.

| | |
| --- | --- |
| **Technologies** | Next.js, Nuxt, Astro, Remix, SvelteKit, React, Vue, Svelte, Vite, NestJS, Laravel, Django, FastAPI, Flask, Tauri, Bun, Node.js, Deno, TypeScript, Rust, PHP, Python, Go, Docker |
| **Commandes de démarrage** | scripts `package.json` (Bun, pnpm, Yarn, npm), Makefile, justfile, Composer, Cargo, Docker Compose, scripts Python (uv, Poetry) |
| **Éditeurs** | VS Code, Cursor, Zed, WebStorm, IntelliJ IDEA, PhpStorm, PyCharm, RustRover, GoLand |
| **Terminaux** | Terminal, iTerm2, Warp, Ghostty, kitty, Alacritty et WezTerm sur macOS, et les plus courants sous Linux |

## Confidentialité

- Il n'y a ni compte, ni télémétrie, ni serveur LocalDeck. De lui-même, LocalDeck n'envoie de requêtes qu'à des ports déjà ouverts sur votre propre machine, pour voir s'ils parlent HTTP.
- Quand vous partagez un port, son trafic passe par Cloudflare ou Tailscale. Cela n'arrive que si vous le lancez. Toute personne qui a un lien public peut l'ouvrir.
- Vos tunnels nommés ne sont recherchés chez Cloudflare que lorsque la page Tunnels est ouverte.
- Un serveur ajouté n'est contacté que lorsque vous le consultez ou qu'un agent le demande. LocalDeck utilise votre propre `ssh` et vos clés, et ne conserve que l'adresse et le nom du serveur.
- Un agent auquel vous vous connectez voit ce que son niveau d'accès autorise et le transmet à son propre service d'IA. Les lignes de commande ne sont jamais incluses.
- Les projets, les réglages, les serveurs et l'historique sont conservés dans un fichier SQLite sur votre ordinateur. Les données de CPU, de mémoire et de processus ne sont jamais écrites sur le disque.
- La sortie d'un projet démarré depuis LocalDeck est conservée dans un fichier que vous seul pouvez lire, jusqu'à son prochain démarrage. Au-delà de 5 Mo, elle est tronquée.
- Les commandes viennent des fichiers de votre projet et s'exécutent sans shell. Une sauvegarde importée ne peut pas ajouter de commande.

## Limites

- Le système masque certains détails des processus des autres utilisateurs. LocalDeck les signale comme accès limité et ne devine pas.
- Stop demande à chaque composant de se fermer. Si l'un d'eux résiste, c'est à vous de décider de le forcer.
- Les projets démarrés depuis LocalDeck continuent de tourner quand vous quittez l'application. Les partages et les tunnels, non. Si LocalDeck est arrêté de force, ils peuvent rester ouverts ; au lancement suivant, ils sont listés comme démarrés hors de LocalDeck.
- Un Quick Tunnel Cloudflare n'offre aucune garantie de disponibilité, ne transmet pas les server-sent events et accepte 200 requêtes à la fois.
- Le partage via Tailscale Serve et Funnel n'a pas encore été essayé sur un vrai réseau Tailscale.
- Les remotes sont des serveurs Linux uniquement, et seulement pour consultation : rien ne peut y être démarré ou arrêté.
- Sous Linux, l'icône de la zone de notification dépend de l'environnement de bureau. Sans elle, fermer la fenêtre quitte l'application.
- LocalDeck n'est ni un gestionnaire Docker, ni un panneau serveur, ni un terminal. Le seul journal qu'il affiche est celui d'un tunnel qu'il a démarré.

## Documentation

| Guide (en anglais) | Contenu |
| --- | --- |
| [Développement](../development.md) | mise en place, tests, organisation du projet et fonctionnement |
| [Vision du produit](../product/01-product-vision.md) | le problème, les utilisateurs et les principes |
| [Détection](../engine/01-discovery-and-classification.md) | comment les projets, les composants et les ports sont identifiés |
| [Architecture](../architecture/01-system-architecture.md) | ce que gère Rust et ce qu'affiche React |
| [Sécurité et performances](../quality/02-security-and-performance.md) | sécurité des processus, règles de sondage et limites de ressources |

## Crédits

LocalDeck a été lancé par [Ogün Baysal](https://github.com/ogunbaysal/localdeck), puis développé dans le fork d'[aliyilmazco](https://github.com/aliyilmazco/localdeck). Ce dépôt est un fork de ce dernier et y ajoute les tunnels.

La lecture de la configuration et de la sortie de `cloudflared`, ainsi que la disposition du panneau de la barre des menus, sont adaptées de [PortKiller](https://github.com/productdevbook/port-killer).

## Licence

[MIT](../../LICENSE). Les mentions relatives au travail de tiers se trouvent dans [THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md).
