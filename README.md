# BLZ Tactician

League of Legends **Arena** ve **ARAM Şamata (Mayhem)** odaklı, statik kopyala-yapıştır build yerine canlı maç verisine ve seçili eklentilere göre karar veren hafif masaüstü istemci ve oyun içi overlay.

## Özellikler

- **Canlı Riot API Hattı (Vanguard uyumlu):**
  - `LCU API` (`lockfile`): İstemci durumu, şampiyon seçimi ve tek tıkla **LCU Item Seti aktarımı**.
  - `Live Client Data API` (`127.0.0.1:2999`): Oyun içi rakip şampiyonlar, KDA, gerçek zamanlı satın alınan eşyalar ve kendi altının.
  - `CommunityDragon + Data Dragon`: Güncel Türkçe/İngilizce eklenti (augment) kataloğu.
- **Build'e ve Rakibe Göre Eşya / Eklenti Motoru:**
  - Rakip kitleri + aldıkları eşyalar + skorlarından tehdit profili çıkarır (iyileşme, kalkan, tank/can, zırh/büyü direnci, burst, CC, AD/AP payı).
  - Senin şampiyonun, elindeki eşyalar ve seçtiğin eklentilerden build yönünü okur; aynı Kai'Sa AP eşyayla başka, AD eşyayla başka öneri alır.
  - Eşyalar sırayla seçilir: her adım bir öncekinin alındığını varsayar. Eklentiler ve Arena örsleri aynı profile göre puanlanır.
  - Rakip çiplerine tıklayarak yalnızca seçtiğin rakiplere göre öneri alabilirsin (Arena'da sıradaki takım için).
  - **Maçlardan öğrenme:** Seçtiğin arkadaşların ya da OP.GG adresiyle eklediğin oyuncuların maçları istemciden okunur (kişi başına son 20), bu bilgisayarda birikir ve eklenti ile eşya puanlarına katılır. Takip edilenler 3 kat, yeni yamalar daha ağır sayılır; diğer oyuncuların kimliği saklanmaz.
  - **Toplu denetim:** `cargo run --release -p blz-tools -- audit` bütün şampiyonların OP.GG verisini indirir ve motorun elediği her eklentiyi onunla karşılaştırır; yanlış okunan kart metinlerini adıyla listeler. Her yamadan sonra çalıştır.
  - **Simülasyon:** Mod, şampiyon ve rakip seç; kart dağıt, eşya al, süreyi ilerlet. Her kararın motorun en iyi seçeneğiyle kıyaslanır.
  - Build'i sen seçebilirsin: Otomatik, Kritik, İsabet, Zırh deşme, AP, Dövüşçü, Tank, Destek. Eşya, eklenti ve AI koç seçime uyar; seçim şampiyon başına hatırlanır.
  - Puanlar kural tabanlıdır. ARAM ve Şamata'da OP.GG'nin açık MCP verisi puana katılır (12 saat önbellek); Arena için açık veri yoktur. OP.GG en iyi iki eklenti kademesini listelemediğinden, tanıdığı hâlde listelemediği eklenti gözde sayılır.
  - Riot kuralı gereği eklenti ve Arena eşyası için kazanma oranı gösterilmez.
  - Şamata'da 241 eklentinin eşya etkisi ayrı tanımlanır. Dönüşümler, kritik sınırı ve tamamlanan eşyalar sıradaki alımı etkiler. Doğrudan etkisi olmayan veya belirsiz kartlar ek puan vermez.
  - Önerilen ana eşya yerine başka bir ana eşya bitirdiğinde önerinin önceliği düşebilir. Kilitlediğin seçimler korunur. Son plan değişikliğini geri alabilirsin.
- **AI Koç (isteğe bağlı: AGY / Gemini / OpenAI / Yerel Ollama):**
  - **Augment** ekrandaki üç veya dört farklı kartı karşılaştırır. Eksik taramada kartları elle düzeltebilirsin. **Eşya** mevcut envanterini ve sonraki alımları değerlendirir.
  - Rakip verisi yokken de koça sorabilirsin. Uygulama günlük istek sayısını gösterir. Seçtiğin sağlayıcının kota ve ücretleri geçerlidir.
  - Motorun adaylarını eşya ve eklenti etki metinleriyle birlikte okur; kart, sıradaki alımlar ve bu rakiplere karşı oynanış önerir, motordan ayrıldığı yeri işaretler.
  - Rakiplerin ve senin yetenek metinlerini, Riot'un şampiyon ipuçlarını da okur; dövüş planını yetenek adlarıyla verir.
  - Yalnızca listedeki adaylardan seçebilir; maçta olmayan eşya ya da şampiyondan söz eden cümleler atılır.
- **Sihirdar Büyüleri (ARAM / Şamata):**
  - Şampiyon seçiminde şampiyona göre iki büyü önerir (OP.GG'nin en yaygın çifti + rol kuralları) ve istemcide şampiyon başına bir kez kendisi seçer; Flash tuşunun yeri korunur, elle yaptığın değişiklik ezilmez. Panelden kapatılabilir.
- **Windows Yerel OCR Eklenti Okuyucu:**
  - Arena ve ARAM/Şamata maçında kart ekranını kendisi fark eder (WinRT `OcrEngine`, Türkçe/İngilizce); kart yerlerini yazıdan bulduğu için kalibrasyon istemez. F9 elle okutur.
  - Yalnızca oyun öndeyken ve yalnızca kart başlıklarının bandını okur; görüntü kaydedilmez, bilgisayardan çıkmaz.
  - Kart ekranı kapanınca son tıkladığın kartı "aldın" sayar; emin olamazsa HUD'da sorar.
  - İstenirse 1 saniyede manuel kart seçimi yedeği ile çalışır.
- **Şeffaf Oyun İçi Overlay:**
  - Kartların üstünde not, sıra, build gerekçesi ve (varsa) rakip gerekçesi yazan rozetler; tıklamaları engellemez.
  - HUD: sıradaki eşyalar, eksik altın, tehditler ve alınan eklentiler. F8 göster/gizle, F10 kilit (kilitliyken tıklama oyuna geçer). Konumunu hatırlar, oyundan çıkınca gizlenir.
  - LoL pencere modu Çerçevesiz ya da Pencereli olmalı.
- **Test Simülatörü:**
  - LoL açık değilken bile Arena ve ARAM Şamata senaryolarıyla tüm karar motorunu test etme imkânı.

## Yapı

Programın tamamı Rust'tır; Node gerekmez.

- `crates/blz-core`: karar motoru, koç ve oyun verisi.
- `crates/blz-ui`: Leptos ile yazılmış arayüz (WebAssembly'ye derlenir).
- `crates/blz-tools`: veri güncelleme ve denetim komutları.
- `src-tauri`: Windows istemcisi, kart okuma ve oyun içi overlay.

## Geliştirme ve Çalıştırma

İlk kurulum (bir kez):

```powershell
rustup target add wasm32-unknown-unknown
cargo install --locked trunk
cargo install --locked tauri-cli --version "^2"
```

Çalıştırma:

```powershell
cargo tauri dev
```

## Yama Sonrası Veri Güncelleme

Eşya, şampiyon ve eklenti verisi `crates/blz-core/data/` altındadır ve Riot Data Dragon ile CommunityDragon'dan üretilir:

```powershell
cargo run --release -p blz-tools -- data-update
```

Yeni çıkan şampiyonlar genel rol bilgisiyle çalışır; ayrıntılı profil için `crates/blz-core/src/data/champions.rs` tablosuna satır ekle. Diğer denetim komutları `scripts/LOCAL-AUDIT.md` içindedir.

## Testler ve Derleme

```powershell
cargo test -p blz-core -p blz-ui -p blz-tools
# Windows PowerShell ile önce sentetik OCR test görsellerini üret
./scripts/render-ocr-fixtures.ps1
cargo test -p blz-client
cargo tauri build
```

`blz-client` yalnızca Windows'ta derlenir.

## Yasal

BLZ Tactician, Riot Games tarafından onaylanmamıştır ve Riot Games'in ya da League of Legends'ın yapımında veya yönetiminde resmî olarak yer alan kişilerin görüşlerini yansıtmaz. League of Legends ve Riot Games, Riot Games, Inc. şirketinin ticari markaları ya da tescilli ticari markalarıdır.
