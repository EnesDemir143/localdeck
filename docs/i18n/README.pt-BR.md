<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="../images/logo-dark.svg"><img src="../images/logo-light.svg" width="112" alt="LocalDeck"></picture>
</p>

<h1 align="center">LocalDeck</h1>

<p align="center">
  <b>Veja e controle todos os projetos em execução na sua máquina.</b><br>
  Um aplicativo de desktop que transforma processos e portas soltos em projetos.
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
  <b>Português (Brasil)</b> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ko.md">한국어</a>
</p>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="../images/hero-dark.png"><img src="../images/hero-light.png" width="840" alt="A janela do LocalDeck: projetos em execução e parados na barra lateral, e a página de um projeto com CPU, memória, endereço, portas e componentes"></picture>
</p>

<p align="center">
  <a href="#recursos">Recursos</a> ·
  <a href="#instalação">Instalação</a> ·
  <a href="#atalhos">Atalhos</a> ·
  <a href="#o-que-ele-reconhece">O que ele reconhece</a> ·
  <a href="#privacidade">Privacidade</a> ·
  <a href="#limites">Limites</a> ·
  <a href="#documentação">Documentação</a>
</p>

Inicie um servidor de desenvolvimento e o LocalDeck o encontra. Ele reúne em um só projeto os processos e as portas que andam juntos, mostra quanto consomem e se lembra do projeto depois que ele para. Você pode abrir, iniciar, reiniciar ou parar sem procurar a aba certa do terminal.

Precisa mostrar para alguém? Dê a uma porta um link, privado na sua rede Tailscale ou público pela Cloudflare, e veja todos os túneis abertos em um só lugar.

Alguns dos seus projetos rodam em um servidor? Adicione-o por SSH e alterne para ele como se fosse outro dispositivo. E, se você permitir, seu agente de programação pode perguntar ao LocalDeck o que roda onde, em vez de adivinhar.

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="../images/how-it-works-dark.svg"><img src="../images/how-it-works-light.svg" width="840" alt="Sete processos sem relação aparente viram um projeto com componentes web, API e worker, enquanto o PostgreSQL fica sem dono"></picture>
</p>

Seu sistema só conhece PIDs e sockets. O LocalDeck descobre a qual projeto eles pertencem pela árvore de processos, pela pasta de trabalho e pelos arquivos do próprio projeto. Sem evidência, ele avisa: um servidor PostgreSQL usado por todos os projetos fica sem dono.

<table>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/ports-dark.png"><img src="../images/ports-light.png" width="420" alt="A página Ports lista cada porta em escuta com seu projeto, componente e processo"></picture><br><sub><b>Portas:</b> veja qual projeto está na porta 3000</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/palette-dark.png"><img src="../images/palette-light.png" width="420" alt="A paleta de comandos encontra um projeto e tudo o que dá para fazer com ele"></picture><br><sub><b>⌘K:</b> encontre qualquer projeto, porta ou ação</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/profiles-dark.png"><img src="../images/profiles-light.png" width="420" alt="O menu Restart oferece o comando principal, dois perfis de inicialização e uma porta livre"></picture><br><sub><b>Perfis de inicialização:</b> reinicie um comando ou vários juntos</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/tray-dark.png"><img src="../images/tray-light.png" width="420" alt="O painel da barra de menus busca projetos em execução, portas e túneis"></picture><br><sub><b>Barra de menus:</b> abra, reinicie ou pare sem sair do editor</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/tunnels-dark.png"><img src="../images/tunnels-light.png" width="420" alt="A página Tunnels lista cada túnel com o endereço, quem pode abri-lo, o código QR e o log"></picture><br><sub><b>Túneis:</b> cada endereço e quem pode abri-lo</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/share-dark.png"><img src="../images/share-light.png" width="420" alt="A janela de compartilhamento oferece Cloudflare Quick Tunnel, Tailscale Serve e Tailscale Funnel"></picture><br><sub><b>Compartilhar:</b> dê a uma porta um link privado ou público</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/remotes-dark.png"><img src="../images/remotes-light.png" width="420" alt="O seletor de dispositivos acima da barra lateral lista este Mac e dois servidores. Ao lado há um projeto em um servidor com endereço, contêineres e processos"></picture><br><sub><b>Remotos:</b> os projetos nos seus servidores, a um clique</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/agents-dark.png"><img src="../images/agents-light.png" width="420" alt="As configurações de acesso do agente: desativado, leitura ou controle, e o comando que conecta o Claude Code"></picture><br><sub><b>Acesso de agentes:</b> decida o que os agentes de programação podem fazer</sub></td>
  </tr>
</table>

<p align="center"><sub>As imagens mostram a interface real do aplicativo com projetos inventados. A interface está em inglês.</sub></p>

## Recursos

- **Encontra os projetos sozinho:** não há nada para configurar. O LocalDeck verifica os processos locais e as portas em escuta a cada dois segundos, mais ou menos, enquanto a janela está visível, e com menos frequência em segundo plano
- **Um componente, não quatro processos:** `bun → sh → vite → esbuild` ocupa uma linha, com CPU, memória e porta
- **Sabe quem está na porta 3000:** a página Ports lista cada porta TCP em escuta com seu projeto, componente e processo
- **Iniciar, reiniciar e parar:** pela página do projeto, pela paleta de comandos ou pela bandeja. O Stop sempre encerra de forma limpa, e o Force Stop é um passo separado que pergunta antes
- **Perfis de inicialização:** inicia juntos o aplicativo web, a API e o worker, ou nenhum deles se um não puder ser iniciado
- **Portas livres:** se a porta estiver ocupada, inicia o projeto na próxima livre
- **Compartilha uma porta com um link:** privado na sua rede Tailscale, ou público pela Cloudflare ou pelo Tailscale. Um link da Cloudflare também pode ser limitado aos e-mails convidados. Cada compartilhamento tem endereço, código QR e log, e termina quando você sai do LocalDeck
- **Usa os túneis que você já tem:** encontra seus túneis nomeados da Cloudflare (named tunnels) e permite iniciar e parar cada um. Túneis iniciados fora do LocalDeck também aparecem na lista, e ele pergunta antes de parar um
- **Mostra seus servidores também:** adicione um servidor Linux a partir da sua configuração SSH e alterne para ele no topo da barra lateral. Você verá seus projetos, contêineres, portas e endereços Tailscale, e quais endereços não levam a lugar algum. Nada é instalado nem alterado lá
- **Responde ao seu agente de programação:** um [servidor MCP](#para-agentes-de-programação) informa ao Claude Code e a outros qual projeto está em qual porta, aqui e nos seus servidores. Se você permitir, eles também poderão iniciar, reiniciar e parar projetos
- **Funciona pela barra de menus:** no macOS, um painel encontra projetos, portas e túneis e age sobre eles sem abrir a janela
- **Abre o que você precisa:** o endereço, a pasta, o editor ou o terminal do projeto, com escolha por projeto ou para todos
- **Avisa quando algo quebra:** notificações de falhas, conflitos de porta e componentes perdidos, e um reinício automático opcional que desiste depois de cinco tentativas
- **Lembra:** projetos parados, fixados, os nomes que você deu e os últimos 500 eventos

## Instalação

Baixe o LocalDeck para macOS na [versão mais recente](https://github.com/EnesDemir143/localdeck/releases/latest).

| Sistema | Arquivo | Situação |
| --- | --- | --- |
| macOS | `.dmg` | Compilado e em uso no Apple Silicon. No Intel deve funcionar, mas não foi testado |
| Linux (X11 ou Wayland) | – | Compile a partir do código-fonte com os passos abaixo. Ainda não usado em um desktop real |
| Windows | – | Sem suporte |

Este fork publica pacotes apenas para macOS. Os [pacotes de aliyilmazco/localdeck](https://github.com/aliyilmazco/localdeck/releases) também existem para Linux, mas não têm túneis.

O macOS bloqueia o aplicativo na primeira vez porque ele não é autenticado (notarized) pela Apple. Abra-o uma vez e depois escolha **Ajustes do Sistema → Privacidade e Segurança → Abrir Mesmo Assim**.

Para compilar por conta própria, você precisa do [Bun](https://bun.sh) 1.2 ou mais recente, do [Rust](https://rustup.rs) estável e [dos pacotes de sistema que o Tauri pede](https://v2.tauri.app/start/prerequisites/):

```bash
git clone https://github.com/EnesDemir143/localdeck.git
cd localdeck
bun install
bun run tauri build
```

O aplicativo fica em `src-tauri/target/release/bundle/`. A primeira compilação leva alguns minutos. Para testar o LocalDeck sem empacotar, execute `bun run tauri dev`.

### O que é preciso para compartilhar

O compartilhamento usa ferramentas de linha de comando que você mesmo instala. As duas são opcionais. O LocalDeck não instala nada nem entra em nenhuma conta. Se uma ferramenta estiver faltando ou sem login, ele avisa.

| Ferramenta | Para que serve |
| --- | --- |
| [`cloudflared`](https://developers.cloudflare.com/tunnel/downloads/) | Links públicos sem conta (Quick Tunnel), links para e-mails convidados (2026.9.2 ou mais recente) e os túneis nomeados que você já tem |
| [`tailscale`](https://tailscale.com/download) | Links que só a sua rede Tailscale pode abrir (Serve) e links públicos (Funnel) |

### O que os remotos precisam

Um servidor Linux ao qual você já consiga se conectar com `ssh` e uma chave. Escolha **Add remote…** no menu no topo da barra lateral e selecione um host da sua configuração SSH ou digite `user@host`. Se o `ssh` fosse fazer uma pergunta, como confirmar a confiança em um servidor novo, conecte-se uma vez pelo terminal.

O LocalDeck lê o servidor enquanto você o visualiza, como o usuário com o qual se conecta. O que esse usuário não puder ver, como os processos de outros usuários, permanece oculto. Os contêineres são encontrados pelo Docker ou Podman, e os endereços pelo Tailscale Serve e Funnel.

## Para agentes de programação

O LocalDeck tem um servidor [MCP](https://modelcontextprotocol.io) integrado. Ele fica desativado até você ativá-lo em **Settings → Agent access**, onde também encontrará o comando para seu agente. Para o Claude Code no macOS:

```bash
claude mcp add localdeck -- /Applications/LocalDeck.app/Contents/MacOS/localdeck mcp
```

| Acesso | O que um agente pode fazer |
| --- | --- |
| Desativado | Nada |
| Leitura | Ver projetos, portas, túneis e remotos, encontrar uma porta livre e ler a saída de projetos iniciados pelo LocalDeck |
| Controle | Também iniciar, reiniciar e parar projetos nesta máquina |

Um agente nunca pode forçar o encerramento de um processo, abrir um túnel, alterar configurações, executar um comando próprio ou mudar qualquer coisa em um servidor. O LocalDeck precisa estar em execução, e somente programas da sua própria conta de usuário podem se conectar.

## Atalhos

| Ação | macOS | Linux |
| --- | --- | --- |
| Encontrar qualquer projeto, porta ou ação | `⌘K` | `Ctrl+K` |
| Buscar na barra lateral, ou nas portas quando estiverem abertas | `⌘F` | `Ctrl+F` |
| Abrir um dos nove primeiros projetos | `⌘1` – `⌘9` | `Ctrl+1` – `Ctrl+9` |
| Abrir as configurações | `⌘,` | `Ctrl+,` |

Nas configurações você também pode escolher um atalho global que abre a paleta de comandos a partir de qualquer aplicativo.

## O que ele reconhece

Um projeto é a raiz do Git, a raiz do workspace ou o manifesto mais próximo acima de um processo em execução. Nenhum arquivo de configuração é necessário.

| | |
| --- | --- |
| **Tecnologias** | Next.js, Nuxt, Astro, Remix, SvelteKit, React, Vue, Svelte, Vite, NestJS, Laravel, Django, FastAPI, Flask, Tauri, Bun, Node.js, Deno, TypeScript, Rust, PHP, Python, Go, Docker |
| **Comandos de inicialização** | scripts do `package.json` (Bun, pnpm, Yarn, npm), Makefile, justfile, Composer, Cargo, Docker Compose, scripts Python (uv, Poetry) |
| **Editores** | VS Code, Cursor, Zed, WebStorm, IntelliJ IDEA, PhpStorm, PyCharm, RustRover, GoLand |
| **Terminais** | Terminal, iTerm2, Warp, Ghostty, kitty, Alacritty e WezTerm no macOS, e os mais comuns no Linux |

## Privacidade

- Não há conta, telemetria nem servidor do LocalDeck. Por conta própria, o LocalDeck só envia requisições a portas que já estão abertas na sua própria máquina, para ver se falam HTTP.
- Ao compartilhar uma porta, o tráfego dela passa pela Cloudflare ou pelo Tailscale. Isso só acontece quando você inicia. Qualquer pessoa que tenha um link público pode abri-lo.
- Seus túneis nomeados são consultados na Cloudflare apenas enquanto a página Tunnels está aberta.
- Um servidor adicionado só é contatado enquanto você o visualiza ou quando um agente solicita. O LocalDeck usa seu próprio `ssh` e suas chaves, e armazena apenas o endereço e o nome do servidor.
- Um agente conectado vê o que seu nível de acesso permite e envia isso ao próprio serviço de IA. Linhas de comando nunca são incluídas.
- Projetos, configurações, servidores e histórico ficam em um arquivo SQLite no seu computador. Dados de CPU, memória e processos nunca são gravados em disco.
- A saída de um projeto iniciado pelo LocalDeck fica em um arquivo que somente você pode ler, até a próxima inicialização. Acima de 5 MB, ela é cortada.
- Os comandos vêm dos arquivos do seu projeto e rodam sem shell. Um backup importado não consegue adicionar comandos.

## Limites

- O sistema esconde alguns detalhes dos processos de outros usuários. O LocalDeck os marca como acesso limitado e não tenta adivinhar.
- O Stop pede que cada componente se encerre. Se algum continuar vivo, forçar é decisão sua.
- Projetos iniciados pelo LocalDeck continuam em execução depois que você sai do aplicativo. Os compartilhamentos e os túneis, não. Se o LocalDeck for encerrado à força, eles podem continuar abertos; na próxima abertura, aparecem como iniciados fora do LocalDeck.
- Um Quick Tunnel da Cloudflare não garante disponibilidade, não transmite server-sent events e atende 200 requisições ao mesmo tempo.
- O compartilhamento pelo Tailscale Serve e pelo Funnel ainda não foi testado em uma rede Tailscale real.
- Remotos são apenas servidores Linux e somente para visualização: nada pode ser iniciado ou parado neles.
- No Linux, o ícone da bandeja depende do ambiente de desktop. Sem ele, fechar a janela encerra o aplicativo.
- O LocalDeck não é um gerenciador de Docker, painel de servidores nem terminal. O único log que ele mostra é o de um túnel que ele mesmo iniciou.

## Documentação

| Guia (em inglês) | O que explica |
| --- | --- |
| [Desenvolvimento](../development.md) | preparação, testes, estrutura do projeto e funcionamento |
| [Visão do produto](../product/01-product-vision.md) | o problema, os usuários e os princípios |
| [Detecção](../engine/01-discovery-and-classification.md) | como projetos, componentes e portas são identificados |
| [Arquitetura](../architecture/01-system-architecture.md) | o que fica com o Rust e o que o React mostra |
| [Segurança e desempenho](../quality/02-security-and-performance.md) | segurança dos processos, regras de sondagem e limites de recursos |

## Créditos

O LocalDeck foi iniciado por [Ogün Baysal](https://github.com/ogunbaysal/localdeck) e continuou a ser desenvolvido no fork de [aliyilmazco](https://github.com/aliyilmazco/localdeck). Este repositório é um fork desse e acrescenta os túneis.

A leitura da configuração e da saída do `cloudflared` e o layout do painel da barra de menus foram adaptados do [PortKiller](https://github.com/productdevbook/port-killer).

## Licença

[MIT](../../LICENSE). Os avisos sobre trabalhos de terceiros estão em [THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md).
