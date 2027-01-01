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
  <a href="#mises-à-jour">Mises à jour</a> ·
  <a href="#raccourcis">Raccourcis</a> ·
  <a href="#ce-quil-reconnaît">Ce qu'il reconnaît</a> ·
  <a href="#confidentialité">Confidentialité</a> ·
  <a href="#limites">Limites</a> ·
  <a href="#documentation">Documentation</a>
</p>

Démarrez un serveur de développement et LocalDeck le trouve. Il regroupe dans un même projet les processus et les ports qui vont ensemble, montre ce qu'ils consomment et garde le projet en mémoire après son arrêt. Vous pouvez l'ouvrir, le démarrer, le redémarrer ou l'arrêter sans chercher le bon onglet de terminal.

Besoin de le montrer à quelqu'un ? Donnez à un port un lien : privé sur votre réseau Tailscale, public via Cloudflare ou sur votre propre domaine derrière Cloudflare Access. Voyez tous les tunnels ouverts au même endroit.

Certains de vos projets tournent sur un serveur ? Ajoutez-le via SSH et basculez dessus comme vers un autre appareil ; démarrez, arrêtez et redémarrez ce que le serveur permet, lisez ses journaux et partagez ses ports. Et si vous l'autorisez, votre agent de code peut demander à LocalDeck ce qui tourne où au lieu de deviner.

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
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/share-dark.png"><img src="../images/share-light.png" width="420" alt="La fenêtre de partage propose Cloudflare Quick Tunnel, une adresse sur votre propre domaine, Tailscale Serve et Tailscale Funnel"></picture><br><sub><b>Partager :</b> donner à un port un lien privé ou public</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/remotes-dark.png"><img src="../images/remotes-light.png" width="420" alt="La page du projet Storefront sur un serveur nommé studio : son adresse, ses services, son état, son CPU, sa mémoire et les actions pour redémarrer, arrêter, partager et lire les journaux"></picture><br><sub><b>Remotes :</b> les projets sur vos serveurs, à portée de clic</sub></td>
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
- **Partage un port avec un lien :** privé sur votre réseau Tailscale, public via Cloudflare ou Tailscale, ou sur votre propre domaine derrière Cloudflare Access. Un lien Cloudflare peut aussi être réservé aux adresses e-mail invitées. Chaque partage a son adresse, un QR code et un journal. Un partage sur cette machine prend fin quand vous quittez LocalDeck ; sur un serveur, Serve et Funnel restent jusqu'à ce que vous les arrêtiez
- **Utilise les tunnels que vous avez déjà :** trouve vos tunnels nommés Cloudflare (named tunnels), les démarre et les arrête. Les tunnels démarrés hors de LocalDeck sont aussi listés, et il demande confirmation avant d'en arrêter un. Les tunnels nommés configurés sur un serveur peuvent y être lancés
- **Fonctionne aussi sur vos serveurs :** ajoutez un serveur Linux depuis votre configuration SSH et basculez dessus en haut de la barre latérale. Vous voyez ses projets, conteneurs, ports et adresses, démarrez, arrêtez et redémarrez ce que le compte permet, lisez les journaux et voyez ce qui a été fait. Rien n'est installé sur le serveur, et LocalDeck n'utilise jamais `sudo`
- **Se met à jour toute seule :** signale une nouvelle version et l'installe quand vous acceptez. macOS et l'AppImage se remplacent eux-mêmes ; un `.deb` mène à la page de la version
- **Contrôle les services et conteneurs Linux :** sous Linux, une page Services liste les services systemd et les conteneurs Docker et Podman, et démarre, arrête ou redémarre ce que votre compte permet. Pas sous macOS
- **Répond à votre agent de code :** un [serveur MCP](#pour-les-agents-de-code) indique à Claude Code et aux autres quel projet utilise quel port, ici et sur vos serveurs. Si vous l'autorisez, ils peuvent aussi démarrer, redémarrer et arrêter des projets et, sur un serveur, faire seulement ce que vous activez pour ce serveur
- **S'utilise depuis la barre des menus :** sur macOS, un panneau trouve les projets, les ports et les tunnels et agit dessus sans ouvrir la fenêtre
- **Ouvre ce qu'il faut :** l'adresse, le dossier, l'éditeur ou le terminal du projet, au choix par projet ou pour tous
- **Prévient en cas de problème :** notifications pour les plantages, les conflits de ports et les composants disparus, et un redémarrage automatique facultatif qui abandonne après cinq essais
- **Se souvient :** des projets arrêtés, des épingles, des noms que vous donnez et des 500 derniers événements

## Installation

Téléchargez LocalDeck pour macOS et Linux depuis la [dernière version](https://github.com/EnesDemir143/localdeck/releases/latest).

| Système | Fichier | État |
| --- | --- | --- |
| macOS (Apple Silicon et Intel) | `.dmg` | Un téléchargement universel. Utilisé sur Apple Silicon ; Intel n'a pas été essayé |
| Linux (x86-64) | `.deb`, `.AppImage` | Les deux ont été ouverts dans le workflow de publication sous Ubuntu 22.04. Les autres distributions et Wayland n'ont pas été essayés |
| Windows | – | Non pris en charge |

Le `.deb` est pour Debian et Ubuntu. L'AppImage est pour les autres distributions et nécessite FUSE, ou lancez-la avec `--appimage-extract-and-run`.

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

Le partage passe par des outils en ligne de commande que vous installez vous-même. Les deux sont facultatifs. LocalDeck n'installe ni l'un ni l'autre. Si un outil manque ou n'est pas connecté, il le dit ; quand il peut se connecter, il ouvre sa propre page de connexion dans votre navigateur après un clic et attend que vous ayez terminé ou annulé.

| Outil | À quoi il sert |
| --- | --- |
| [`cloudflared`](https://developers.cloudflare.com/tunnel/downloads/) | Liens publics sans compte (Quick Tunnel), liens réservés aux adresses e-mail invitées (2026.9.2 ou plus récent), vos tunnels nommés existants et une adresse sur votre propre domaine dans votre compte Cloudflare |
| [`tailscale`](https://tailscale.com/download) | Liens que seul votre réseau Tailscale peut ouvrir (Serve) et liens publics (Funnel) |

### Ce dont les remotes ont besoin

Un serveur Linux que vous pouvez déjà joindre avec `ssh` et une clé sans mot de passe. Choisissez **Add remote…** en haut de la barre latérale, puis sélectionnez un hôte dans votre configuration SSH ou saisissez `user@host`. Si `ssh` pose une question, par exemple pour approuver un nouveau serveur, connectez-vous d'abord une fois dans un terminal.

LocalDeck se connecte avec votre propre compte, n'utilise jamais `sudo` et n'installe rien sur le serveur. Ce que le compte ne peut pas voir reste masqué, et ce qu'il ne peut pas contrôler est affiché avec la raison et, quand il y en a une, la commande à lancer là-bas. Le contrôle utilise les outils déjà installés : systemd et son journal, Docker ou Podman, Tailscale et `cloudflared`. Démarrer un projet demande un gestionnaire de services utilisateur systemd qui reste après la déconnexion (`loginctl enable-linger <user>`) ; Tailscale Serve et Funnel demandent `tailscale set --operator=<user>`. Un projet démarré à la main n'est qu'affiché.

## Mises à jour

LocalDeck demande à GitHub une fois par jour s'il existe une version plus récente. Vous pouvez désactiver cette vérification, la lancer à la main et voir la version actuelle dans **Settings → About**. Quand une version est proposée, un élément au-dessus de Settings ouvre ses notes ; rien n'est téléchargé ni installé avant que vous choisissiez Update. Le téléchargement est vérifié avec la signature de LocalDeck avant l'installation, et l'application redémarre quand vous acceptez.

Sous macOS et dans l'AppImage, LocalDeck se remplace lui-même. Une installation `.deb` et une compilation depuis les sources ne sont pas modifiées par l'application : elles affichent la nouvelle version et ouvrent sa page de publication. LocalDeck ne demande jamais de mot de passe administrateur. Gardez l'application dans un dossier où vous pouvez écrire ; si elle ne peut pas se remplacer, elle le dit. La version 0.3.0 n'avait pas de mise à jour, donc 0.4.0 s'installe une fois à la main ; ensuite, les mises à jour arrivent dans l'application.

L'application macOS n'est pas signée avec un certificat de développeur Apple. Après une mise à jour, macOS peut redemander l'accès aux dossiers.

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

Sur un serveur, voir ses projets, ports, services et tunnels, et demander un port libre reste dans Lecture. Lire les journaux, démarrer ou arrêter quoi que ce soit, ouvrir un port ici via SSH ou lancer un tunnel demande **Settings → Agent access** sur Contrôle et l'interrupteur correspondant sous **Remote settings → Agent permissions**, tous désactivés par défaut : Read logs ; Start, stop and restart ; SSH port forwarding ; Private tunnels ; Public exposure. Activer Public exposure demande une fois.

Un agent ne peut jamais forcer l'arrêt d'un processus, modifier les réglages, exécuter sa propre commande ni ouvrir un tunnel sur cette machine. Sur un serveur, il ne peut faire que ce que vous y avez activé, et seulement ce que le compte permet. LocalDeck doit être ouvert, et seuls les programmes de votre propre compte utilisateur peuvent se connecter.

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

- Il n'y a ni compte, ni télémétrie, ni serveur LocalDeck. De lui-même, LocalDeck n'envoie de requêtes qu'à des ports déjà ouverts sur votre propre machine, pour voir s'ils parlent HTTP, et — tant que les vérifications automatiques sont activées — demande à GitHub une fois par jour s'il existe une version plus récente.
- Une mise à jour n'est téléchargée qu'après votre accord, depuis la page de publication de ce dépôt sur GitHub, et vérifiée avec la signature de LocalDeck avant d'être installée. Un `.deb` ouvre la page de la version à la place.
- Quand vous partagez un port, son trafic passe par Cloudflare ou Tailscale. Cela n'arrive que si vous le lancez. Un domaine personnel est vérifié sans connexion, pour voir si Cloudflare Access le protège, et pendant qu'il est partagé ; Cloudflare et Tailscale ne sont connectés qu'après votre clic, dans votre navigateur. Toute personne qui a un lien public peut l'ouvrir.
- Vos tunnels nommés ne sont recherchés chez Cloudflare que lorsque la page Tunnels est ouverte. Votre domaine personnel n'est créé que lorsque vous le demandez.
- Un serveur ajouté n'est contacté que lorsque vous le consultez ou que vous ou un agent lui demandez de faire quelque chose. LocalDeck utilise votre propre `ssh` et vos clés, et conserve ce que vous avez décidé pour le serveur et ses projets, ce qu'il y a fait et les adresses qu'il a publiées, pas de clés ni de mots de passe.
- Un agent auquel vous vous connectez voit ce que son niveau d'accès autorise et le transmet à son propre service d'IA. Les lignes de commande ne sont jamais incluses. Les noms et les journaux peuvent tout de même contenir des secrets : les types connus sont retirés, mais tous les secrets ne peuvent pas être détectés.
- Les projets, les réglages, les serveurs, vos décisions sur leurs projets, l'activité et les adresses de tunnels sont conservés dans un fichier SQLite sur votre ordinateur. Les données de CPU, de mémoire, de processus et de serveurs ne sont jamais écrites sur le disque.
- La sortie d'un projet démarré depuis LocalDeck est conservée dans un fichier que vous seul pouvez lire, jusqu'à son prochain démarrage. Au-delà de 5 Mo, elle est tronquée. Les journaux des tunnels et des services sont affichés de façon limitée et ne sont pas écrits sur le disque.
- Les commandes viennent des fichiers de votre projet et s'exécutent sans shell. Une sauvegarde importée ne peut pas ajouter de commande.

## Limites

- Le système masque certains détails des processus des autres utilisateurs. LocalDeck les signale comme accès limité et ne devine pas.
- Stop demande à chaque composant de se fermer. Si l'un d'eux résiste, c'est à vous de décider de le forcer. Sur un serveur, Force stop est une étape distincte, confirmée à part.
- Les projets démarrés depuis LocalDeck continuent de tourner quand vous quittez l'application. Les partages et les tunnels sur cette machine prennent fin avec elle, sauf l'enregistrement DNS d'un domaine personnel, qui reste dans votre compte Cloudflare. Sur un serveur, Tailscale Serve et Funnel restent jusqu'à ce que vous les arrêtiez ; un Quick Tunnel y prend fin avec LocalDeck. Si LocalDeck est arrêté de force plutôt que quitté, des partages peuvent rester ouverts ; au lancement suivant, ils sont listés comme démarrés hors de LocalDeck.
- Un Quick Tunnel Cloudflare n'offre aucune garantie de disponibilité, ne transmet pas les server-sent events et accepte 200 requêtes à la fois.
- Le partage via Tailscale Serve et Funnel n'a pas encore été essayé sur un vrai réseau Tailscale. Pour un domaine personnel, LocalDeck vérifie Cloudflare Access au démarrage et pendant le partage.
- Sur un serveur, LocalDeck ne peut démarrer, arrêter et redémarrer que ce qu'il sait identifier : un projet avec commande de démarrage ou profils, des conteneurs et des services systemd. Un processus démarré à la main est seulement affiché en lecture. Il n'utilise jamais `sudo` ; les services système uniquement là où polkit permet déjà à ce compte d'agir sans mot de passe.
- Sous Linux, la page Services contrôle les services utilisateur systemd et les conteneurs Docker ou Podman que votre compte peut utiliser. Les services système uniquement là où polkit le permet déjà sans mot de passe.
- Les journaux peuvent contenir des secrets. Les types connus sont retirés des journaux de projets, de services et de tunnels, mais cela ne détecte pas tous les secrets.
- Sous Linux, l'icône de la zone de notification dépend de l'environnement de bureau. Sans elle, fermer la fenêtre quitte l'application.
- LocalDeck n'est ni un terminal, ni un gestionnaire Docker complet, ni un panneau d'administration de serveurs. Il contrôle les services et conteneurs qu'il peut identifier avec les outils déjà installés et affiche leurs journaux ainsi que ceux de ses tunnels, pas des fichiers quelconques. Il n'a pas de shell distant.

## Documentation

| Guide (en anglais) | Contenu |
| --- | --- |
| [Développement](../development.md) | mise en place, tests, organisation du projet et fonctionnement |
| [Vision du produit](../product/01-product-vision.md) | le problème, les utilisateurs et les principes |
| [Détection](../engine/01-discovery-and-classification.md) | comment les projets, les composants et les ports sont identifiés |
| [Architecture](../architecture/01-system-architecture.md) | ce que gère Rust et ce qu'affiche React |
| [Sécurité et performances](../quality/02-security-and-performance.md) | sécurité des processus, règles de sondage et limites de ressources |
| [Tests](../quality/01-testing-and-acceptance.md) | ce que couvrent les doublures et les tests |
| [Plateformes](../platform/01-macos-linux.md) | différences macOS/Linux, paquets et mises à jour |

## Crédits

LocalDeck a été lancé par [Ogün Baysal](https://github.com/ogunbaysal/localdeck), puis développé dans le fork d'[aliyilmazco](https://github.com/aliyilmazco/localdeck). Ce dépôt est un fork de ce dernier et y ajoute les tunnels.

La lecture de la configuration et de la sortie de `cloudflared`, ainsi que la disposition du panneau de la barre des menus, sont adaptées de [PortKiller](https://github.com/productdevbook/port-killer).

## Licence

[MIT](../../LICENSE). Les mentions relatives au travail de tiers se trouvent dans [THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md).
