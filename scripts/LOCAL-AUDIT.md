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

Depo kökünde Node.js ile çalıştırın. Bağımlılıklar kurulduktan sonra bu kontroller oyun istemcisi veya model bağlantısı gerektirmez.

```sh
npm ci
npm test
npm run build
node scripts/paired-audit.cjs --pilot
node scripts/check-pairs.cjs --pilot
node scripts/extra-validation.cjs
node scripts/paired-audit.cjs
node scripts/check-pairs.cjs
```

Ön test 100, tam test 100.000 senaryo üretir. Her çiftte zırh, büyü direnci, takım koruması, eşya tercihi veya kart sırası değiştirilir. Bazı yapay kart teklifleri oyunda çıkmayabilir. Sonuçlar gerçek maç kazanma olasılığını ölçmez.

Kayıtlar Git dışında tutulan `.blz-audit/` klasörüne yazılır. Betik mevcut JSONL dosyasının üzerine yazmaz. Yeni motoru önceki koşuyla kıyaslamak için aynı klasörde `node scripts/paired-audit.cjs --final` ve ardından `node scripts/check-pairs.cjs --final` çalıştırın. Bağımsız okuyucu dosya özetlerini ve kaydedilen girdileri karşılaştırır. Tek koşuda sürümler arasındaki değişim ölçülmez. `--fresh` ayrı zaman damgalı ham çıktı oluşturur.

## İsteğe bağlı yerel girdiler

- `scripts/extra-validation.cjs` dört kart, eşya istatistikleri, mana dönüşümü ve ulti etkileşimlerini kontrol eder.
- `node scripts/archive-crosscheck.cjs <input.json>` yerel PlayARAM dışa aktarımındaki `games[].rows[]` kayıtlarında sayısal `champion`, `enemies` ve `augments` alanlarını kullanır. Erken oyun varsayımıyla seçilen kartları aynı nadirlikteki kartlarla karşılaştırır. Gerçek teklifler bilinmez. Kişisel kayıtları depoya eklemeyin.
- `node scripts/duel-data.cjs <meraki_champions.json>` karşılaştırma verisini yeniden üretir. Birlikte gelen Meraki 25.08 verisi tarihsel bir tahmindir. Eksik formüller atlanır.
- Eski 17.300 senaryolu test için `node scripts/offline-audit.cjs` kullanılır. `--old`, `scripts/audit-crosscheck.cjs` ve eşleştirilmiş testin `--drift` seçeneği için 6.12 kaynaklarını içeren yerel `.blz-audit/baseline612/src` kopyası gerekir. Önce eski ve güncel çıktıları üretin.
