# BLZ 6.14 yerel denetimi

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
