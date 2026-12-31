use crate::models::{AugmentCatalogEntry, OcrCardDetection};

/// Kart başlıkları ekranın ortasına yakın tek bir satırdadır; yalnızca bu bant okunur.
pub const BAND_X: (f64, f64) = (0.08, 0.92);
pub const BAND_Y_AUTO: (f64, f64) = (0.36, 0.58);
pub const BAND_Y_MANUAL: (f64, f64) = (0.25, 0.70);

/// Sıkışık BGRA görüntü.
pub struct Image {
    pub bgra: Vec<u8>,
    pub w: u32,
    pub h: u32,
}

/// Bir satırda yan yana duran kelime grubu; koordinatlar pencereye oranlıdır.
#[derive(Debug, Clone)]
pub struct Segment {
    pub text: String,
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
    pub y1: f64,
}

impl Segment {
    fn cx(&self) -> f64 {
        (self.x0 + self.x1) / 2.0
    }
    fn cy(&self) -> f64 {
        (self.y0 + self.y1) / 2.0
    }
}

impl Image {
    pub fn crop(&self, x: (f64, f64), y: (f64, f64)) -> Image {
        let px = |r: f64, size: u32| ((r.clamp(0.0, 1.0) * size as f64) as u32).min(size);
        let (x0, x1) = (px(x.0, self.w), px(x.1, self.w));
        let (y0, y1) = (px(y.0, self.h), px(y.1, self.h));
        let mut bgra = Vec::with_capacity(((x1 - x0) * (y1 - y0) * 4) as usize);
        for row in y0..y1 {
            let start = ((row * self.w + x0) * 4) as usize;
            bgra.extend_from_slice(&self.bgra[start..start + ((x1 - x0) * 4) as usize]);
        }
        Image { bgra, w: x1 - x0, h: y1 - y0 }
    }

    /// Çift doğrusal büyütme; WinRT küçük punto başlıkları bu sayede ayırır.
    pub fn scale(&self, factor: f64) -> Image {
        if factor <= 1.01 || self.w < 2 || self.h < 2 {
            return Image { bgra: self.bgra.clone(), w: self.w, h: self.h };
        }
        let (w, h) = ((self.w as f64 * factor) as u32, (self.h as f64 * factor) as u32);
        let mut bgra = Vec::with_capacity((w * h * 4) as usize);
        let step = (256.0 / factor) as u32;
        for y in 0..h {
            let sy = (y * step).min((self.h - 1) * 256 - 1);
            let (y0, fy) = (sy >> 8, sy & 255);
            for x in 0..w {
                let sx = (x * step).min((self.w - 1) * 256 - 1);
                let (x0, fx) = (sx >> 8, sx & 255);
                let i = ((y0 * self.w + x0) * 4) as usize;
                let j = i + (self.w * 4) as usize;
                for c in 0..4 {
                    let top = self.bgra[i + c] as u32 * (256 - fx) + self.bgra[i + 4 + c] as u32 * fx;
                    let low = self.bgra[j + c] as u32 * (256 - fx) + self.bgra[j + 4 + c] as u32 * fx;
                    bgra.push(((top * (256 - fy) + low * fy) >> 16) as u8);
                }
            }
        }
        Image { bgra, w, h }
    }

    /// Gri tona çevirip açık yazıyı koyu kart zemininden ayırır.
    pub fn boost_contrast(&mut self) {
        for px in self.bgra.chunks_exact_mut(4) {
            let lum = 0.114 * px[0] as f32 + 0.587 * px[1] as f32 + 0.299 * px[2] as f32;
            let v = ((lum - 110.0) * 2.1 + 128.0).clamp(0.0, 255.0) as u8;
            px.copy_from_slice(&[v, v, v, 255]);
        }
    }
}

/// Normalizes Turkish/English text for resilient OCR fuzzy matching.
/// Maps Latin diacritics & common EN-OCR misreads of Turkish letters (e.g. `YaÉ11` -> `yaeii`)
/// without splitting words on accented characters.
pub fn normalize_text(input: &str) -> String {
    input
        .chars()
        .map(|c| match c {
            'İ' | 'I' | 'ı' | 'Í' | 'í' | 'Ì' | 'ì' | 'Î' | 'î' | 'Ï' | 'ï' => 'i',
            'Ş' | 'ş' => 's',
            'Ğ' | 'ğ' => 'g',
            'Ü' | 'ü' | 'Ú' | 'ú' | 'Ù' | 'ù' | 'Û' | 'û' => 'u',
            'Ö' | 'ö' | 'Ó' | 'ó' | 'Ò' | 'ò' | 'Ô' | 'ô' => 'o',
            'Ç' | 'ç' => 'c',
            'É' | 'é' | 'È' | 'è' | 'Ê' | 'ê' | 'Ë' | 'ë' => 'e',
            'Á' | 'á' | 'À' | 'à' | 'Â' | 'â' | 'Ä' | 'ä' => 'a',
            '1' | '|' => 'i',
            '0' => 'o',
            other => other.to_ascii_lowercase(),
        })
        .map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn levenshtein(a: &str, b: &str) -> usize {
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let m = a_chars.len();
    let n = b_chars.len();
    if m == 0 {
        return n;
    }
    if n == 0 {
        return m;
    }
    let mut prev: Vec<usize> = (0..=n).collect();
    let mut curr = vec![0usize; n + 1];
    for i in 1..=m {
        curr[0] = i;
        for j in 1..=n {
            let cost = usize::from(a_chars[i - 1] != b_chars[j - 1]);
            curr[j] = (prev[j] + 1).min(curr[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[n]
}

/// Taramada her seferinde yeniden hesaplanmasın diye adları önceden sadeleştirilmiş katalog.
#[derive(Default)]
pub struct CardIndex {
    /// (boşluksuz sade ad, id, Türkçe ad)
    names: Vec<(String, i64, String)>,
}

fn compact(text: &str) -> String {
    normalize_text(text).replace(' ', "")
}

impl CardIndex {
    pub fn new(catalog: &[AugmentCatalogEntry]) -> Self {
        let mut names = Vec::with_capacity(catalog.len() * 2);
        for e in catalog {
            let (tr, en) = (compact(&e.name_tr), compact(&e.name_en));
            if en.len() >= 3 && en != tr {
                names.push((en, e.id, e.name_tr.clone()));
            }
            if tr.len() >= 3 {
                names.push((tr, e.id, e.name_tr.clone()));
            }
        }
        Self { names }
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    /// Metnin tamamı bir kart adına benzemeli; açıklama içinde geçen ad sayılmaz.
    pub fn find(&self, text: &str) -> Option<(i64, &str, f64)> {
        let seen = compact(text);
        if seen.len() < 3 {
            return None;
        }
        let mut best: Option<(i64, &str, f64)> = None;
        for (name, id, label) in &self.names {
            let longest = name.len().max(seen.len());
            if name.len().abs_diff(seen.len()) * 4 > longest {
                continue;
            }
            let score = 1.0 - levenshtein(&seen, name) as f64 / longest as f64;
            // Kısa adlarda tek harf farkı bile başka bir karttır.
            let needed = match name.len() {
                0..=4 => 1.0,
                5..=7 => 0.8,
                _ => 0.75,
            };
            if score >= needed && best.map_or(true, |b| score > b.2) {
                best = Some((*id, label, score));
            }
        }
        best
    }
}

/// Kart ekranı soldan sağa simetriktir: ortada bir kart, iki yanda eşit uzaklıkta birer kart.
/// Bu şart, mağaza gibi eşya adı dolu ekranların kart sanılmasını önler.
fn slot_of(cx: f64) -> Option<usize> {
    let off = cx - 0.5;
    match off.abs() {
        d if d <= 0.045 => Some(1),
        d if (0.15..=0.32).contains(&d) => Some(if off < 0.0 { 0 } else { 2 }),
        _ => None,
    }
}

/// 32 yeteneğe bağlı eklenti (Pentakill #3170-#3173 sabit tuş olduğu için hariç).
pub const SPELL_BOUND_IDS: &[i64] = &[
    1067, 2054, 2055, 2062, 2064, 2065, 2072, 2073, 2076, 2077, 2078, 2096, 2100, 2111, 2116,
    2123, 2125, 2126, 2129, 2133, 2135, 2136, 2138, 2144, 3053, 3060, 3075, 3085, 3088, 3123,
    3149, 3159,
];

pub fn needs_bound_slot(id: i64) -> bool {
    SPELL_BOUND_IDS.contains(&id)
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AbilitySlotName {
    pub slot: String,
    pub name_tr: String,
    pub name_en: String,
}

#[derive(Debug, Clone, Default)]
pub struct AbilityIndex {
    entries: Vec<AbilitySlotName>,
}

impl AbilityIndex {
    pub fn new(entries: Vec<AbilitySlotName>) -> Self {
        Self { entries }
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Kart başlığının hemen altındaki açıklama gövdesinin oranlı penceresini döner.
pub fn body_crop_rect(center_x: f64, title_y: f64) -> ((f64, f64), (f64, f64)) {
    let x0 = (center_x - 0.105).clamp(0.0, 1.0);
    let x1 = (center_x + 0.105).clamp(x0 + 0.01, 1.0);
    let y0 = (title_y + 0.03).clamp(0.0, 1.0);
    let y1 = (title_y + 0.24).clamp(y0 + 0.01, 1.0);
    ((x0, x1), (y0, y1))
}

pub const BODY_FINGERPRINT_HAMMING_THRESHOLD: u32 = 10;

/// Kart açıklama bölgesinden düşük maliyetli 64-bit görsel parmak izi (9x8 dHash) üretir.
/// Küçük parlama/animasyon gürültülerine karşı dayanıklıdır; metin değiştiğinde Hamming mesafesi yükselir.
pub fn body_visual_fingerprint(full_window: &Image, center_x: f64, title_y: f64) -> u64 {
    if full_window.w < 9 || full_window.h < 8 {
        return 0;
    }
    let (x_rect, y_rect) = body_crop_rect(center_x, title_y);
    let crop = full_window.crop(x_rect, y_rect);
    if crop.w < 9 || crop.h < 8 {
        return 0;
    }
    let mut grid = [[0.0_f64; 9]; 8];
    for r in 0..8usize {
        let y0 = (r * crop.h as usize) / 8;
        let y1 = (((r + 1) * crop.h as usize) / 8).max(y0 + 1).min(crop.h as usize);
        for c in 0..9usize {
            let x0 = (c * crop.w as usize) / 9;
            let x1 = (((c + 1) * crop.w as usize) / 9).max(x0 + 1).min(crop.w as usize);
            let mut sum = 0.0_f64;
            let mut count = 0usize;
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = (y * crop.w as usize + x) * 4;
                    let lum = 0.114 * crop.bgra[i] as f64
                        + 0.587 * crop.bgra[i + 1] as f64
                        + 0.299 * crop.bgra[i + 2] as f64;
                    sum += lum;
                    count += 1;
                }
            }
            grid[r][c] = if count > 0 { sum / count as f64 } else { 0.0 };
        }
    }
    let mut hash = 0u64;
    for r in 0..8usize {
        for c in 0..8usize {
            if grid[r][c] > grid[r][c + 1] {
                hash |= 1u64 << (r * 8 + c);
            }
        }
    }
    hash
}

pub fn fingerprint_changed(prev: Option<u64>, next: Option<u64>) -> bool {
    match (prev, next) {
        (Some(a), Some(b)) => (a ^ b).count_ones() >= BODY_FINGERPRINT_HAMMING_THRESHOLD,
        _ => false,
    }
}

pub fn is_valid_cached_bound(card: &OcrCardDetection) -> bool {
    card.body_text.as_deref().is_some_and(|t| !t.trim().is_empty())
        && card.bound_slot.as_deref().is_some_and(|s| matches!(s, "Q" | "W" | "E" | "R"))
        && card.bound_confidence.is_some_and(|c| c >= 0.78)
}

fn best_phrase_score(body_words: &[&str], candidate: &str) -> f64 {
    let norm = normalize_text(candidate);
    if norm.len() < 2 {
        return 0.0;
    }
    let cand_words: Vec<&str> = norm.split_whitespace().collect();
    if cand_words.is_empty() || body_words.len() < cand_words.len() {
        return 0.0;
    }
    let cand_compact = cand_words.join("");
    let mut best = 0.0_f64;
    for win in body_words.windows(cand_words.len()) {
        let win_compact = win.join("");
        let longest = cand_compact.len().max(win_compact.len());
        if longest == 0 {
            continue;
        }
        let dist = levenshtein(&win_compact, &cand_compact);
        let score = 1.0 - dist as f64 / longest as f64;
        if score > best {
            best = score;
        }
    }
    best
}

/// Gövde metninden aktif şampiyonun Q/W/E/R yeteneğini güvenli biçimde eşler.
/// Güven >= 0.78 ve ikinci adaydan >= 0.10 açık ara yüksek değilse `None` döner (yanlış tuş atamaz).
pub fn match_bound_slot(body_text: &str, index: &AbilityIndex) -> (Option<String>, f64, &'static str) {
    let body_norm = normalize_text(body_text);
    if body_norm.len() < 3 || index.entries.is_empty() {
        return (None, 0.0, "unknown");
    }
    let body_words: Vec<&str> = body_norm.split_whitespace().collect();
    let mut scored: Vec<(String, f64)> = Vec::new();
    for entry in &index.entries {
        let s_tr = best_phrase_score(&body_words, &entry.name_tr);
        let s_en = best_phrase_score(&body_words, &entry.name_en);
        let best = s_tr.max(s_en);
        let min_len = entry.name_tr.len().min(entry.name_en.len());
        let adjusted = if min_len <= 4 && best < 0.99 { 0.0 } else { best };
        scored.push((entry.slot.clone(), (adjusted * 100.0).round() / 100.0));
    }
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    let top = &scored[0];
    let second = scored.get(1).map(|x| x.1).unwrap_or(0.0);
    if top.1 >= 0.78 && (top.1 - second) >= 0.10 {
        (Some(top.0.clone()), top.1, "ocr")
    } else {
        (None, top.1, "unknown")
    }
}

/// Okunan yazılardan kart başlıklarını bulur. `need`: en az kaç kart tanınmalı.
pub fn find_cards(segments: &[Segment], index: &CardIndex, need: usize) -> Vec<OcrCardDetection> {
    let mut hits: Vec<OcrCardDetection> = Vec::new();
    let mut strays: Vec<f64> = Vec::new();
    for (i, seg) in segments.iter().enumerate() {
        let slot = slot_of(seg.cx()).unwrap_or(usize::MAX);
        let mut text = seg.text.clone();
        let mut found = index.find(&text);
        // Uzun adlar iki satıra bölünür: hemen alttaki satırla birlikte de dene.
        let height = seg.y1 - seg.y0;
        let below = segments.iter().enumerate().find(|(j, s)| {
            *j != i && (s.cx() - seg.cx()).abs() < 0.03 && s.y0 > seg.cy() && s.y0 - seg.y1 < height
        });
        if let Some((_, next)) = below {
            let joined = format!("{} {}", seg.text, next.text);
            if let Some(hit) = index.find(&joined) {
                // "Nitelik Üstüne Nitelik" daha uzun bir adın ilk satırı da olabilir.
                if found.map_or(true, |f| hit.2 > f.2 - 0.05) {
                    found = Some(hit);
                    text = joined;
                }
            }
        }
        if let Some((id, name, confidence)) = found {
            hits.push(OcrCardDetection {
                slot_index: slot,
                raw_text: text,
                matched_id: Some(id),
                matched_name: Some(name.to_string()),
                confidence: (confidence * 100.0).round() / 100.0,
                center_x: seg.cx(),
                title_y: seg.cy(),
                ..Default::default()
            });
        }
    }

    // Dörtlü dizilimde merkezler ekran ortasından ±0.5 ve ±1.5 kart aralığındadır.
    // Mağaza satırlarını elemek için en az üç farklı başlık ve eşit aralık ara.
    for edge in &hits {
        let pitch = (edge.center_x - 0.5).abs() / 1.5;
        if !(0.155..=0.26).contains(&pitch) { continue; }
        let row: Vec<_> = hits.iter().filter(|h| (h.title_y - edge.title_y).abs() < 0.025).collect();
        if !(need.max(3)..=4).contains(&row.len()) { continue; }
        let mut cards = Vec::new();
        for slot in 0..4 {
            let center_x = 0.5 + (slot as f64 - 1.5) * pitch;
            let mut card = row.iter().find(|h| (h.center_x - center_x).abs() < 0.022)
                .map(|h| (**h).clone()).unwrap_or_else(|| OcrCardDetection {
                    center_x, title_y: edge.title_y, ..Default::default()
                });
            card.slot_index = slot;
            cards.push(card);
        }
        let ids: std::collections::HashSet<_> = cards.iter().filter_map(|c| c.matched_id).collect();
        if ids.len() == row.len() { return cards; }
    }
    hits.retain(|h| {
        if h.slot_index == usize::MAX { strays.push(h.title_y); return false; }
        true
    });
    // Başlıklar aynı satırdadır: en çok kartı toplayan satırı seç.
    let mut best: Vec<OcrCardDetection> = Vec::new();
    for anchor in &hits {
        let mut row: Vec<OcrCardDetection> = Vec::new();
        for slot in 0..3 {
            let card = hits
                .iter()
                .filter(|h| h.slot_index == slot && (h.title_y - anchor.title_y).abs() < 0.025)
                .max_by(|a, b| a.confidence.total_cmp(&b.confidence));
            row.extend(card.cloned());
        }
        // Aynı hizada üçten fazla ad varsa bu bir kart ekranı değil, listedir (mağaza gibi).
        let level = |y: f64| (y - anchor.title_y).abs() < 0.012;
        let aligned = hits.iter().filter(|h| level(h.title_y)).count() + strays.iter().filter(|y| level(**y)).count();
        if aligned > row.len() {
            continue;
        }
        let side = |slot: usize| row.iter().find(|c| c.slot_index == slot).map(|c| (c.center_x - 0.5).abs());
        if let (Some(l), Some(r)) = (side(0), side(2)) {
            if (l - r).abs() > 0.03 {
                continue;
            }
        }
        let weight = |r: &[OcrCardDetection]| r.iter().map(|c| c.confidence).sum::<f64>();
        if weight(&row) > weight(&best) {
            best = row;
        }
    }
    if best.len() < need.max(1) {
        return Vec::new();
    }

    // Tanınmayan kart da yerinde gösterilsin; kullanıcı eksik okunduğunu görür.
    let title_y = best[0].title_y;
    let pitch = best
        .iter()
        .find(|c| c.slot_index != 1)
        .map_or(0.25, |c| (c.center_x - 0.5).abs());
    for slot in 0..3 {
        if best.iter().any(|c| c.slot_index == slot) {
            continue;
        }
        let center_x = 0.5 + (slot as f64 - 1.0) * pitch;
        let raw_text = segments
            .iter()
            .find(|s| (s.cx() - center_x).abs() < 0.05 && (s.cy() - title_y).abs() < 0.025)
            .map(|s| s.text.clone())
            .unwrap_or_default();
        best.push(OcrCardDetection { slot_index: slot, raw_text, center_x, title_y, ..Default::default() });
    }
    best.sort_by_key(|c| c.slot_index);
    best
}

#[cfg(target_os = "windows")]
pub mod engine {
    use super::*;
    use windows::core::HSTRING;
    use windows::Globalization::Language;
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::DataWriter;
    use windows::Win32::Foundation::{HWND, POINT, RECT};
    use windows::Win32::Graphics::Gdi::{
        BitBlt, ClientToScreen, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject,
        GetDC, GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
        DIB_RGB_COLORS, SRCCOPY,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GetClientRect, GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN,
    };

    /// Fiziksel piksel cinsinden ekran dikdörtgeni.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Area {
        pub x: i32,
        pub y: i32,
        pub w: i32,
        pub h: i32,
    }

    pub fn game_window() -> Option<HWND> {
        let title = HSTRING::from("League of Legends (TM) Client");
        unsafe { FindWindowW(None, &title) }.ok().filter(|h| !h.is_invalid())
    }

    pub fn game_area(hwnd: HWND) -> Option<Area> {
        let mut rect = RECT::default();
        let mut origin = POINT::default();
        unsafe {
            GetClientRect(hwnd, &mut rect).ok()?;
            if !ClientToScreen(hwnd, &mut origin).as_bool() {
                return None;
            }
        }
        (rect.right > 320 && rect.bottom > 240)
            .then_some(Area { x: origin.x, y: origin.y, w: rect.right, h: rect.bottom })
    }

    pub fn primary_screen() -> Area {
        unsafe { Area { x: 0, y: 0, w: GetSystemMetrics(SM_CXSCREEN), h: GetSystemMetrics(SM_CYSCREEN) } }
    }

    fn is_black(bgra: &[u8]) -> bool {
        bgra.chunks_exact(4).step_by(64).all(|p| p[0] as u16 + p[1] as u16 + (p[2] as u16) < 18)
    }

    /// DirectX penceresinin kendi DC'si siyah döner; bu yüzden masaüstünün birleşik görüntüsü okunur.
    pub fn capture(area: Area) -> Result<Image, String> {
        unsafe {
            let screen = GetDC(None);
            if screen.is_invalid() {
                return Err("Ekran görüntüsü alınamadı.".to_string());
            }
            let mem = CreateCompatibleDC(screen);
            let bitmap = CreateCompatibleBitmap(screen, area.w, area.h);
            let old = SelectObject(mem, bitmap);
            let copied = BitBlt(mem, 0, 0, area.w, area.h, screen, area.x, area.y, SRCCOPY).is_ok();
            SelectObject(mem, old);

            let mut info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: area.w,
                    biHeight: -area.h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bgra = vec![0u8; area.w as usize * area.h as usize * 4];
            let rows = if copied {
                GetDIBits(mem, bitmap, 0, area.h as u32, Some(bgra.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS)
            } else {
                0
            };
            let _ = DeleteObject(bitmap);
            let _ = DeleteDC(mem);
            ReleaseDC(None, screen);

            if rows == 0 {
                return Err("Ekran görüntüsü alınamadı.".to_string());
            }
            if is_black(&bgra) {
                return Err("Görüntü tamamen siyah. LoL video ayarlarında pencere modunu Çerçevesiz yap.".to_string());
            }
            Ok(Image { bgra, w: area.w as u32, h: area.h as u32 })
        }
    }

    pub struct Reader {
        ocr: OcrEngine,
        max_dim: f64,
    }

    impl Reader {
        pub fn new() -> Result<Self, String> {
            let ocr = Language::CreateLanguage(&HSTRING::from("tr"))
                .and_then(|lang| OcrEngine::TryCreateFromLanguage(&lang))
                .or_else(|_| OcrEngine::TryCreateFromUserProfileLanguages())
                .map_err(|_| "Windows OCR başlatılamadı. Windows dil ayarlarından Türkçe OCR paketini kur.".to_string())?;
            let max_dim = OcrEngine::MaxImageDimension().unwrap_or(2600) as f64;
            Ok(Self { ocr, max_dim })
        }

        /// Kelimeleri okur ve satır içindeki büyük boşluklardan böler: WinRT yan yana
        /// duran üç kart başlığını tek satır sayabiliyor. Koordinatlar görüntüye oranlıdır.
        fn read(&self, image: &Image) -> windows::core::Result<Vec<Segment>> {
            let writer = DataWriter::new()?;
            writer.WriteBytes(&image.bgra)?;
            let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
                &writer.DetachBuffer()?,
                BitmapPixelFormat::Bgra8,
                image.w as i32,
                image.h as i32,
            )?;
            let result = self.ocr.RecognizeAsync(&bitmap)?.get()?;
            let (w, h) = (image.w as f64, image.h as f64);
            let mut out: Vec<Segment> = Vec::new();
            for line in result.Lines()? {
                let mut open = false;
                let mut last_end = 0.0;
                for word in line.Words()? {
                    let r = word.BoundingRect()?;
                    let (x, y) = (r.X as f64, r.Y as f64);
                    let (end, bottom) = (x + r.Width as f64, y + r.Height as f64);
                    let text = word.Text()?.to_string();
                    if open && x - last_end < 1.5 * r.Height as f64 {
                        let seg = out.last_mut().unwrap();
                        seg.text.push(' ');
                        seg.text.push_str(&text);
                        seg.x1 = end / w;
                        seg.y0 = seg.y0.min(y / h);
                        seg.y1 = seg.y1.max(bottom / h);
                    } else {
                        out.push(Segment { text, x0: x / w, x1: end / w, y0: y / h, y1: bottom / h });
                        open = true;
                    }
                    last_end = end;
                }
            }
            Ok(out)
        }

        /// Pencerenin verilen bölgesini okur; koordinatlar pencereye oranlı döner.
        pub fn read_region(&self, crop: &Image, x: (f64, f64), y: (f64, f64), scale: f64) -> Result<Vec<Segment>, String> {
            let limit = self.max_dim / crop.w.max(crop.h).max(1) as f64;
            let scaled = crop.scale(scale.min(limit));
            let mut segments = self.read(&scaled).map_err(|e| format!("OCR hatası: {e}"))?;
            for s in &mut segments {
                s.x0 = x.0 + s.x0 * (x.1 - x.0);
                s.x1 = x.0 + s.x1 * (x.1 - x.0);
                s.y0 = y.0 + s.y0 * (y.1 - y.0);
                s.y1 = y.0 + s.y1 * (y.1 - y.0);
            }
            Ok(segments)
        }

        /// `band`: pencerenin `BAND_X` x `band_y` bölgesinin görüntüsü.
        pub fn read_cards(
            &self,
            band: &Image,
            band_y: (f64, f64),
            index: &CardIndex,
            need: usize,
        ) -> Result<Vec<OcrCardDetection>, String> {
            let window_h = band.h as f64 / (band_y.1 - band_y.0);
            // 1440p ve üstü olduğu gibi okunur; küçük pencerelerde yazı büyütülmeden seçilmiyor.
            let scale = if window_h >= 1300.0 { 1.0 } else { (1800.0 / window_h).min(2.5) };
            let mut cards = find_cards(&self.read_region(band, BAND_X, band_y, scale)?, index, need);

            // Okunamayan kartı yakından ve yüksek kontrastla bir kez daha dene.
            let half = if cards.len() == 4 { (cards[3].center_x - cards[0].center_x) * 0.15 } else { 0.105 };
            for card in cards.iter_mut().filter(|c| c.matched_id.is_none()) {
                let x = ((card.center_x - half).max(0.0), (card.center_x + half).min(1.0));
                let y = (card.title_y - 0.03, card.title_y + 0.05);
                let rel = |r: (f64, f64), b: (f64, f64)| ((r.0 - b.0) / (b.1 - b.0), (r.1 - b.0) / (b.1 - b.0));
                let mut crop = band.crop(rel(x, BAND_X), rel(y, band_y));
                crop.boost_contrast();
                let mut segments = self.read_region(&crop, (0.0, 1.0), (0.0, 1.0), scale * 1.6)?;
                segments.sort_by(|a, b| a.y0.total_cmp(&b.y0));
                let texts: Vec<&str> = segments.iter().map(|s| s.text.as_str()).collect();
                let tries = (0..texts.len()).flat_map(|i| {
                    let pair = texts.get(i + 1).map(|next| format!("{} {}", texts[i], next));
                    std::iter::once(texts[i].to_string()).chain(pair)
                });
                let best = tries
                    .filter_map(|t| index.find(&t).map(|hit| (t, hit)))
                    .max_by(|a, b| a.1 .2.total_cmp(&b.1 .2));
                if let Some((text, (id, name, confidence))) = best {
                    card.raw_text = text;
                    card.matched_id = Some(id);
                    card.matched_name = Some(name.to_string());
                    card.confidence = (confidence * 100.0).round() / 100.0;
                } else if card.raw_text.is_empty() {
                    card.raw_text = texts.first().map(|t| t.to_string()).unwrap_or_default();
                }
            }
            Ok(cards)
        }

        /// Yalnızca `needs_bound_slot` şartını sağlayan kartların açıklama gövdesini okur.
        /// Toplam işlem süresini (milisaniye) döner.
        pub fn read_bound_slots(
            &self,
            full_window: &Image,
            cards: &mut [OcrCardDetection],
            ability_index: &AbilityIndex,
        ) -> Result<u128, String> {
            let start = std::time::Instant::now();
            let scale = if full_window.h >= 1300 {
                1.0
            } else {
                (1800.0 / full_window.h.max(1) as f64).min(2.5)
            };
            for card in cards.iter_mut() {
                if !card.matched_id.is_some_and(needs_bound_slot) || is_valid_cached_bound(card) {
                    continue;
                }
                let fp = body_visual_fingerprint(full_window, card.center_x, card.title_y);
                let (x_rect, y_rect) = body_crop_rect(card.center_x, card.title_y);
                let mut crop = full_window.crop(x_rect, y_rect);
                crop.boost_contrast();
                let mut segments = self.read_region(&crop, (0.0, 1.0), (0.0, 1.0), scale * 1.4)?;
                segments.sort_by(|a, b| a.y0.total_cmp(&b.y0));
                let body_text = segments
                    .iter()
                    .map(|s| s.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                let (slot, conf, source) = match_bound_slot(&body_text, ability_index);
                card.body_fingerprint = Some(fp);
                card.body_text = Some(body_text);
                card.bound_slot = slot;
                card.bound_confidence = Some(conf);
                card.bound_source = Some(source.to_string());
            }
            Ok(start.elapsed().as_millis())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: i64, tr: &str, en: &str) -> AugmentCatalogEntry {
        AugmentCatalogEntry {
            id,
            api_name: String::new(),
            name_tr: tr.to_string(),
            name_en: en.to_string(),
            desc_tr: String::new(),
            tier: String::new(),
            icon_url: String::new(),
        }
    }

    fn index() -> CardIndex {
        CardIndex::new(&[
            entry(1, "Mücevherli Eldiven", "Jeweled Gauntlet"),
            entry(2, "Yağlı Ekmek", "Bread and Butter"),
            entry(3, "Omega", "Omega"),
            entry(4, "Omega Vuruşu", "Omega Strike"),
            entry(5, "Arş Hükümdarı'nın Güvencesi", "Reverie"),
        ])
    }

    fn seg(text: &str, cx: f64, y: f64) -> Segment {
        Segment { text: text.to_string(), x0: cx - 0.04, x1: cx + 0.04, y0: y, y1: y + 0.02 }
    }

    #[test]
    fn matches_noisy_titles_but_not_names_inside_sentences() {
        let idx = index();
        let id = |t: &str| idx.find(t).map(|h| h.0);
        assert_eq!(id("Mucevherli Eldlven"), Some(1));
        assert_eq!(id("YaÉ11 Ekmek"), Some(2));
        assert_eq!(id("Jeweled Gauntlet"), Some(1));
        assert_eq!(id("Omega"), Some(3));
        assert_eq!(id("Omega Vurusu"), Some(4));
        assert_eq!(id("Omega Vuruşu hasarını artırır ve"), None);
    }

    #[test]
    fn finds_a_row_of_cards_and_keeps_the_unread_one() {
        let segs = [
            seg("Yağlı Ekmek", 0.25, 0.46),
            seg("???", 0.5, 0.46),
            seg("Arş Hükümdarı'nın", 0.75, 0.455),
            seg("Güvencesi", 0.75, 0.48),
            seg("Omega", 0.25, 0.55),
        ];
        let cards = find_cards(&segs, &index(), 2);
        let ids: Vec<_> = cards.iter().map(|c| c.matched_id).collect();
        assert_eq!(ids, [Some(2), None, Some(5)]);
        assert_eq!(cards[1].raw_text, "???");
    }

    #[test]
    fn four_cards_keep_physical_slots_even_with_one_missing_title() {
        for p in [0.17, 0.20, 0.24] {
            let mut row = ["Omega", "Yağlı Ekmek", "Mücevherli Eldiven", "Omega Vuruşu"]
                .into_iter().enumerate().map(|(i, t)| seg(t, 0.5 + (i as f64 - 1.5) * p, 0.46)).collect::<Vec<_>>();
            let cards = find_cards(&row, &index(), 2);
            assert_eq!(cards.len(), 4);
            assert_eq!(cards[3].matched_id, Some(4));
            row.remove(1);
            let cards = find_cards(&row, &index(), 2);
            assert_eq!(cards[1].matched_id, None);
            assert!((cards[1].center_x - (0.5 - p / 2.0)).abs() < 0.001);
            assert_eq!(cards[3].slot_index, 3);
        }
    }

    #[test]
    fn ignores_item_names_that_are_not_laid_out_as_cards() {
        let shop = [seg("Omega", 0.31, 0.46), seg("Yağlı Ekmek", 0.40, 0.46), seg("Mücevherli Eldiven", 0.6, 0.46)];
        assert!(find_cards(&shop, &index(), 2).is_empty());
        let grid = [0.2, 0.3, 0.5, 0.7].map(|x| seg("Omega", x, 0.46));
        assert!(find_cards(&grid, &index(), 2).is_empty());
        let rows = [seg("Omega", 0.25, 0.40), seg("Yağlı Ekmek", 0.75, 0.55)];
        assert!(find_cards(&rows, &index(), 2).is_empty());
        assert!(find_cards(&[seg("Omega", 0.5, 0.46)], &index(), 2).is_empty());
        assert_eq!(find_cards(&[seg("Omega", 0.5, 0.46)], &index(), 1).len(), 3);
    }

    fn lucian_abilities() -> AbilityIndex {
        AbilityIndex::new(vec![
            AbilitySlotName { slot: "Q".into(), name_tr: "Işık Atışı".into(), name_en: "Piercing Light".into() },
            AbilitySlotName { slot: "W".into(), name_tr: "İntikam Ateşi".into(), name_en: "Ardent Blaze".into() },
            AbilitySlotName { slot: "E".into(), name_tr: "Acımasız Takip".into(), name_en: "Relentless Pursuit".into() },
            AbilitySlotName { slot: "R".into(), name_tr: "İnfaz".into(), name_en: "The Culling".into() },
        ])
    }

    #[test]
    fn matches_bound_slot_in_turkish_and_english_and_rejects_low_confidence() {
        let idx = lucian_abilities();
        // Turkish match
        let (slot, conf, src) = match_bound_slot("İnfaz kritik vuruş yaparak %45 daha fazla hasar verebilir.", &idx);
        assert_eq!(slot.as_deref(), Some("R"));
        assert_eq!(src, "ocr");
        assert!(conf >= 0.78);

        // English match with slight OCR noise
        let (slot_en, conf_en, src_en) = match_bound_slot("The Cull1ng can Critically Strike for 45% damage.", &idx);
        assert_eq!(slot_en.as_deref(), Some("R"));
        assert_eq!(src_en, "ocr");
        assert!(conf_en >= 0.78);

        // Noisy / unrelated text -> must NOT assign a wrong slot
        let (none_slot, _, none_src) = match_bound_slot("Rastgele bozuk metin okunamadi 12345", &idx);
        assert_eq!(none_slot, None);
        assert_eq!(none_src, "unknown");
    }

    #[test]
    fn only_32_spell_bound_cards_trigger_body_ocr() {
        assert!(needs_bound_slot(3123)); // Jeweled Bracelet
        assert!(needs_bound_slot(3060)); // One Hit Wonder
        assert!(needs_bound_slot(2123)); // Overloaded
        assert!(!needs_bound_slot(3170)); // Pentakill Q (fixed, no body OCR needed)
        assert!(!needs_bound_slot(1048)); // Jeweled Gauntlet
        assert!(!needs_bound_slot(3094)); // Lich Brain
        assert_eq!(SPELL_BOUND_IDS.len(), 32);
    }

    #[test]
    fn body_crop_and_preprocess_across_four_resolutions_with_timing() {
        let resolutions = [(1280u32, 720u32), (1920, 1080), (2560, 1440), (3840, 2160)];
        for (w, h) in resolutions {
            let full = Image { bgra: vec![120u8; (w * h * 4) as usize], w, h };
            let t0 = std::time::Instant::now();
            let (xr, yr) = body_crop_rect(0.5, 0.46);
            let crop = full.crop(xr, yr);
            let scale = if h >= 1300 { 1.0 } else { (1800.0 / h as f64).min(2.5) };
            let mut scaled = crop.scale(scale);
            scaled.boost_contrast();
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            assert!(scaled.w > 100 && scaled.h > 100, "Scaled crop too small at {w}x{h}");
            println!("RES {w}x{h} -> crop={}x{} scaled={}x{} preprocess={ms:.2}ms", crop.w, crop.h, scaled.w, scaled.h);
        }
    }

    /// Elle: BLZ_OCR_DIR içindeki `<ad>_<G>x<Y>.bgra` tam ekran karelerini okur, süreyle yazdırır.
    /// `catalog.json` aynı klasörden gelir.
    #[cfg(target_os = "windows")]
    #[test]
    #[ignore]
    fn reads_frames_from_disk() {
        let dir = std::path::PathBuf::from(std::env::var("BLZ_OCR_DIR").unwrap());
        let catalog: Vec<AugmentCatalogEntry> =
            serde_json::from_slice(&std::fs::read(dir.join("catalog.json")).unwrap()).unwrap();
        let idx = CardIndex::new(&catalog);
        let reader = engine::Reader::new().unwrap();
        for file in std::fs::read_dir(&dir).unwrap().flatten() {
            let name = file.file_name().into_string().unwrap();
            let Some(stem) = name.strip_suffix(".bgra") else { continue };
            let (label, size) = stem.rsplit_once('_').unwrap();
            let (w, h) = size.split_once('x').unwrap();
            let full = Image { bgra: std::fs::read(file.path()).unwrap(), w: w.parse().unwrap(), h: h.parse().unwrap() };
            let band = full.crop(BAND_X, BAND_Y_AUTO);
            let start = std::time::Instant::now();
            let cards = reader.read_cards(&band, BAND_Y_AUTO, &idx, 2).unwrap();
            if cards.is_empty() {
                let seen = reader.read_region(&band, BAND_X, BAND_Y_AUTO, 1.5).unwrap();
                println!("SEEN {label} {:?}", seen.iter().map(|s| (&s.text, (s.cx() * 100.0) as i32, (s.cy() * 100.0) as i32)).collect::<Vec<_>>());
            }
            let ids: Vec<_> = cards.iter().map(|c| c.matched_id.unwrap_or(0).to_string()).collect();
            let raw: Vec<_> = cards.iter().map(|c| c.raw_text.as_str()).collect();
            println!("FRAME {label} {size} {}ms ids={} raw={raw:?}", start.elapsed().as_millis(), ids.join(","));
        }
    }

    /// Elle: açık oyunun bandını bir kez okur, süreyi ve bulunan kartları yazdırır.
    #[cfg(target_os = "windows")]
    #[test]
    #[ignore]
    fn reads_the_running_game() {
        let area = engine::game_area(engine::game_window().expect("oyun kapalı")).unwrap();
        let catalog = [entry(3, "Omega", "Omega")];
        let start = std::time::Instant::now();
        let image = engine::capture(area).unwrap();
        let captured = start.elapsed().as_millis();
        let band = image.crop(BAND_X, BAND_Y_AUTO);
        let cards = engine::Reader::new().unwrap().read_cards(&band, BAND_Y_AUTO, &CardIndex::new(&catalog), 2);
        println!("GAME {area:?} capture={captured}ms total={}ms cards={}", start.elapsed().as_millis(), cards.unwrap().len());
    }
}
