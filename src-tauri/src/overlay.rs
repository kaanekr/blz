//! Oyun içi pencereler ve otomatik kart taraması.
//!
//! İki iş parçacığı çalışır: biri kısayolları, kart tıklamalarını ve pencere görünürlüğünü
//! izler; diğeri ekranı okuyup sonucu `blz:scan` olayıyla tüm pencerelere yollar.

use crate::models::{AugmentCatalogEntry, OcrCardDetection, OcrScanResult};
use crate::ocr_windows::{
    body_visual_fingerprint, fingerprint_changed, is_valid_cached_bound, needs_bound_slot,
    AbilityIndex, AbilitySlotName, CardIndex,
};
use std::collections::HashMap;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

pub const RETRY_DELAYS_MS: [u64; 3] = [300, 700, 1500];

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Kartların ekranda kalıp kalmadığını ve hangisinin alındığını izler.
/// Kart ölçüleri iki komşu kart arasındaki mesafeye (px) oranlıdır; Arena ve Şamata'da
/// kart boyu farklı, bu oranlar aynıdır.
const CARD_HALF_WIDTH: f64 = 0.45;
const CARD_ABOVE_TITLE: f64 = 0.71;
const CARD_BELOW_TITLE: f64 = 0.76;

/// Komşu kart mesafesi, pencere genişliğine oranlı.
fn pitch(cards: &[OcrCardDetection]) -> f64 {
    match (cards.first(), cards.last()) {
        (Some(a), Some(b)) if cards.len() >= 2 => (b.center_x - a.center_x) / (cards.len() - 1) as f64,
        _ => 0.25,
    }
}

#[derive(Debug, Clone)]
pub struct BoundRetryEntry {
    pub matched_id: i64,
    pub attempts: u8,
    pub last_attempt_ms: u64,
}

#[derive(Default)]
pub struct CardTracker {
    current: Vec<OcrCardDetection>,
    misses: u8,
    clicked: Option<usize>,
    retries: HashMap<usize, BoundRetryEntry>,
}

pub enum Change {
    /// Yeni kartlar göründü ya da biri değişti.
    Shown(Vec<OcrCardDetection>),
    /// Kart ekranı kapandı; tıklanan kart biliniyorsa id'si.
    Closed(Option<i64>),
}

impl CardTracker {
    pub fn is_open(&self) -> bool {
        !self.current.is_empty()
    }

    /// Üç hızlı denemeden sonra görünür kartta seyrek dene.
    /// `manual == true` ise tüm sınırları ve önbelleği aşar.
    pub fn should_retry_bound_slot(&self, slot_index: usize, matched_id: i64, now_ms: u64, manual: bool) -> bool {
        if manual {
            return true;
        }
        let Some(entry) = self.retries.get(&slot_index) else {
            return true;
        };
        if entry.matched_id != matched_id {
            return true;
        }
        if entry.attempts == 0 {
            return true;
        }
        if entry.attempts >= (RETRY_DELAYS_MS.len() as u8) + 1 {
            return now_ms.saturating_sub(entry.last_attempt_ms) >= 5000;
        }
        let delay = RETRY_DELAYS_MS[(entry.attempts - 1) as usize];
        now_ms.saturating_sub(entry.last_attempt_ms) >= delay
    }

    pub fn record_bound_attempt(&mut self, slot_index: usize, matched_id: i64, succeeded: bool, now_ms: u64) {
        if succeeded {
            self.retries.remove(&slot_index);
            return;
        }
        match self.retries.get_mut(&slot_index) {
            Some(entry) if entry.matched_id == matched_id => {
                entry.attempts = entry.attempts.saturating_add(1);
                entry.last_attempt_ms = now_ms;
            }
            _ => {
                self.retries.insert(
                    slot_index,
                    BoundRetryEntry {
                        matched_id,
                        attempts: 1,
                        last_attempt_ms: now_ms,
                    },
                );
            }
        }
    }

    /// Aynı teklif ekranında konumu, ID'si ve görsel parmak izi değişmeyen GEÇERLİ kartların OCR sonucunu yeniden kullanır.
    /// Koşullar: `manual == false`, `body_text` boş değil, `bound_slot` Q/W/E/R, `bound_confidence >= 0.78`,
    /// yeni teklif (2+ kart değişimi) değil ve görsel parmak izi anlamlı değişmemiş.
    pub fn reuse_cached_bound_slots(&self, cards: &mut [OcrCardDetection], manual: bool) -> usize {
        if manual || self.current.is_empty() {
            return 0;
        }
        let changed_slots = cards
            .iter()
            .filter(|c| {
                c.matched_id.is_some()
                    && self
                        .current
                        .iter()
                        .any(|old| old.slot_index == c.slot_index && old.matched_id != c.matched_id)
            })
            .count();
        if changed_slots >= 2 {
            return 0;
        }
        let mut reused = 0usize;
        for card in cards.iter_mut() {
            let Some(id) = card.matched_id else {
                continue;
            };
            if let Some(old) = self.current.iter().find(|o| {
                o.slot_index == card.slot_index
                    && o.matched_id == Some(id)
                    && is_valid_cached_bound(o)
                    && !fingerprint_changed(o.body_fingerprint, card.body_fingerprint)
            }) {
                card.body_text = old.body_text.clone();
                card.bound_slot = old.bound_slot.clone();
                card.bound_confidence = old.bound_confidence;
                card.bound_source = old.bound_source.clone();
                if card.body_fingerprint.is_none() {
                    card.body_fingerprint = old.body_fingerprint;
                }
                reused += 1;
            }
        }
        reused
    }

    /// Kart gövdesine tıklandı mı? Yenileme düğmesi kartın altında kaldığı için sayılmaz.
    /// `aspect`: pencere genişliği / yüksekliği.
    pub fn click(&mut self, x: f64, y: f64, aspect: f64) {
        let pitch = pitch(&self.current);
        let tall = pitch * aspect;
        let hit = self
            .current
            .iter()
            .find(|c| {
                (x - c.center_x).abs() < pitch * CARD_HALF_WIDTH
                    && y > c.title_y - tall * CARD_ABOVE_TITLE
                    && y < c.title_y + tall * CARD_BELOW_TITLE
            });
        if let Some(card) = hit {
            self.clicked = Some(card.slot_index);
        }
    }

    // Accept a click made after capture but before the very first recognition
    // completed. Never carry a pending click across an empty frame or a reroll.
    fn finish_frame(&mut self, cards:Vec<OcrCardDetection>, pending:Option<(f64,f64,f64)>)->Option<Change>{
        let opening=!self.is_open() && !cards.is_empty();
        let result=self.update(cards);
        if opening {
            if let Some((x,y,aspect))=pending {self.click(x,y,aspect);}
        }
        result
    }

    pub fn update(&mut self, mut cards: Vec<OcrCardDetection>) -> Option<Change> {
        if cards.is_empty() {
            if self.current.is_empty() {
                return None;
            }
            // Tek kaçan okuma (parlama, imleç) ekranın kapandığı anlamına gelmez.
            self.misses += 1;
            if self.misses < 2 {
                return None;
            }
            let picked = self
                .clicked
                .and_then(|slot| self.current.iter().find(|c| c.slot_index == slot))
                .and_then(|c| c.matched_id);
            *self = Self::default();
            return Some(Change::Closed(picked));
        }

        self.misses = 0;
        let same = |a: &OcrCardDetection, b: &OcrCardDetection| {
            a.slot_index == b.slot_index
                && a.matched_id == b.matched_id
                && a.bound_slot == b.bound_slot
                && a.body_text == b.body_text
        };
        let unchanged = cards
            .iter()
            .filter(|c| c.matched_id.is_some())
            .all(|c| self.current.iter().any(|old| same(old, c)));
        // Diğer kartlar aynıysa bu turda okunamayan kart için önceki okuma geçerlidir.
        if unchanged && cards.len() == self.current.len() {
            for card in cards.iter_mut().filter(|c| c.matched_id.is_none()) {
                if let Some(old) = self.current.iter().find(|o| o.slot_index == card.slot_index) {
                    *card = old.clone();
                }
            }
        }
        if cards.len() == self.current.len() && cards.iter().zip(&self.current).all(|(a, b)| same(a, b)) {
            return None;
        }
        self.clicked = None;
        self.current = cards.clone();
        Some(Change::Shown(cards))
    }
}

#[derive(Default)]
pub struct Shared {
    index: Arc<CardIndex>,
    pub ability_index: Arc<AbilityIndex>,
    active_champion_key: String,
    auto: bool,
    tracker: CardTracker,
    reading_first: bool,
    during_read: Option<(f64,f64,f64)>,
    hud_wanted: bool,
    hud_locked: bool,
}

pub struct Overlay {
    pub shared: Arc<Mutex<Shared>>,
    manual: Mutex<Sender<()>>,
}

impl Default for Overlay {
    fn default() -> Self {
        let (tx, _rx) = mpsc::channel();
        Self {
            shared: Arc::new(Mutex::new(Shared::default())),
            manual: Mutex::new(tx),
        }
    }
}

impl Overlay {
    pub fn configure(&self, catalog: &[AugmentCatalogEntry], auto: bool) {
        let index = Arc::new(CardIndex::new(catalog));
        let mut s = self.shared.lock().unwrap();
        s.index = index;
        s.auto = auto;
    }

    pub fn set_abilities(&self, abilities: Vec<AbilitySlotName>) {
        let ability_index = Arc::new(AbilityIndex::new(abilities));
        self.shared.lock().unwrap().ability_index = ability_index;
    }

    /// Aktif şampiyon değiştiğinde eski yetenek ve açık kart bilgisini temizleyip yenilerini yükler.
    pub fn set_abilities_for_champion(&self, champion_key: &str, abilities: Vec<AbilitySlotName>) -> bool {
        let norm_key = champion_key.trim().to_ascii_lowercase();
        let mut s = self.shared.lock().unwrap();
        if norm_key.is_empty() {
            let changed = !s.active_champion_key.is_empty()
                || !s.ability_index.is_empty()
                || s.tracker.is_open();
            s.active_champion_key.clear();
            s.ability_index = Arc::new(AbilityIndex::default());
            s.tracker = CardTracker::default();
            return changed;
        }
        if s.active_champion_key != norm_key {
            s.active_champion_key = norm_key;
            s.ability_index = Arc::new(AbilityIndex::new(abilities));
            s.tracker = CardTracker::default();
            return true;
        }
        if s.ability_index.is_empty() && !abilities.is_empty() {
            s.ability_index = Arc::new(AbilityIndex::new(abilities));
            return true;
        }
        false
    }

    pub fn request_scan(&self) {
        let _ = self.manual.lock().unwrap().send(());
    }
}

/// Tam pencere görüntüsünden önce başlıkları, gerekiyorsa (32 bağlı kart) açıklama gövdesini okur.
#[cfg(target_os = "windows")]
pub fn scan_frame(
    reader: &crate::ocr_windows::engine::Reader,
    full_window: &crate::ocr_windows::Image,
    band_y: (f64, f64),
    card_index: &CardIndex,
    ability_index: &AbilityIndex,
    need: usize,
) -> Result<(Vec<OcrCardDetection>, u128), String> {
    scan_frame_with_tracker(reader, full_window, band_y, card_index, ability_index, need, None)
}

/// Önce `tracker` önbelleğinden değişmeyen geçerli kartların açıklama bilgisini alır; yalnız yeni/değişen veya
/// kontrollü tekrar süresi dolmuş kartlar için gövde OCR çalıştırır.
#[cfg(target_os = "windows")]
pub fn scan_frame_with_tracker(
    reader: &crate::ocr_windows::engine::Reader,
    full_window: &crate::ocr_windows::Image,
    band_y: (f64, f64),
    card_index: &CardIndex,
    ability_index: &AbilityIndex,
    need: usize,
    tracker: Option<&CardTracker>,
) -> Result<(Vec<OcrCardDetection>, u128), String> {
    use crate::ocr_windows::BAND_X;
    let band = full_window.crop(BAND_X, band_y);
    let mut cards = reader.read_cards(&band, band_y, card_index, need)?;
    for card in cards.iter_mut() {
        if card.matched_id.is_some_and(needs_bound_slot) {
            card.body_fingerprint = Some(body_visual_fingerprint(full_window, card.center_x, card.title_y));
        }
    }
    if let Some(t) = tracker {
        t.reuse_cached_bound_slots(&mut cards, false);
    }
    let mut bound_ms = 0;
    if !ability_index.is_empty()
        && cards
            .iter()
            .any(|c| c.matched_id.is_some_and(needs_bound_slot) && !is_valid_cached_bound(c))
    {
        bound_ms = reader.read_bound_slots(full_window, &mut cards, ability_index)?;
    }
    Ok((cards, bound_ms))
}

#[cfg(target_os = "windows")]
pub use win::{set_hud_locked, start, toggle_hud};

#[cfg(target_os = "windows")]
mod win {
    use super::*;
    use crate::scan_policy::{Schedule,title_row};
    use crate::ocr_windows::engine::{capture, game_area, game_window, primary_screen, Area, Reader};
    use crate::ocr_windows::{BAND_X, BAND_Y_AUTO, BAND_Y_MANUAL};
    use std::time::{Duration, Instant};
    use tauri::{AppHandle, Emitter, Manager};
    use windows::Win32::Foundation::{HWND, POINT};
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetCursorPos, GetForegroundWindow, IsWindowVisible, SetWindowPos,
        ShowWindow, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE,
    };

    fn readable(game:HWND, hud:Option<HWND>, cards:Option<HWND>)->bool {
        let focus=unsafe {GetForegroundWindow()};
        !focus.is_invalid() && allowed_focus(focus,game,hud,cards)
          && unsafe {IsWindowVisible(game).as_bool() && !windows::Win32::UI::WindowsAndMessaging::IsIconic(game).as_bool()}
    }
    const VK_LBUTTON: i32 = 0x01;
    const VK_F8: i32 = 0x77;
    const VK_F9: i32 = 0x78;
    const VK_F10: i32 = 0x79;

    fn window_handle(app: &AppHandle, label: &str) -> Option<HWND> {
        Some(HWND(app.get_webview_window(label)?.hwnd().ok()?.0 as _))
    }

    /// Oyunun odağını çalmadan gösterir; `area` verilirse oraya taşır.
    fn show(hwnd: HWND, area: Option<Area>) {
        let a = area.unwrap_or(Area { x: 0, y: 0, w: 0, h: 0 });
        let mut flags = SWP_NOACTIVATE | SWP_SHOWWINDOW;
        if area.is_none() {
            flags |= SWP_NOMOVE | SWP_NOSIZE;
        }
        let _ = unsafe { SetWindowPos(hwnd, HWND_TOPMOST, a.x, a.y, a.w, a.h, flags) };
    }

    fn hide(hwnd: HWND) {
        let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
    }

    fn allowed_focus(focus:HWND,game:HWND,hud:Option<HWND>,cards:Option<HWND>)->bool {
        focus==game || Some(focus)==hud || Some(focus)==cards
    }

    #[test]
    fn only_game_and_hud_allow_background_reads(){
        let handle=|id:usize| HWND(id as _);
        let allowed=|id|allowed_focus(handle(id),handle(1),Some(handle(2)),Some(handle(3)));
        assert!(allowed(1)&&allowed(2)&&allowed(3));
        assert!(!allowed(4));
        assert!(!allowed(0));
    }

    pub fn toggle_hud(app: &AppHandle) -> bool {
        let wanted = {
            let state = app.state::<Overlay>();
            let mut s = state.shared.lock().unwrap();
            s.hud_wanted = !s.hud_wanted;
            s.hud_wanted
        };
        let _ = app.emit("blz:overlay-toggled", wanted);
        wanted
    }

    /// Kilitliyken tıklamalar HUD'un içinden oyuna geçer. F10 ile her zaman geri açılır.
    pub fn set_hud_locked(app: &AppHandle, locked: bool) {
        app.state::<Overlay>().shared.lock().unwrap().hud_locked = locked;
        if let Some(win) = app.get_webview_window("overlay") {
            let _ = win.set_ignore_cursor_events(locked);
        }
        let _ = app.emit("blz:overlay-locked", locked);
    }

    pub fn start(app: &AppHandle) {
        let (tx, rx) = mpsc::channel();
        let shared = Arc::new(Mutex::new(Shared::default()));
        app.manage(Overlay { shared: shared.clone(), manual: Mutex::new(tx) });
        if let Some(cards) = app.get_webview_window("cards") {
            let _ = cards.set_ignore_cursor_events(true);
        }

        let (watch_app, watch_shared) = (app.clone(), shared.clone());
        std::thread::spawn(move || watch_input(watch_app, watch_shared));
        let scan_app = app.clone();
        std::thread::spawn(move || scan_loop(scan_app, shared, rx));
    }

    fn watch_input(app: AppHandle, shared: Arc<Mutex<Shared>>) {
        let hud = window_handle(&app, "overlay");
        let cards = window_handle(&app, "cards");
        let mut down = [false; 4];
        let mut tick = 0u32;
        loop {
            // Üst bit: şu an basılı. Alt bit: son bakıştan beri basılmış (hızlı tıklamayı kaçırmaz).
            let mut pressed = [false; 4];
            for (i, vk) in [VK_F8, VK_F9, VK_F10, VK_LBUTTON].into_iter().enumerate() {
                let state = unsafe { GetAsyncKeyState(vk) } as u16;
                let held = state & 0x8000 != 0;
                pressed[i] = !down[i] && (held || state & 1 != 0);
                down[i] = held;
            }
            if pressed[0] {
                toggle_hud(&app);
            }
            if pressed[1] {
                app.state::<Overlay>().request_scan();
            }
            if pressed[2] {
                let locked = shared.lock().unwrap().hud_locked;
                set_hud_locked(&app, !locked);
            }

            let foreground = unsafe { GetForegroundWindow() };
            // Only consider input in the game, during recognition or on an open card row.
            if pressed[3] {
                let mut s = shared.lock().unwrap();
                if s.tracker.is_open() || s.reading_first {
                    let area = game_window().filter(|g| *g == foreground).and_then(game_area);
                    let mut p = POINT::default();
                    if let (Some(a), Ok(())) = (area, unsafe { GetCursorPos(&mut p) }) {
                        let (w, h) = (a.w as f64, a.h as f64);
                        let point=((p.x - a.x) as f64 / w,(p.y - a.y) as f64 / h,w / h);
                        if s.tracker.is_open(){s.tracker.click(point.0,point.1,point.2);}
                        else {s.during_read=Some(point);}
                    }
                }
            }

            tick += 1;
            // Gizli ya da simge durumundaki webview zamanlayıcıları dakikada bire düşebilir;
            // istemci ve maç yoklamasının vuruşu buradan gelir.
            if tick % 60 == 0 {
                let _ = app.emit("blz:tick", ());
            }
            if tick % 6 == 0 || pressed[0] {
                // Alt-Tab yapınca pencereler masaüstünde asılı kalmasın.
                let playing = game_window().is_some_and(|g| readable(g,hud,cards));
                let (hud_on, cards_on) = {
                    let s = shared.lock().unwrap();
                    (s.hud_wanted && playing, s.tracker.is_open() && playing)
                };
                if let Some(h) = hud {
                    match (hud_on, unsafe { IsWindowVisible(h) }.as_bool()) {
                        (true, false) => show(h, None),
                        (false, true) => hide(h),
                        _ => {}
                    }
                }
                // Rozet penceresini konumuyla birlikte tarama açar; burada yalnızca kapatılır/geri açılır.
                if let Some(c) = cards {
                    match (cards_on, unsafe { IsWindowVisible(c) }.as_bool()) {
                        (true, false) => show(c, None),
                        (false, true) => hide(c),
                        _ => {}
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    }

    fn scan_loop(app: AppHandle, shared: Arc<Mutex<Shared>>, rx: mpsc::Receiver<()>) {
        let mut reader = None;
        let mut schedule=Schedule::default();
        let clock=Instant::now();
        let hud=window_handle(&app,"overlay");
        let cards_window=window_handle(&app,"cards");
        loop {
            let wait = {
                let s=shared.lock().unwrap();
                Duration::from_millis(if s.auto {schedule.delay(s.tracker.is_open())} else {1800})
            };
            let manual = match rx.recv_timeout(wait) {
                Ok(()) => {while rx.try_recv().is_ok() {} true},
                Err(mpsc::RecvTimeoutError::Timeout) => false,
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            };
            let (index, ability_index, auto, open) = {
                let s = shared.lock().unwrap();
                (s.index.clone(), s.ability_index.clone(), s.auto, s.tracker.is_open())
            };
            if !manual && !auto {
                if open {shared.lock().unwrap().tracker=CardTracker::default();}
                schedule=Schedule::default();
                continue;
            }
            let game = game_window();
            if !manual && !game.is_some_and(|g|readable(g,hud,cards_window)) {
                schedule=Schedule::default();
                continue;
            }
            if index.is_empty() {continue;}

            let start = Instant::now();
            let area = match game.and_then(game_area) {
                Some(a)=>a,
                None if manual=>primary_screen(),
                None=>continue,
            };
            let band_y = if manual { BAND_Y_MANUAL } else { BAND_Y_AUTO };
            let px = |r: f64, size: i32| (r * size as f64) as i32;
            let band = Area {
                x: area.x + px(BAND_X.0, area.w),
                y: area.y + px(band_y.0, area.h),
                w: px(BAND_X.1 - BAND_X.0, area.w),
                h: px(band_y.1 - band_y.0, area.h),
            };
            if !manual && !schedule.due(clock.elapsed().as_millis() as u64,open) {
                let strip=Area{y:area.y+px(0.415,area.h),h:px(0.09,area.h),..band};
                if let Ok(img)=capture(strip) {
                    if !schedule.probe(title_row(&img)) {continue;}
                }
            }
            let mut visible=false;
            if reader.is_none() {
                reader = Some(Reader::new());
            }
            let read = match reader.as_ref().unwrap() {
                Ok(r) => capture(band).and_then(|img| {
                    if !open { shared.lock().unwrap().reading_first=true; }
                    visible=title_row(&img);
                    let mut cards = r.read_cards(&img, band_y, &index, if manual { 1 } else { 2 })?;
                    let has_spell_bound = !ability_index.is_empty()
                        && cards.iter().any(|c| c.matched_id.is_some_and(needs_bound_slot));
                    if has_spell_bound {
                        if let Ok(full_img) = capture(area) {
                            for card in cards.iter_mut() {
                                if card.matched_id.is_some_and(needs_bound_slot) {
                                    card.body_fingerprint =
                                        Some(body_visual_fingerprint(&full_img, card.center_x, card.title_y));
                                }
                            }
                            let now_ms = now_epoch_ms();
                            let mut pending = {
                                let t = &shared.lock().unwrap().tracker;
                                t.reuse_cached_bound_slots(&mut cards, manual);
                                cards.iter().filter(|c| {
                                    c.matched_id.is_some_and(needs_bound_slot)
                                        && !is_valid_cached_bound(c)
                                        && c.matched_id
                                            .is_some_and(|id| t.should_retry_bound_slot(c.slot_index, id, now_ms, manual))
                                }).cloned().collect::<Vec<_>>()
                            };
                            if !pending.is_empty() {
                                let _ = r.read_bound_slots(&full_img, &mut pending, &ability_index);
                                let mut s = shared.lock().unwrap();
                                // Şampiyon OCR sürerken değiştiyse eski sonucun yeni takipçiye yazılmasını önle.
                                if !Arc::ptr_eq(&s.ability_index, &ability_index) {
                                    return Ok(Vec::new());
                                }
                                for c in &pending {
                                    if let Some(id) = c.matched_id.filter(|id| needs_bound_slot(*id)) {
                                        s.tracker.record_bound_attempt(
                                            c.slot_index,
                                            id,
                                            is_valid_cached_bound(c),
                                            now_ms,
                                        );
                                    }
                                }
                                for updated in pending {
                                    if let Some(card) = cards.iter_mut().find(|c| c.slot_index == updated.slot_index) {
                                        *card = updated;
                                    }
                                }
                            }
                        }
                    }
                    Ok(cards)
                }),
                Err(e) => Err(e.clone()),
            };

            let pending={
                let mut s=shared.lock().unwrap();
                s.reading_first=false;
                s.during_read.take()
            };
            // IPC, OCR çalışırken şampiyonu değiştirmiş olabilir; bu kare artık geçersizdir.
            if !manual && !game.is_some_and(|g|readable(g,hud,cards_window)) {
                schedule=Schedule::default();
                continue;
            }
            let obsolete={
                let s=shared.lock().unwrap();
                !Arc::ptr_eq(&s.ability_index,&ability_index)||!Arc::ptr_eq(&s.index,&index)||(!manual&&!s.auto)
            };
            if obsolete {
                continue;
            }
            let mut result = OcrScanResult {
                ok: read.is_ok(),
                manual,
                capture_source: if game.is_some() { "Oyun penceresi" } else { "Ana ekran" }.to_string(),
                width: area.w as u32,
                height: area.h as u32,
                latency_ms: start.elapsed().as_millis() as u64,
                ..Default::default()
            };
            match read {
                Ok(cards) => {
                    let missing = manual && cards.is_empty();
                    let partial=cards.iter().any(|c|c.matched_id.is_none() ||
                        (!ability_index.is_empty() && c.matched_id.is_some_and(needs_bound_slot) && !is_valid_cached_bound(c)));
                    let hold=schedule.observed(clock.elapsed().as_millis() as u64,open,visible,cards.is_empty(),partial);
                    if hold && !manual {continue;}
                    let change = {
                        let mut s = shared.lock().unwrap();
                        if !Arc::ptr_eq(&s.ability_index, &ability_index) {
                            continue;
                        }
                        if missing { None } else { s.tracker.finish_frame(cards,pending) }
                    };
                    match change {
                        Some(Change::Shown(cards)) => {
                            if let Some(hwnd) = window_handle(&app, "cards") {
                                // Rozetler kartların hemen üstündeki şeride oturur.
                                let top = (cards[0].title_y - pitch(&cards) * area.w as f64 / area.h as f64 * CARD_ABOVE_TITLE - 0.105).max(0.0);
                                let strip = Area { x: area.x, y: area.y + px(top, area.h), w: area.w, h: px(0.105, area.h) };
                                show(hwnd, Some(strip));
                            }
                            result.cards = cards;
                        }
                        Some(Change::Closed(picked)) => result.picked_id = picked,
                        None if missing => {
                            result.ok = false;
                            result.error = Some("Ekranda kart bulunamadı. Kartlar görünürken F9'a bas.".to_string());
                        }
                        None if manual => result.cards = shared.lock().unwrap().tracker.current.clone(),
                        None => continue,
                    }
                }
                // Otomatik taramada her turda aynı hatayı yağdırma.
                Err(e) => {
                    reader=None;
                    if !schedule.failed() && !manual {continue;}
                    result.error = Some(e);
                }
            }
            let _ = app.emit("blz:scan", result);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cards(ids: [i64; 3]) -> Vec<OcrCardDetection> {
        ids.iter()
            .enumerate()
            .map(|(i, id)| OcrCardDetection {
                slot_index: i,
                matched_id: (*id > 0).then_some(*id),
                center_x: 0.25 + 0.25 * i as f64,
                title_y: 0.47,
                ..Default::default()
            })
            .collect()
    }

    fn picked(change: Option<Change>) -> Option<i64> {
        match change {
            Some(Change::Closed(id)) => id,
            _ => panic!("kapanmalıydı"),
        }
    }

    #[test]
    fn fast_pick_only_belongs_to_the_captured_row(){
        let mut t=CardTracker::default();
        let point=Some((0.5,0.6,16.0/9.0));
        t.finish_frame(cards([1,2,3]),point);
        t.update(vec![]);
        assert_eq!(picked(t.update(vec![])),Some(2));
        t.finish_frame(vec![],point);
        t.finish_frame(cards([1,2,3]),None);
        t.finish_frame(cards([4,5,6]),point);
        t.update(vec![]);
        assert_eq!(picked(t.update(vec![])),None);
    }

    #[test]
    fn reports_the_clicked_card_when_the_screen_closes() {
        let mut t = CardTracker::default();
        assert!(matches!(t.update(cards([1, 2, 3])), Some(Change::Shown(_))));
        t.click(0.74, 0.60, 16.0 / 9.0);
        assert!(t.update(vec![]).is_none());
        assert_eq!(picked(t.update(vec![])), Some(3));
        assert!(!t.is_open());
        assert!(t.update(vec![]).is_none());
    }

    /// Ölçüler 2560x1440 Şamata ekran görüntüsünden.
    #[test]
    fn mayhem_cards_are_smaller_and_clicks_stay_on_their_card() {
        let hit = |x: f64, y: f64| {
            let mut t = CardTracker::default();
            let mut c = cards([1, 2, 3]);
            for (i, card) in c.iter_mut().enumerate() {
                card.center_x = 0.5 + (i as f64 - 1.0) * 0.1914;
            }
            t.update(c);
            t.click(x, y, 16.0 / 9.0);
            t.update(vec![]);
            picked(t.update(vec![]))
        };
        assert_eq!(hit(0.5 - 0.08, 0.6), Some(2)); // ortadaki kartın sol kenarı
        assert_eq!(hit(0.5 - 0.1914 + 0.08, 0.6), Some(1));
        assert_eq!(hit(0.5, 0.47 + 0.297), None); // yenileme düğmesi
    }

    #[test]
    fn a_reroll_forgets_the_click_and_shows_the_new_card() {
        let mut t = CardTracker::default();
        t.update(cards([1, 2, 3]));
        t.click(0.25, 0.60, 16.0 / 9.0);
        assert!(matches!(t.update(cards([9, 2, 3])), Some(Change::Shown(_))));
        t.click(0.5, 0.88, 16.0 / 9.0); // yenileme düğmesi
        t.update(vec![]);
        assert_eq!(picked(t.update(vec![])), None);
    }

    #[test]
    fn one_missed_or_half_read_frame_changes_nothing() {
        let mut t = CardTracker::default();
        t.update(cards([1, 2, 3]));
        assert!(t.update(vec![]).is_none());
        assert!(t.update(cards([1, 0, 3])).is_none());
        assert!(t.update(cards([1, 2, 3])).is_none());
        // Yenilenen kart henüz okunamıyorsa ve diğeri de değiştiyse eskisi korunmaz.
        match t.update(cards([7, 0, 3])) {
            Some(Change::Shown(c)) => assert_eq!(c[1].matched_id, None),
            _ => panic!("değişmeliydi"),
        }
    }

    /// Gerçek metinli sentetik kart kareleri (720p, 1080p, 1440p) üzerinde gerçek WinRT OCR tarama akışı testi.
    /// NOT: Bunlar sentetik çizilmiş test kareleridir; gerçek LoL maç ekran görüntüsü değildir.
    #[cfg(target_os = "windows")]
    #[test]
    fn e2e_winrt_ocr_scan_flow_on_synthetic_rendered_cards() {
        use crate::ocr_windows::{engine::Reader, BAND_Y_AUTO, Image};
        let fixtures_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/ocr-fixtures");
        let catalog = vec![
            AugmentCatalogEntry {
                id: 3123,
                api_name: "JeweledBracelet".into(),
                name_tr: "Mücevherli Bileklik".into(),
                name_en: "Jeweled Bracelet".into(),
                desc_tr: String::new(),
                tier: "Gold".into(),
                icon_url: String::new(),
            },
            AugmentCatalogEntry {
                id: 3060,
                api_name: "OneHitWonder".into(),
                name_tr: "Tek Kişilik Dev Kadro".into(),
                name_en: "One Hit Wonder".into(),
                desc_tr: String::new(),
                tier: "Gold".into(),
                icon_url: String::new(),
            },
            AugmentCatalogEntry {
                id: 1097,
                api_name: "WitchfulThinking".into(),
                name_tr: "Abra Kadabra".into(),
                name_en: "Witchful Thinking".into(),
                desc_tr: String::new(),
                tier: "Silver".into(),
                icon_url: String::new(),
            },
        ];
        let mut catalog=catalog;
        catalog.push(AugmentCatalogEntry{id:1030,api_name:"Eureka".into(),name_tr:"Evreka!".into(),
            name_en:"Eureka!".into(),desc_tr:String::new(),tier:"Prismatic".into(),icon_url:String::new()});
        let card_index = CardIndex::new(&catalog);
        let ability_index = AbilityIndex::new(vec![
            AbilitySlotName { slot: "Q".into(), name_tr: "Işık Atışı".into(), name_en: "Piercing Light".into() },
            AbilitySlotName { slot: "W".into(), name_tr: "İntikam Ateşi".into(), name_en: "Ardent Blaze".into() },
            AbilitySlotName { slot: "E".into(), name_tr: "Acımasız Takip".into(), name_en: "Relentless Pursuit".into() },
            AbilitySlotName { slot: "R".into(), name_tr: "İnfaz".into(), name_en: "The Culling".into() },
        ]);
        let reader = Reader::new().expect("Windows TR OCR başlatılamadı");

        for (w, h) in [(1280u32, 720u32), (1920, 1080), (2560, 1440)] {
            let path = fixtures_dir.join(format!("cards3_{w}x{h}.bgra"));
            let bgra = std::fs::read(&path).expect("fixture okunamadı");
            let full = Image { bgra, w, h };
            let strip=full.crop(crate::ocr_windows::BAND_X,(0.415,0.505));
            let bench=std::time::Instant::now();
            for _ in 0..100 {
                assert!(crate::scan_policy::title_row(std::hint::black_box(&strip)), "probe {w}x{h}");
            }
            println!("PROBE {w}x{h} {}us per image",bench.elapsed().as_micros()/100);
            let t0 = std::time::Instant::now();
            let (cards, bound_ms) = scan_frame(&reader, &full, BAND_Y_AUTO, &card_index, &ability_index, 2)
                .expect("scan_frame başarısız");
            let total_ms = t0.elapsed().as_millis();

            let mut tracker = CardTracker::default();
            assert!(matches!(tracker.update(cards.clone()), Some(Change::Shown(_))));

            println!(
                "WINRT_SYNTHETIC {w}x{h} | total={total_ms}ms | bound_ocr={bound_ms}ms | cards={:?}",
                cards
                    .iter()
                    .map(|c| (c.slot_index, c.matched_id, c.bound_slot.as_deref(), c.bound_confidence))
                    .collect::<Vec<_>>()
            );

            assert_eq!(cards.len(), 3, "{w}x{h}: 3 kart bulunmalı");
            assert_eq!(cards[0].matched_id, Some(3123), "{w}x{h}: slot 0 #3123");
            assert_eq!(cards[0].bound_slot.as_deref(), Some("R"), "{w}x{h}: #3123 -> R (İnfaz)");
            assert_eq!(cards[1].matched_id, Some(3060), "{w}x{h}: slot 1 #3060");
            assert_eq!(cards[1].bound_slot.as_deref(), Some("Q"), "{w}x{h}: #3060 -> Q (Işık Atışı)");
            assert_eq!(cards[2].matched_id, Some(1097), "{w}x{h}: slot 2 #1097");
            let four=Image{w,h,bgra:std::fs::read(fixtures_dir.join(format!("cards4_{w}x{h}.bgra"))).unwrap()};
            assert!(crate::scan_policy::title_row(&four.crop(crate::ocr_windows::BAND_X,(0.415,0.505))));
            let (detected,_)=scan_frame(&reader,&four,BAND_Y_AUTO,&card_index,&ability_index,2).unwrap();
            println!("FOUR {w}x{h} {:?}",detected.iter().map(|c| c.matched_id).collect::<Vec<_>>());
            assert_eq!(detected.iter().map(|c| c.matched_id).collect::<Vec<_>>(),vec![Some(3123),Some(3060),Some(1097),Some(1030)]);
            assert_eq!(cards[2].bound_slot, None, "{w}x{h}: #1097 gövde okumamalı");

            if w == 1920 && h == 1080 {
                let out_path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/e2e-ocr-output.json");
                let json = serde_json::to_string_pretty(&cards).unwrap();
                std::fs::write(out_path, json).unwrap();
            }
        }
    }

    fn load_dictionary_abilities(champion_key: &str) -> Vec<AbilitySlotName> {
        let dict_path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../crates/blz-core/data/abilityDictionary.json");
        let raw = std::fs::read_to_string(&dict_path).expect("yetenekler.json okunamadı");
        let val: serde_json::Value = serde_json::from_str(&raw).expect("yetenekler.json parse edilemedi");
        let champs = val["sampiyonlar"].as_array().expect("sampiyonlar dizisi bekleniyordu");
        let champ = champs
            .iter()
            .find(|c| c["key"].as_str().is_some_and(|k| k.eq_ignore_ascii_case(champion_key)))
            .unwrap_or_else(|| panic!("Şampiyon bulunamadı: {champion_key}"));
        champ["yetenekler"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|y| {
                let slot = y["tus"].as_str()?;
                if !matches!(slot, "Q" | "W" | "E" | "R") {
                    return None;
                }
                Some(AbilitySlotName {
                    slot: slot.to_string(),
                    name_tr: y["adTr"].as_str().unwrap_or_default().to_string(),
                    name_en: y["adEn"].as_str().unwrap_or_default().to_string(),
                })
            })
            .collect()
    }

    #[test]
    fn loads_and_clears_abilities_for_multiple_champions_from_dictionary() {
        use crate::ocr_windows::match_bound_slot;

        // Tüm 173 şampiyonun Q/W/E/R adlarının yüklenebildiğini doğrula.
        let dict_path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../crates/blz-core/data/abilityDictionary.json");
        let raw = std::fs::read_to_string(&dict_path).expect("yetenekler.json okunamadı");
        let val: serde_json::Value = serde_json::from_str(&raw).expect("yetenekler.json parse edilemedi");
        let champs = val["sampiyonlar"].as_array().unwrap();
        assert_eq!(champs.len(), 173);

        let (tx, _rx) = mpsc::channel();
        let overlay = Overlay {
            shared: Arc::new(Mutex::new(Shared::default())),
            manual: Mutex::new(tx),
        };

        let samples = [
            ("zed", "Keskin Shuriken", "Razor Shuriken", "Q"),
            ("syndra", "İrade Gücü", "Force of Will", "W"),
            ("chogath", "Ziyafet", "Feast", "R"),
            ("nunu", "Büsbüyük Kartopu", "Biggest Snowball Ever!", "W"),
            ("gangplank", "Top Salvosu", "Cannon Barrage", "R"),
            ("lucian", "İnfaz", "The Culling", "R"),
        ];

        for (key, sample_tr, sample_en, expected_slot) in samples {
            let abilities = load_dictionary_abilities(key);
            assert_eq!(abilities.len(), 4, "{key}: Q/W/E/R 4 yetenek olmalı");
            // Önce açık kart simüle et; şampiyon değişince temizlenmeli.
            {
                let mut s = overlay.shared.lock().unwrap();
                s.tracker.update(cards([3123, 3060, 1097]));
                assert!(s.tracker.is_open());
            }

            let changed = overlay.set_abilities_for_champion(key, abilities);
            assert!(changed, "{key}: şampiyon değişimi algılanmalı");

            let (active_key, tracker_open, ability_index) = {
                let s = overlay.shared.lock().unwrap();
                (s.active_champion_key.clone(), s.tracker.is_open(), s.ability_index.clone())
            };
            assert_eq!(active_key, key);
            assert!(!tracker_open, "{key}: şampiyon değişince açık kart tracker temizlenmeli");

            let (matched_tr, _, _) = match_bound_slot(&format!("{sample_tr} yeteneğin 50 Yetenek Hızı kazanır"), &ability_index);
            assert_eq!(matched_tr.as_deref(), Some(expected_slot), "{key} TR eşleşmesi");

            let (matched_en, _, _) = match_bound_slot(&format!("Your {sample_en} gains 50 Ability Haste"), &ability_index);
            assert_eq!(matched_en.as_deref(), Some(expected_slot), "{key} EN eşleşmesi");
        }

        // Aynı şampiyon tekrar gelirse tracker bozulmamalı.
        assert!(!overlay.set_abilities_for_champion("lucian", load_dictionary_abilities("lucian")));

        // Şampiyon boşaldığında (maç bitti) tüm yetenekler temizlenmeli.
        assert!(overlay.set_abilities_for_champion("", vec![]));
        let s = overlay.shared.lock().unwrap();
        assert!(s.active_champion_key.is_empty());
        assert!(s.ability_index.is_empty());
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn skips_redundant_body_ocr_on_unchanged_cards_and_rereads_rerolled_slot() {
        use crate::ocr_windows::{engine::Reader, BAND_Y_AUTO, Image};
        let fixtures_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/ocr-fixtures");
        let bgra = std::fs::read(fixtures_dir.join("cards3_1920x1080.bgra")).expect("1080p fixture okunamadı");
        let full = Image { bgra, w: 1920, h: 1080 };
        let catalog = vec![
            AugmentCatalogEntry {
                id: 3123,
                api_name: "JeweledBracelet".into(),
                name_tr: "Mücevherli Bileklik".into(),
                name_en: "Jeweled Bracelet".into(),
                desc_tr: String::new(),
                tier: "Gold".into(),
                icon_url: String::new(),
            },
            AugmentCatalogEntry {
                id: 3060,
                api_name: "OneHitWonder".into(),
                name_tr: "Tek Kişilik Dev Kadro".into(),
                name_en: "One Hit Wonder".into(),
                desc_tr: String::new(),
                tier: "Gold".into(),
                icon_url: String::new(),
            },
            AugmentCatalogEntry {
                id: 1097,
                api_name: "WitchfulThinking".into(),
                name_tr: "Abra Kadabra".into(),
                name_en: "Witchful Thinking".into(),
                desc_tr: String::new(),
                tier: "Silver".into(),
                icon_url: String::new(),
            },
        ];
        let card_index = CardIndex::new(&catalog);
        let ability_index = AbilityIndex::new(load_dictionary_abilities("lucian"));
        let reader = Reader::new().expect("Windows TR OCR başlatılamadı");

        let mut tracker = CardTracker::default();
        let (first_cards, first_bound_ms) =
            scan_frame_with_tracker(&reader, &full, BAND_Y_AUTO, &card_index, &ability_index, 2, Some(&tracker))
                .expect("ilk tarama");
        assert!(first_bound_ms > 0, "ilk taramada gövde OCR çalışmalı");
        assert!(matches!(tracker.update(first_cards), Some(Change::Shown(_))));

        // İkinci tarama aynı karede: değişmeyen kartlar önbellekten gelir, bound_ms == 0 olmalı.
        let (second_cards, second_bound_ms) =
            scan_frame_with_tracker(&reader, &full, BAND_Y_AUTO, &card_index, &ability_index, 2, Some(&tracker))
                .expect("ikinci tarama");
        assert_eq!(second_bound_ms, 0, "değişmeyen kartlarda gövde OCR tekrar çalışmamalı");
        assert_eq!(second_cards[0].bound_slot.as_deref(), Some("R"));
        assert_eq!(second_cards[1].bound_slot.as_deref(), Some("Q"));

        // Tek slot reroll simülasyonu: slot 0 aynı (#3123), slot 1 farklı bir bağlı kart (#2054).
        let mut rerolled = vec![
            OcrCardDetection { slot_index: 0, matched_id: Some(3123), ..Default::default() },
            OcrCardDetection { slot_index: 1, matched_id: Some(2054), ..Default::default() },
            OcrCardDetection { slot_index: 2, matched_id: Some(1097), ..Default::default() },
        ];
        let reused = tracker.reuse_cached_bound_slots(&mut rerolled, false);
        assert_eq!(reused, 1, "yalnız değişmeyen slot 0 (#3123) önbellekten alınmalı");
        assert_eq!(rerolled[0].bound_slot.as_deref(), Some("R"));
        assert!(rerolled[1].body_text.is_none(), "reroll edilen slot 1 yeniden okunmaya açık olmalı");
    }

    #[test]
    fn regression_failed_ocr_is_not_cached() {
        let mut tracker = CardTracker::default();
        let failed_cards = vec![
            // Boş body_text -> önbelleğe alınmamalı
            OcrCardDetection {
                slot_index: 0,
                matched_id: Some(3060),
                body_text: Some("   ".into()),
                bound_slot: Some("Q".into()),
                bound_confidence: Some(0.95),
                body_fingerprint: Some(12345),
                ..Default::default()
            },
            // Geçersiz bound_slot (None) -> önbelleğe alınmamalı
            OcrCardDetection {
                slot_index: 1,
                matched_id: Some(3123),
                body_text: Some("İnfaz kritik vurur".into()),
                bound_slot: None,
                bound_confidence: Some(0.92),
                body_fingerprint: Some(22345),
                ..Default::default()
            },
            // Düşük güven (< 0.78) -> önbelleğe alınmamalı
            OcrCardDetection {
                slot_index: 2,
                matched_id: Some(2054),
                body_text: Some("Işık Atışı".into()),
                bound_slot: Some("Q".into()),
                bound_confidence: Some(0.55),
                body_fingerprint: Some(32345),
                ..Default::default()
            },
        ];
        tracker.update(failed_cards);

        let mut next = vec![
            OcrCardDetection { slot_index: 0, matched_id: Some(3060), body_fingerprint: Some(12345), ..Default::default() },
            OcrCardDetection { slot_index: 1, matched_id: Some(3123), body_fingerprint: Some(22345), ..Default::default() },
            OcrCardDetection { slot_index: 2, matched_id: Some(2054), body_fingerprint: Some(32345), ..Default::default() },
        ];
        assert_eq!(tracker.reuse_cached_bound_slots(&mut next, false), 0, "başarısız OCR önbellekten dönmemeli");
        assert!(next.iter().all(|c| c.bound_slot.is_none()));

        // Geçerli sonuç önbellekten dönmeli
        let valid_cards = vec![
            OcrCardDetection {
                slot_index: 0,
                matched_id: Some(3060),
                body_text: Some("Işık Atışı yeteneğin 100 Hız kazanır.".into()),
                bound_slot: Some("Q".into()),
                bound_confidence: Some(0.92),
                bound_source: Some("ocr".into()),
                body_fingerprint: Some(999),
                ..Default::default()
            },
        ];
        tracker.update(valid_cards);
        let mut reuse_check = vec![OcrCardDetection {
            slot_index: 0,
            matched_id: Some(3060),
            body_fingerprint: Some(999),
            ..Default::default()
        }];
        assert_eq!(tracker.reuse_cached_bound_slots(&mut reuse_check, false), 1);
        assert_eq!(reuse_check[0].bound_slot.as_deref(), Some("Q"));
    }

    #[test]
    fn regression_controlled_retry_backoff_slows_after_three_retries() {
        let mut tracker = CardTracker::default();
        // İlk deneme: hemen izinli
        assert!(tracker.should_retry_bound_slot(0, 3060, 1000, false));
        tracker.record_bound_attempt(0, 3060, false, 1000);

        // 1. tekrar: 300ms dolmadan yasak, 300ms sonra izinli
        assert!(!tracker.should_retry_bound_slot(0, 3060, 1250, false));
        assert!(tracker.should_retry_bound_slot(0, 3060, 1300, false));
        tracker.record_bound_attempt(0, 3060, false, 1300);

        // 2. tekrar: 700ms dolmadan yasak, 700ms sonra izinli
        assert!(!tracker.should_retry_bound_slot(0, 3060, 1950, false));
        assert!(tracker.should_retry_bound_slot(0, 3060, 2000, false));
        tracker.record_bound_attempt(0, 3060, false, 2000);

        // 3. tekrar: 1500ms dolmadan yasak, 1500ms sonra izinli
        assert!(!tracker.should_retry_bound_slot(0, 3060, 3400, false));
        assert!(tracker.should_retry_bound_slot(0, 3060, 3500, false));
        tracker.record_bound_attempt(0, 3060, false, 3500);

        // Üç tekrardan sonra beş saniye bekle.
        assert!(!tracker.should_retry_bound_slot(0, 3060, 8499, false));
        assert!(tracker.should_retry_bound_slot(0, 3060, 8500, false));
        // Manuel yeniden tarama her zaman önbellek ve sınırı aşmalı
        assert!(tracker.should_retry_bound_slot(0, 3060, 999_999, true));
    }

    #[test]
    fn regression_visual_fingerprint_invalidates_cache_on_ability_change_but_ignores_noise() {
        use crate::ocr_windows::Image;

        let make_img = |pattern: u8| -> Image {
            let (w, h) = (1000u32, 800u32);
            let mut bgra = vec![30u8; (w * h * 4) as usize];
            for y in 0..h {
                for x in 0..w {
                    let i = ((y * w + x) * 4) as usize;
                    let v = match pattern {
                        0 => if (x / 20 + y / 20) % 2 == 0 { 220 } else { 40 },
                        // Küçük görsel gürültü / parlama (aynı yapı, +/- 4 parlaklık)
                        1 => if (x / 20 + y / 20) % 2 == 0 { 224 } else { 44 },
                        // Tamamen farklı yetenek metni yerleşimi
                        _ => if (x * 3 + y) % 55 < 25 { 240 } else { 20 },
                    };
                    bgra[i] = v;
                    bgra[i + 1] = v;
                    bgra[i + 2] = v;
                    bgra[i + 3] = 255;
                }
            }
            Image { bgra, w, h }
        };

        let fp_base = body_visual_fingerprint(&make_img(0), 0.5, 0.47);
        let fp_noise = body_visual_fingerprint(&make_img(1), 0.5, 0.47);
        let fp_changed = body_visual_fingerprint(&make_img(2), 0.5, 0.47);

        assert!(!fingerprint_changed(Some(fp_base), Some(fp_noise)), "küçük görsel gürültü önbelleği bozmamalı");
        assert!(fingerprint_changed(Some(fp_base), Some(fp_changed)), "gerçek metin değişimi önbelleği geçersiz kılmalı");

        let mut tracker = CardTracker::default();
        tracker.update(vec![OcrCardDetection {
            slot_index: 0,
            matched_id: Some(3060),
            body_text: Some("Işık Atışı".into()),
            bound_slot: Some("Q".into()),
            bound_confidence: Some(0.95),
            bound_source: Some("ocr".into()),
            body_fingerprint: Some(fp_base),
            ..Default::default()
        }]);

        // Gürültülü görüntü -> önbellek korunur
        let mut with_noise = vec![OcrCardDetection {
            slot_index: 0,
            matched_id: Some(3060),
            body_fingerprint: Some(fp_noise),
            ..Default::default()
        }];
        assert_eq!(tracker.reuse_cached_bound_slots(&mut with_noise, false), 1);

        // Manuel yeniden tarama -> önbelleği aşar
        let mut manual_scan = vec![OcrCardDetection {
            slot_index: 0,
            matched_id: Some(3060),
            body_fingerprint: Some(fp_noise),
            ..Default::default()
        }];
        assert_eq!(tracker.reuse_cached_bound_slots(&mut manual_scan, true), 0);

        // Değişmiş yetenek görüntüsü -> önbellek geçersiz kalır
        let mut with_change = vec![OcrCardDetection {
            slot_index: 0,
            matched_id: Some(3060),
            body_fingerprint: Some(fp_changed),
            ..Default::default()
        }];
        assert_eq!(tracker.reuse_cached_bound_slots(&mut with_change, false), 0);
    }
}
