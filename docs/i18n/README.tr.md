<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="../images/logo-dark.svg"><img src="../images/logo-light.svg" width="112" alt="LocalDeck"></picture>
</p>

<h1 align="center">LocalDeck</h1>

<p align="center">
  <b>Bilgisayarında çalışan bütün projeleri gör ve yönet.</b><br>
  Dağınık süreçleri ve portları projelere dönüştüren masaüstü uygulaması.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/macOS%20%7C%20Linux-0F172A" alt="macOS | Linux">
  <a href="https://v2.tauri.app"><img src="https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&amp;logoColor=white" alt="Tauri 2"></a>
  <img src="https://img.shields.io/badge/Rust-stable-B7410E?logo=rust&amp;logoColor=white" alt="Rust">
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-MIT-green" alt="MIT"></a>
</p>

<p align="center">
  <a href="../../README.md">English</a> ·
  <b>Türkçe</b> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.pt-BR.md">Português (Brasil)</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ko.md">한국어</a>
</p>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="../images/hero-dark.png"><img src="../images/hero-light.png" width="840" alt="LocalDeck penceresi: kenar çubuğunda çalışan ve durmuş projeler, yanında bir projenin CPU, bellek, adres, port ve bileşen bilgileri"></picture>
</p>

<p align="center">
  <a href="#özellikler">Özellikler</a> ·
  <a href="#kurulum">Kurulum</a> ·
  <a href="#kısayollar">Kısayollar</a> ·
  <a href="#neleri-tanır">Neleri tanır</a> ·
  <a href="#gizlilik">Gizlilik</a> ·
  <a href="#sınırlar">Sınırlar</a> ·
  <a href="#belgeler">Belgeler</a>
</p>

Bir geliştirme sunucusu başlat, LocalDeck onu bulsun. Birbirine ait süreçleri ve portları tek bir proje altında toplar, ne kadar kaynak harcadıklarını gösterir ve proje durduktan sonra da onu hatırlar. Doğru terminal sekmesini aramadan projeyi açabilir, başlatabilir, yeniden başlatabilir ya da durdurabilirsin.

Birine göstermen mi gerekiyor? Porta bir bağlantı ver: yalnızca kendi Tailscale ağına açık ya da Cloudflare üzerinden herkese açık. Açık olan bütün tünelleri tek yerde görürsün.

Projelerinden bazıları bir sunucuda mı çalışıyor? SSH üzerinden ekle ve başka bir cihazmış gibi ona geç. İzin verirsen kodlama ajanın LocalDeck'e nerede ne çalıştığını sorabilir; tahmin etmek zorunda kalmaz.

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="../images/how-it-works-dark.svg"><img src="../images/how-it-works-light.svg" width="840" alt="Birbirinden kopuk yedi süreç, web, API ve worker bileşenleri olan tek bir projeye dönüşüyor; PostgreSQL sahipsiz kalıyor"></picture>
</p>

İşletim sistemi yalnızca PID'leri ve soketleri bilir. LocalDeck bunların hangi projeye ait olduğunu süreç ağacından, çalışma klasöründen ve projenin kendi dosyalarından çıkarır. Kanıt yoksa bunu söyler: bütün projelerin kullandığı bir PostgreSQL sunucusu sahipsiz kalır.

<table>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/ports-dark.png"><img src="../images/ports-light.png" width="420" alt="Ports sayfası dinleyen her portu projesi, bileşeni ve süreciyle listeliyor"></picture><br><sub><b>Portlar:</b> 3000 portunda hangi proje var, gör</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/palette-dark.png"><img src="../images/palette-light.png" width="420" alt="Komut paleti bir projeyi ve onunla yapılabilecek her şeyi buluyor"></picture><br><sub><b>⌘K:</b> istediğin projeyi, portu ya da işlemi bul</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/profiles-dark.png"><img src="../images/profiles-light.png" width="420" alt="Restart menüsünde ana komut, iki başlatma profili ve boş port seçenekleri var"></picture><br><sub><b>Başlatma profilleri:</b> bir komutu ya da birkaçını birlikte yeniden başlat</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/tray-dark.png"><img src="../images/tray-light.png" width="420" alt="Menü çubuğu paneli çalışan projelerde, portlarda ve tünellerde arama yapar"></picture><br><sub><b>Menü çubuğu:</b> editöründen çıkmadan aç, yeniden başlat ya da durdur</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/tunnels-dark.png"><img src="../images/tunnels-light.png" width="420" alt="Tunnels sayfası her tüneli adresi, kimin açabildiği, QR kodu ve günlüğüyle listeler"></picture><br><sub><b>Tünel:</b> her adres ve onu kimin açabildiği</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/share-dark.png"><img src="../images/share-light.png" width="420" alt="Paylaşma penceresi Cloudflare Quick Tunnel, Tailscale Serve ve Tailscale Funnel seçeneklerini sunar"></picture><br><sub><b>Paylaş:</b> bir porta özel ya da herkese açık bağlantı ver</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/remotes-dark.png"><img src="../images/remotes-light.png" width="420" alt="Kenar çubuğunun üstündeki cihaz değiştirici bu Mac'i ve iki sunucuyu listeler. Yanında adresi, konteynerleri ve süreçleriyle bir sunucudaki proje var"></picture><br><sub><b>Uzaklar:</b> sunucularındaki projeler, tek tık uzakta</sub></td>
    <td align="center" width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/agents-dark.png"><img src="../images/agents-light.png" width="420" alt="Ajan erişimi ayarları: kapalı, okuma ya da kontrol ve Claude Code'u bağlayan komut"></picture><br><sub><b>Ajan erişimi:</b> kodlama ajanlarının ne yapabileceğine karar ver</sub></td>
  </tr>
</table>

<p align="center"><sub>Görseller uygulamanın kendi arayüzünü uydurma projelerle gösterir. Arayüz İngilizcedir.</sub></p>

## Özellikler

- **Projeleri kendisi bulur:** ayarlanacak bir şey yok. LocalDeck, penceresi görünürken yerel süreçlere ve dinleyen portlara yaklaşık iki saniyede bir, arka planda ise daha seyrek bakar
- **Dört süreç değil, tek bileşen:** `bun → sh → vite → esbuild` CPU, bellek ve port bilgisiyle tek satırda durur
- **3000 portunda kim var, bilir:** Ports sayfası dinleyen her TCP portunu projesi, bileşeni ve süreciyle listeler
- **Başlatır, yeniden başlatır, durdurur:** proje sayfasından, komut paletinden ya da menü çubuğundan. Stop süreçlerden kendi kendine kapanmalarını ister; Force Stop ayrı bir adımdır ve önce sorar
- **Başlatma profilleri:** web uygulamasını, API'yi ve worker'ı birlikte başlatır; biri açılamazsa hiçbirini çalışır bırakmaz
- **Boş port:** port doluysa projeyi sıradaki boş portta başlatır
- **Bir portu bağlantıyla paylaşır:** yalnızca kendi Tailscale ağına açık ya da Cloudflare veya Tailscale üzerinden herkese açık. Cloudflare bağlantısını davet ettiğin e-postalarla da sınırlayabilirsin. Her paylaşımın adresi, QR kodu ve günlüğü vardır; LocalDeck'ten çıkınca paylaşım biter
- **Var olan tünellerini çalıştırır:** Cloudflare'deki adlandırılmış tünellerini (named tunnel) bulur, başlatır ve durdurur. LocalDeck dışında başlatılan tüneller de listelenir; birini durdurmadan önce sorar
- **Sunucularını da gösterir:** SSH ayarlarından bir Linux sunucusu ekle ve kenar çubuğunun üstünden ona geç. Projelerini, konteynerlerini, portlarını ve Tailscale adreslerini, ayrıca hiçbir yere gitmeyen adresleri görürsün. Oraya hiçbir şey kurulmaz veya değiştirilmez
- **Kodlama ajanına cevap verir:** bir [MCP sunucusu](#kodlama-ajanları-için), Claude Code'a ve diğerlerine hangi projenin hangi portta olduğunu, hem burada hem sunucularında söyler. İzin verirsen projeleri başlatabilir, yeniden başlatabilir ve durdurabilirler
- **Menü çubuğundan çalışır:** macOS'ta bir panel, pencereyi açmadan projeleri, portları ve tünelleri bulur ve yönetir
- **Doğru şeyi açar:** projenin adresini, klasörünü, editörünü ya da terminalini; seçimi proje başına ya da hepsi için yapabilirsin
- **Bir şey bozulunca haber verir:** çökme, port çakışması ve kaybolan bileşen bildirimleri, bir de istersen beş denemeden sonra bırakan otomatik yeniden başlatma
- **Hatırlar:** durmuş projeler, sabitlediklerin, verdiğin adlar ve son 500 olay

## Kurulum

LocalDeck'in macOS sürümünü [son sürüm](https://github.com/EnesDemir143/localdeck/releases/latest) sayfasından indir.

| Sistem | Dosya | Durum |
| --- | --- | --- |
| macOS | `.dmg` | Apple Silicon'da derlendi ve kullanılıyor. Intel'de de çalışması beklenir, ama denenmedi |
| Linux (X11 ya da Wayland) | – | Aşağıdaki adımlarla kaynaktan derlenir. Henüz gerçek bir masaüstünde kullanılmadı |
| Windows | – | Desteklenmiyor |

Bu fork yalnızca macOS için paket yayımlar. [aliyilmazco/localdeck paketleri](https://github.com/aliyilmazco/localdeck/releases) Linux için de var, ama onlarda tünel özelliği yok.

Uygulama Apple tarafından onaylanmadığı (notarize) için macOS ilk açılışta engeller. Bir kez açmayı dene, sonra **Sistem Ayarları → Gizlilik ve Güvenlik → Yine de Aç** yolunu izle.

Kendin derlemek istersen [Bun](https://bun.sh) 1.2 ya da üstü, kararlı [Rust](https://rustup.rs) ve [Tauri'nin istediği sistem paketleri](https://v2.tauri.app/start/prerequisites/) gerekir:

```bash
git clone https://github.com/EnesDemir143/localdeck.git
cd localdeck
bun install
bun run tauri build
```

Uygulama `src-tauri/target/release/bundle/` klasöründe oluşur. İlk derleme birkaç dakika sürer. Paketlemeden denemek için `bun run tauri dev` çalıştır.

### Paylaşmak için gerekenler

Paylaşım, kendin kurduğun komut satırı araçlarını kullanır. İkisi de isteğe bağlıdır. LocalDeck hiçbir şey kurmaz ve hiçbir hesaba giriş yapmaz. Araç eksikse ya da oturumu kapalıysa bunu söyler.

| Araç | Ne için |
| --- | --- |
| [`cloudflared`](https://developers.cloudflare.com/tunnel/downloads/) | Hesap gerektirmeyen herkese açık bağlantılar (Quick Tunnel), davet edilen e-postalara özel bağlantılar (2026.9.2 ya da üstü) ve var olan adlandırılmış tünellerin |
| [`tailscale`](https://tailscale.com/download) | Yalnızca Tailscale ağının açabildiği bağlantılar (Serve) ve herkese açık bağlantılar (Funnel) |

### Uzakların ihtiyacı olanlar

SSH ve bir anahtarla zaten erişebildiğin, Linux çalıştıran bir sunucu. Kenar çubuğunun üstündeki menüden **Add remote…** seçeneğini seçip SSH ayarlarından bir sunucu seç veya `user@host` yaz. `ssh` yeni bir sunucuya güvenip güvenmediğini sormak gibi bir soru soracaksa önce terminalden bir kez bağlan.

LocalDeck, sunucuya bağlı olduğun kullanıcı olarak ona baktığın sürece okur. O kullanıcının göremediği, başkalarının süreçleri gibi şeyler gizli kalır. Konteynerler Docker veya Podman ile, adresler Tailscale Serve ve Funnel ile bulunur.

## Kodlama ajanları için

LocalDeck'in yerleşik bir [MCP](https://modelcontextprotocol.io) sunucusu vardır. **Settings → Agent access** bölümünden açana kadar kapalıdır; ajanının komutunu da burada bulursun. macOS'ta Claude Code için:

```bash
claude mcp add localdeck -- /Applications/LocalDeck.app/Contents/MacOS/localdeck mcp
```

| Erişim | Ajanın yapabilecekleri |
| --- | --- |
| Kapalı | Hiçbir şey |
| Okuma | Projeleri, portları, tünelleri ve uzakları görmek; boş port bulmak ve LocalDeck'ten başlatılan projelerin çıktısını okumak |
| Kontrol | Bunlara ek olarak bu bilgisayardaki projeleri başlatmak, yeniden başlatmak ve durdurmak |

Bir ajan bir süreci asla zorla kapatamaz, tünel açamaz, ayar değiştiremez, kendi komutunu çalıştıramaz veya sunucuda hiçbir şeyi değiştiremez. LocalDeck'in çalışıyor olması gerekir; yalnızca kendi kullanıcı hesabındaki programlar bağlanabilir.

## Kısayollar

| İşlem | macOS | Linux |
| --- | --- | --- |
| Proje, port ya da işlem bul | `⌘K` | `Ctrl+K` |
| Kenar çubuğunda ya da açıksa portlarda ara | `⌘F` | `Ctrl+F` |
| İlk dokuz projeden birini aç | `⌘1` – `⌘9` | `Ctrl+1` – `Ctrl+9` |
| Ayarları aç | `⌘,` | `Ctrl+,` |

Ayarlardan, komut paletini her uygulamadan açan sistem genelinde bir kısayol da seçebilirsin.

## Neleri tanır

Proje, çalışan sürecin üstündeki en yakın Git kökü, workspace kökü ya da manifest dosyasıdır. Yapılandırma dosyası gerekmez.

| | |
| --- | --- |
| **Teknolojiler** | Next.js, Nuxt, Astro, Remix, SvelteKit, React, Vue, Svelte, Vite, NestJS, Laravel, Django, FastAPI, Flask, Tauri, Bun, Node.js, Deno, TypeScript, Rust, PHP, Python, Go, Docker |
| **Başlatma komutları** | `package.json` betikleri (Bun, pnpm, Yarn, npm), Makefile, justfile, Composer, Cargo, Docker Compose, Python betikleri (uv, Poetry) |
| **Editörler** | VS Code, Cursor, Zed, WebStorm, IntelliJ IDEA, PhpStorm, PyCharm, RustRover, GoLand |
| **Terminaller** | macOS'ta Terminal, iTerm2, Warp, Ghostty, kitty, Alacritty ve WezTerm; Linux'ta yaygın olanlar |

## Gizlilik

- Hesap, telemetri ve LocalDeck sunucusu yok. LocalDeck kendiliğinden yalnızca bilgisayarında zaten açık olan portlara istek gönderir ve HTTP konuşup konuşmadıklarına bakar.
- Bir portu paylaşmak, trafiğini Cloudflare ya da Tailscale üzerinden geçirir. Bu yalnızca sen başlattığında olur. Herkese açık bir bağlantıyı, elinde olan herkes açabilir.
- Adlandırılmış tünellerin Cloudflare'de yalnızca Tunnels sayfası açıkken aranır.
- Eklediğin bir sunucuyla yalnızca ona bakarken veya bir ajan istediğinde iletişim kurulur. LocalDeck kendi `ssh` aracını ve anahtarlarını kullanır; yalnızca sunucunun adresini ve adını saklar.
- Bağladığın bir ajan, erişim düzeyinin izin verdiği şeyleri görür ve kendi yapay zekâ hizmetine gönderir. Komut satırları hiçbir zaman dahil edilmez.
- Projeler, ayarlar, sunucular ve geçmiş bilgisayarındaki bir SQLite dosyasında durur. CPU, bellek ve süreç verileri diske hiç yazılmaz.
- LocalDeck'ten başlatılan bir projenin çıktısı, bir sonraki başlatmaya kadar yalnızca senin okuyabileceğin bir dosyada tutulur. 5 MB'ı aşarsa kesilir.
- Komutlar projenin kendi dosyalarından gelir ve kabuk olmadan çalışır. İçe aktarılan bir yedek yeni komut ekleyemez.

## Sınırlar

- Sistem, başka kullanıcılara ait süreçlerin bazı ayrıntılarını gizler. LocalDeck bunları sınırlı erişim olarak işaretler, tahmin yürütmez.
- Stop her bileşenden kapanmasını ister. Kapanmayan olursa zorlayıp zorlamamak senin kararındır.
- LocalDeck'ten başlattığın projeler, uygulamadan çıktıktan sonra da çalışmaya devam eder. Paylaşımlar ve tüneller ise kapanır. LocalDeck normal kapanmak yerine zorla sonlandırılırsa açık kalabilirler; sonraki açılışta LocalDeck dışında başlatılmış olarak listelenirler.
- Cloudflare Quick Tunnel için çalışma süresi sözü verilmez; server-sent events taşımaz ve aynı anda en fazla 200 istek kabul eder.
- Tailscale Serve ve Funnel ile paylaşım henüz canlı bir Tailscale ağında denenmedi.
- Uzaklar yalnızca Linux sunuculardır ve sadece görüntülemek içindir: oralarda hiçbir şey başlatılamaz veya durdurulamaz.
- Linux'ta tepsi simgesi masaüstü ortamına bağlıdır. Simge yoksa pencereyi kapatmak uygulamadan çıkar.
- LocalDeck bir Docker yöneticisi, sunucu paneli ya da terminal değildir. Gösterdiği tek günlük, kendi başlattığı tünelinkidir.

## Belgeler

| Rehber (İngilizce) | Ne anlatır |
| --- | --- |
| [Geliştirme](../development.md) | kurulum, testler, proje yapısı ve nasıl çalıştığı |
| [Ürün vizyonu](../product/01-product-vision.md) | sorun, kullanıcılar ve ilkeler |
| [Keşif](../engine/01-discovery-and-classification.md) | projelerin, bileşenlerin ve portların nasıl bulunduğu |
| [Mimari](../architecture/01-system-architecture.md) | neyin Rust'ta durduğu, neyi React'in gösterdiği |
| [Güvenlik ve performans](../quality/02-security-and-performance.md) | süreç güvenliği, yoklama kuralları ve kaynak sınırları |

## Emeği geçenler

LocalDeck'i [Ogün Baysal](https://github.com/ogunbaysal/localdeck) başlattı, [aliyilmazco](https://github.com/aliyilmazco/localdeck) kendi fork'unda geliştirmeyi sürdürdü. Bu depo o fork'un fork'udur ve tünelleri ekler.

`cloudflared` yapılandırmasının ve çıktısının okunması ile menü çubuğu panelinin düzeni [PortKiller](https://github.com/productdevbook/port-killer)'dan uyarlanmıştır.

## Lisans

[MIT](../../LICENSE). Başkalarının çalışmalarına ait bildirimler [THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md) dosyasındadır.
