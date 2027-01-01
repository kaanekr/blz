# BLZ 6.14 yerel denetimi

## Windows OCR regresyon testi

Windows'ta PowerShell 7 ve Türkçe OCR paketiyle depo kökünden çalıştırın. Test verileri sentetiktir. Ekran görüntüsü veya çalışan oyun gerekmez.

```powershell
pwsh -NoProfile -File scripts/render-ocr-fixtures.ps1
cargo test --manifest-path src-tauri/Cargo.toml --release --lib -- --nocapture
```

İlk komut üç ve dört kartlı 720p, 1080p ve 1440p karelerini src-tauri/target/ocr-fixtures dizinine yazar. İkinci komut gerçek WinRT okuyucusunu bu karelerle sınar. PROBE süresi yalnızca bellekteki başlık şeridinin taramasını kapsar. WINRT_SYNTHETIC süresi masaüstü yakalama ve bekleme sürelerini içermez.

Gerçek maçta ayrıca Alt+Tab, BLZ overlay odağı, hızlı seçim, yenileme, bağlantı kesintisi ve F9 kontrol edilmeli. Bağlantı uyarısı varken puanlar son bilinen maç durumuna dayanır.

## Karar motoru

Depo kökünde Rust ile çalıştırın; Node.js gerekmez. Bu kontroller oyun istemcisi veya model bağlantısı gerektirmez.

```sh
cargo test -p blz-core
cargo run --release -p blz-tools -- paired-audit --pilot
cargo run --release -p blz-tools -- check-pairs --pilot
cargo run --release -p blz-tools -- extra-validation
cargo run --release -p blz-tools -- paired-audit
cargo run --release -p blz-tools -- check-pairs
```

Ön test 100, tam test 100.000 senaryo üretir. Her çiftte zırh, büyü direnci, takım koruması, eşya tercihi veya kart sırası değiştirilir. Bazı yapay kart teklifleri oyunda çıkmayabilir. Sonuçlar gerçek maç kazanma olasılığını ölçmez.

Kayıtlar Git dışında tutulan `.blz-audit/` klasörüne yazılır. Araç mevcut JSONL dosyasının üzerine yazmaz. Yeni motoru önceki koşuyla kıyaslamak için aynı klasörde `paired-audit --final` ve ardından `check-pairs --final` çalıştırın. Bağımsız okuyucu dosya özetlerini ve kaydedilen girdileri karşılaştırır. Tek koşuda sürümler arasındaki değişim ölçülmez. `--fresh` ayrı zaman damgalı ham çıktı oluşturur.

Komutların listesi için `cargo run -p blz-tools` yazın. `--root <dizin>` çıktıları (ve `data-update` gibi üreticilerde veriyi) başka bir depo köküne yönlendirir. Motor, oyun verisini derleme sırasında içine alır; veri değiştiyse denetimler yeniden derlenen araçla çalışır.

## Veri üretimi ve diğer denetimler

Üreticiler `crates/blz-core/data/` altına yazar. Komutların başında `cargo run --release -p blz-tools --` vardır.

- `data-update`: her LoL yamasından sonra Data Dragon ve CommunityDragon'dan eşya, şampiyon, eklenti ve yetenek metinlerini indirir. `--from <dizin>` ağ yerine `<dizin>/<sunucu>/<yol>` dosyalarını okur.
- `audit`: bütün şampiyonların OP.GG Şamata verisini indirir, `augment-seen.json` dosyasını günceller ve motorun elediği eklentileri denetler. Şüpheli kural varsa hata koduyla çıkar. `--no-fetch` son indirilen `.blz-audit/opgg.json` dosyasını kullanır.
- `audit-ten` (`--report` ile `dist/10-sampiyon-v6.2.html`), `audit-combat`: V5 puan denetimleri.
- `combat-preview`: `dist/Prizmatikler-v6.html` önizlemesini yazar. Sonuçlar önceden hesaplandığı için şampiyonlar komutta seçilir: `--champ kalista --champ jinx` (verilmezse Kalista).
- `sync-live-v5`: yerel `../Test/samata-v5` (ya da `--src <dizin>`) verisini aktarır. Motor kodu artık JS'den aktarılmaz; kaynak motordaki değişiklikler `crates/blz-core/src/engine/v5` altına elle taşınır.

## İsteğe bağlı yerel girdiler

- `extra-validation` dört kart, eşya istatistikleri, mana dönüşümü ve ulti etkileşimlerini kontrol eder.
- `archive-crosscheck <input.json>` yerel PlayARAM dışa aktarımındaki `games[].rows[]` kayıtlarında sayısal `champion`, `enemies` ve `augments` alanlarını kullanır. Erken oyun varsayımıyla seçilen kartları aynı nadirlikteki kartlarla karşılaştırır. Gerçek teklifler bilinmez. Kişisel kayıtları depoya eklemeyin.
- `duel-data <meraki_champions.json>` karşılaştırma verisini, `ultimate-data <meraki_champions.json>` ulti profillerini yeniden üretir. Birlikte gelen Meraki 25.08 verisi tarihsel bir tahmindir. Eksik formüller atlanır.
- 17.300 senaryolu test için `offline-audit` (`--pilot` ile 100), ardından `audit-crosscheck` kullanılır. Önceki koşuyla kıyaslamak için `.blz-audit/audit-next-17300.json` dosyasını kopyalayıp iki komuta da `--compare <kopya>` verin.
- `paired-audit --drift <önceki.jsonl>` yeni bir kayıt yazmadan rakip fiziksel hasar payını önceki koşunun JSONL dosyasıyla karşılaştırır.
