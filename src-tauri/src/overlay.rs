//! Oyun içi pencereler ve otomatik kart taraması.
//!
//! İki iş parçacığı çalışır: biri kısayolları, kart tıklamalarını ve pencere görünürlüğünü
//! izler; diğeri ekranı okuyup sonucu `blz:scan` olayıyla tüm pencerelere yollar.

use crate::models::{AugmentCatalogEntry, OcrCardDetection, OcrScanResult};
use crate::ocr_windows::CardIndex;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};

/// Kartların ekranda kalıp kalmadığını ve hangisinin alındığını izler.
/// Kart ölçüleri iki komşu kart arasındaki mesafeye (px) oranlıdır; Arena ve Şamata'da
/// kart boyu farklı, bu oranlar aynıdır.
const CARD_HALF_WIDTH: f64 = 0.45;
const CARD_ABOVE_TITLE: f64 = 0.71;
const CARD_BELOW_TITLE: f64 = 0.76;

/// Komşu kart mesafesi, pencere genişliğine oranlı.
fn pitch(cards: &[OcrCardDetection]) -> f64 {
    match (cards.first(), cards.last()) {
        (Some(a), Some(b)) if cards.len() == 3 => (b.center_x - a.center_x) / 2.0,
        _ => 0.25,
    }
}

#[derive(Default)]
pub struct CardTracker {
    current: Vec<OcrCardDetection>,
    misses: u8,
    clicked: Option<usize>,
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
        let same = |a: &OcrCardDetection, b: &OcrCardDetection| a.slot_index == b.slot_index && a.matched_id == b.matched_id;
        let unchanged = cards
            .iter()
            .filter(|c| c.matched_id.is_some())
            .all(|c| self.current.iter().any(|old| same(old, c)));
        // Diğer kartlar aynıysa bu turda okunamayan kart için önceki okuma geçerlidir.
        if unchanged {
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
    auto: bool,
    tracker: CardTracker,
    hud_wanted: bool,
    hud_locked: bool,
}

pub struct Overlay {
    pub shared: Arc<Mutex<Shared>>,
    manual: Mutex<Sender<()>>,
}

impl Overlay {
    pub fn configure(&self, catalog: &[AugmentCatalogEntry], auto: bool) {
        let index = Arc::new(CardIndex::new(catalog));
        let mut s = self.shared.lock().unwrap();
        s.index = index;
        s.auto = auto;
    }

    pub fn request_scan(&self) {
        let _ = self.manual.lock().unwrap().send(());
    }
}

#[cfg(target_os = "windows")]
pub use win::{set_hud_locked, start, toggle_hud};

#[cfg(target_os = "windows")]
mod win {
    use super::*;
    use crate::ocr_windows::engine::{capture, game_area, game_window, primary_screen, Area, Reader};
    use crate::ocr_windows::{BAND_X, BAND_Y_AUTO, BAND_Y_MANUAL};
    use std::time::{Duration, Instant};
    use tauri::{AppHandle, Emitter, Manager};
    use windows::Win32::Foundation::{HWND, POINT};
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetCursorPos, GetForegroundWindow, GetWindowThreadProcessId, IsWindowVisible, SetWindowPos,
        ShowWindow, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE,
    };

    /// Kart yokken seyrek, kart varken (yenileme ve kapanış için) sık bakılır.
    const SCAN_IDLE: Duration = Duration::from_millis(1800);
    const SCAN_OPEN: Duration = Duration::from_millis(900);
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

    fn is_ours(hwnd: HWND) -> bool {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        pid == std::process::id()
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
            // Tıklama yalnızca kartlar açıkken ve oyun öndeyken değerlendirilir.
            if pressed[3] {
                let mut s = shared.lock().unwrap();
                if s.tracker.is_open() {
                    let area = game_window().filter(|g| *g == foreground).and_then(game_area);
                    let mut p = POINT::default();
                    if let (Some(a), Ok(())) = (area, unsafe { GetCursorPos(&mut p) }) {
                        let (w, h) = (a.w as f64, a.h as f64);
                        s.tracker.click((p.x - a.x) as f64 / w, (p.y - a.y) as f64 / h, w / h);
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
                let playing = game_window().map_or(true, |g| g == foreground || is_ours(foreground));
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
        loop {
            let wait = if shared.lock().unwrap().tracker.is_open() { SCAN_OPEN } else { SCAN_IDLE };
            let manual = match rx.recv_timeout(wait) {
                Ok(()) => true,
                Err(mpsc::RecvTimeoutError::Timeout) => false,
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            };
            let (index, auto, open) = {
                let s = shared.lock().unwrap();
                (s.index.clone(), s.auto, s.tracker.is_open())
            };
            let game = game_window();
            let in_front = game.is_some_and(|g| g == unsafe { GetForegroundWindow() });
            // Oyun önde değilken ekranda ne varsa ona bakılmaz.
            // Oyun kapandıysa açık kalan rozetler için kapanana kadar bakılır.
            let due = (in_front && (auto || open)) || (game.is_none() && open);
            if index.is_empty() || !(manual || due) {
                continue;
            }

            let start = Instant::now();
            let area = game.and_then(game_area).unwrap_or_else(primary_screen);
            let band_y = if manual { BAND_Y_MANUAL } else { BAND_Y_AUTO };
            let px = |r: f64, size: i32| (r * size as f64) as i32;
            let band = Area {
                x: area.x + px(BAND_X.0, area.w),
                y: area.y + px(band_y.0, area.h),
                w: px(BAND_X.1 - BAND_X.0, area.w),
                h: px(band_y.1 - band_y.0, area.h),
            };
            if reader.is_none() {
                reader = Some(Reader::new());
            }
            let read = match reader.as_ref().unwrap() {
                Ok(r) => capture(band).and_then(|img| r.read_cards(&img, band_y, &index, if manual { 1 } else { 2 })),
                Err(e) => Err(e.clone()),
            };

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
                    let change = if missing { None } else { shared.lock().unwrap().tracker.update(cards) };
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
                            result.error = Some("Ekranda kart bulunamadı. Üç kart da görünürken F9'a bas.".to_string());
                        }
                        None if manual => result.cards = shared.lock().unwrap().tracker.current.clone(),
                        None => continue,
                    }
                }
                // Otomatik taramada her turda aynı hatayı yağdırma.
                Err(_) if !manual => continue,
                Err(e) => result.error = Some(e),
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
}
