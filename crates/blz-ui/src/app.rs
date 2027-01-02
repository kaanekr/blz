//! Uygulama durumu ve pencereler. Etkiler React'teki bağımlılık listeleriyle aynı anlarda çalışır;
//! pahalı öneri hesapları `Memo` ile tutulur.
use crate::archive::append_tick;
use crate::bridge::{self, ScoutTarget, SelectionState};
use crate::components::augment_advisor::AugmentAdvisor;
use crate::components::card_badges::CardBadges;
use crate::components::coach_panel::CoachPanel;
use crate::components::item_advisor::ItemAdvisor;
use crate::components::item_plan::PlanProps;
use crate::components::lobby_scout::LobbyScout;
use crate::components::overlay_view::OverlayView;
use crate::components::replay_panel::ReplayPanel;
use crate::components::review_button::{ReviewButton, ReviewKind};
use crate::components::settings_modal::SettingsModal;
use crate::components::simulation_panel::SimulationPanel;
use crate::components::spell_panel::SpellPanel;
use crate::components::threat_meter::ThreatMeter;
use crate::components::training_panel::TrainingPanel;
use crate::icons::{Activity, FlaskConical, Layers, Radio, Settings};
use crate::keyed_for::KeyedFor;
use crate::storage::{self, load_build_style, load_json_storage, save_build_style};
use crate::training::{use_training, Training};
use crate::{hooks, hooks::set_if_changed};
use blz_core::data::augments::{augment_catalog, catalog_for_mode, merge_remote_catalog};
use blz_core::data::items::{can_recommend_item, find_item, game_data_version, Item, ItemKind};
use blz_core::data::mock::{mock_scenarios, MockScenario};
use blz_core::data::opgg::OpggData;
use blz_core::engine::ability_bridge::extract_champion_abilities;
use blz_core::engine::bound_slots::{reconcile_bound_slots, set_manual_bound_slot, BoundSlotMap};
use blz_core::engine::build_profile::{build_profile, BuildProfile};
use blz_core::engine::build_styles::{style_options, BuildStyle};
use blz_core::engine::coach::{build_coach_request, load_abilities, parse_coach_reply, CoachAdvice, CoachPick};
use blz_core::engine::coach_chat::{
    coach_topics, complete_offer, current_coach_history, parse_question_reply, question_prompt_with_options, CoachShortcut, Topic, Turn,
};
use blz_core::engine::items::{alternative_items, optional_buys, rate_item, recommend_situational_items, uses_opgg, OptionalBuys};
use blz_core::engine::live_v5::{recommend_live_v5, BoundSlots};
use blz_core::engine::replay::{freeze_decision, purchases_before, with_recommendation, PurchaseMemory, Session};
use blz_core::engine::review::{card_choice, item_choice, match_frame, Frame, ReviewLog};
use blz_core::engine::scan_session::scan_session;
use blz_core::engine::simulation::{advance, buy_item, deal_cards, remove_item, start_simulation, why_not_buy, Decision};
use blz_core::engine::threats::{analyze_enemy_threats, list_enemies};
use blz_core::js::{desc, unique};
use blz_core::types::*;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Serialize;
use serde_json::{json, Value};
use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

/// Pencerenin gösterdiği görünüm (`?mode=`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Main,
    Overlay,
    Cards,
}

impl View {
    pub fn from_mode(mode: Option<&str>) -> Self {
        match mode {
            Some("overlay") => Self::Overlay,
            Some("cards") => Self::Cards,
            _ => Self::Main,
        }
    }
}

const LLM_KEY: &str = "blz_llm_settings";
const RIOT_KEY: &str = "blz_riot_settings";
const AUTO_SCAN_KEY: &str = "blz_auto_scan";

fn default_llm_settings() -> LlmSettings {
    LlmSettings {
        enabled: true,
        provider: "agy".into(),
        api_key: String::new(),
        model: "gemini-4-hydrogen-low".into(),
        base_url: String::new(),
    }
}

fn default_riot_settings() -> RiotApiSettings {
    RiotApiSettings {
        api_key: String::new(),
        platform: "TR1".into(),
    }
}

/// Eski varsayılan model adı kayıtlıysa yenisine taşınır.
fn migrate_llm_settings(mut saved: LlmSettings) -> LlmSettings {
    if saved.provider == "agy" && saved.model == "gemini-4-carbon-low" {
        saved.model = default_llm_settings().model;
    }
    saved
}

/// Maç kaydının paylaşılan günlüğü; kimliği değişince yeni maç sayılır.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<ReviewLog>>);

impl PartialEq for Log {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Log {
    fn with<R>(&self, f: impl FnOnce(&mut ReviewLog) -> R) -> R {
        f(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// IndexedDB'ye yazılmakta olan maç.
struct Recording {
    session: Session,
    last: f64,
    signature: String,
    serial: u32,
    written: Rc<Cell<bool>>,
}

#[derive(Clone, Copy)]
struct State {
    view: View,
    catalog: RwSignal<Vec<AugmentCatalogEntry>>,
    catalog_source: RwSignal<String>,
    lcu: RwSignal<Option<LcuStatus>>,
    live_snapshot: RwSignal<Option<LiveGameSnapshot>>,
    use_simulation: RwSignal<bool>,
    scenario_id: RwSignal<String>,
    current_scenario: Memo<usize>,
    sim_snapshot: RwSignal<LiveGameSnapshot>,
    decisions: RwSignal<Vec<Decision>>,
    sim_message: RwSignal<String>,
    bound_slots: RwSignal<BoundSlotMap>,
    offered_ids: RwSignal<Vec<i64>>,
    picked_ids: RwSignal<Vec<i64>>,
    /// Boşsa tüm rakipler; doluysa yalnızca seçilen rakiplere göre öneri yapılır.
    focus_ids: RwSignal<Vec<String>>,
    build_style: RwSignal<BuildStyle>,
    plan: RwSignal<ItemPlan>,
    last_match: StoredValue<Option<(String, f64)>>,
    scanning: RwSignal<bool>,
    auto_scan: RwSignal<bool>,
    scan_error: RwSignal<Option<String>>,
    cards_open: RwSignal<bool>,
    hud_locked: RwSignal<bool>,
    was_live: StoredValue<bool>,
    poll: StoredValue<Option<Rc<dyn Fn()>>, LocalStorage>,
    last_scan: RwSignal<Option<OcrScanResult>>,
    overlay_open: RwSignal<bool>,
    export_msg: RwSignal<Option<String>>,
    exporting: RwSignal<bool>,
    settings_open: RwSignal<bool>,
    llm_settings: RwSignal<LlmSettings>,
    riot_settings: RwSignal<RiotApiSettings>,
    scout_reports: RwSignal<Vec<PlayerScoutReport>>,
    scout_loading: RwSignal<bool>,
    scout_error: RwSignal<Option<String>>,
    coach_advice: RwSignal<Option<CoachAdvice>>,
    coach_error: RwSignal<String>,
    coach_ticket: StoredValue<u64>,
    conversation: RwSignal<Vec<Turn>>,
    pending_question: RwSignal<String>,
    chat_epoch: RwSignal<u32>,
    opgg: RwSignal<Option<OpggData>>,
    archive_error: RwSignal<String>,
    recording: StoredValue<Option<Recording>, LocalStorage>,
    opgg_status: RwSignal<String>,
    opgg_ticket: StoredValue<u64>,
    llm_loading: RwSignal<bool>,
    asked_key: RwSignal<String>,

    active_snapshot: Memo<LiveGameSnapshot>,
    mode_catalog: Memo<Vec<AugmentCatalogEntry>>,
    picked_augments: Memo<Vec<AugmentCatalogEntry>>,
    enemies: Memo<Vec<LivePlayer>>,
    threats: Memo<ThreatProfile>,
    build: Memo<BuildProfile>,
    item_recs: Memo<Vec<ItemRecommendation>>,
    situational: Memo<OptionalBuys>,
    plan_options: Memo<Vec<ItemRecommendation>>,
    card_count: Memo<usize>,
    bound_by_augment: Memo<BoundSlots>,
    augment_recs: Memo<Vec<AugmentRecommendation>>,
    coach_key: Memo<String>,
    topics: Memo<Vec<Topic>>,
    coach_match: Memo<String>,
    review_log: Memo<Log>,
    frame: Memo<Frame>,
}

fn scenario(index: usize) -> &'static MockScenario {
    &mock_scenarios()[index]
}

fn sorted_ids(players: &[LivePlayer]) -> Vec<&str> {
    let mut ids: Vec<&str> = players.iter().map(|p| p.riot_id.as_str()).collect();
    ids.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    ids
}

fn card_count_for(champion: &str, mode: GameMode) -> usize {
    if champion.to_lowercase() == "jhin" && mode == GameMode::AramMayhem {
        4
    } else {
        3
    }
}

impl State {
    fn new(view: View) -> Self {
        let tauri = bridge::is_tauri_runtime();
        let catalog = RwSignal::new(augment_catalog().to_vec());
        let lcu = RwSignal::new(None::<LcuStatus>);
        let live_snapshot = RwSignal::new(None::<LiveGameSnapshot>);
        // Masaüstünde canlı veriyle başlar; tarayıcı önizlemesinde simülasyonla.
        let use_simulation = RwSignal::new(!tauri);
        let scenario_id = RwSignal::new(mock_scenarios()[0].id.clone());
        let current_scenario = Memo::new(move |_| scenario_id.with(|id| mock_scenarios().iter().position(|s| &s.id == id).unwrap_or(0)));
        let sim_snapshot = RwSignal::new(scenario(0).snapshot.clone());
        let bound_slots = RwSignal::new(BoundSlotMap::new());
        let offered_ids = RwSignal::new(Vec::<i64>::new());
        let picked_ids = RwSignal::new(Vec::<i64>::new());
        let focus_ids = RwSignal::new(Vec::<String>::new());
        let build_style = RwSignal::new(BuildStyle::Auto);
        let plan = RwSignal::new(ItemPlan::default());
        let opgg = RwSignal::new(None::<OpggData>);
        let chat_epoch = RwSignal::new(0_u32);

        let lcu_mode = Memo::new(move |_| lcu.with(|l| l.as_ref().map(|l| l.game_mode)));
        let raw_snapshot = Memo::new(move |_| {
            let decorate = |mut s: LiveGameSnapshot| {
                s.build_style = Some(build_style.get());
                s.learned = None;
                s.plan = Some(plan.get());
                s
            };
            if use_simulation.get() {
                return decorate(sim_snapshot.get());
            }
            let Some(mut live) = live_snapshot.get().filter(|s| s.connected) else {
                return LiveGameSnapshot::default();
            };
            // Canlı API Şamata'yı bazen düz ARAM bildirir; istemcideki kuyruk bilgisi daha kesindir.
            if lcu_mode.get() == Some(GameMode::AramMayhem) && matches!(live.game_mode, GameMode::Aram | GameMode::Unknown) {
                live.game_mode = GameMode::AramMayhem;
            }
            decorate(live)
        });
        // Commit the previous recommendation only after scoring this snapshot.
        // Reading it untracked avoids feeding today's ranking back into itself.
        let previous = StoredValue::new(None::<PurchaseMemory>);
        let purchases = Memo::new(move |_| {
            let epoch = json!([chat_epoch.get(), use_simulation.get(), current_scenario.get()]).to_string();
            raw_snapshot.with(|s| previous.with_value(|last| purchases_before(s, last.as_ref(), &epoch)))
        });
        let active_snapshot = Memo::new(move |_| {
            let mut s = raw_snapshot.get();
            s.skipped_buys = purchases.with(|p| p.skipped.clone());
            s
        });
        let game_mode = Memo::new(move |_| active_snapshot.with(|s| s.game_mode));
        let active_champion = Memo::new(move |_| active_snapshot.with(|s| s.active_champion.clone()));

        let mode_catalog = Memo::new(move |_| catalog.with(|c| catalog_for_mode(c, game_mode.get())));
        let picked_augments = Memo::new(move |_| {
            picked_ids.with(|ids| mode_catalog.with(|c| c.iter().filter(|a| ids.contains(&a.id)).cloned().collect::<Vec<_>>()))
        });
        let enemies = Memo::new(move |_| active_snapshot.with(|s| list_enemies(s).into_iter().cloned().collect::<Vec<_>>()));
        let threats = Memo::new(move |_| active_snapshot.with(|s| focus_ids.with(|f| analyze_enemy_threats(s, f))));
        let build = Memo::new(move |_| active_snapshot.with(|s| picked_augments.with(|p| threats.with(|t| build_profile(s, p, t)))));
        let item_recs = Memo::new(move |_| {
            if view == View::Cards {
                return Vec::new();
            }
            active_snapshot
                .with(|s| picked_augments.with(|p| threats.with(|t| opgg.with(|o| recommend_situational_items(s, p, t, o.as_ref())))))
        });
        if view != View::Cards {
            Effect::new(move |_| {
                if raw_snapshot.with(|s| s.game_mode == GameMode::AramMayhem && s.players.iter().any(|p| p.is_active_player)) {
                    let next = item_recs.with(|items| items.first().map(|item| item.item_id));
                    previous.set_value(Some(with_recommendation(purchases.get(), next)));
                }
            });
        }
        let situational = Memo::new(move |_| {
            active_snapshot.with(|s| picked_augments.with(|p| threats.with(|t| item_recs.with(|i| optional_buys(s, p, t, i)))))
        });
        let plan_options = Memo::new(move |_| {
            if view != View::Main {
                return Vec::new();
            }
            active_snapshot
                .with(|s| picked_augments.with(|p| threats.with(|t| opgg.with(|o| alternative_items(s, p, t, &[], o.as_ref(), 200)))))
        });
        let card_count = Memo::new(move |_| {
            let offered = offered_ids.with(Vec::len);
            if matches!(offered, 3 | 4) {
                offered
            } else {
                active_champion.with(|c| card_count_for(c, game_mode.get()))
            }
        });
        let bound_by_augment = Memo::new(move |_| {
            bound_slots.with(|slots| {
                slots
                    .values()
                    .filter_map(|entry| Some((entry.augment_id, entry.slot?)))
                    .collect::<BoundSlots>()
            })
        });
        let augment_recs = Memo::new(move |_| {
            offered_ids.with(|offered| {
                if !offered.iter().any(|id| *id != 0) {
                    return Vec::new();
                }
                active_snapshot.with(|s| {
                    picked_augments.with(|p| {
                        mode_catalog.with(|c| {
                            threats.with(|t| {
                                opgg.with(|o| bound_by_augment.with(|b| recommend_live_v5(offered, s, p, c, t, o.as_ref(), b, None)))
                            })
                        })
                    })
                })
            })
        });
        let coach_key = Memo::new(move |_| {
            build.with(|b| {
                enemies.with(|e| {
                    json!([
                        b.champ.id,
                        b.owned.iter().map(|i| i.id).collect::<Vec<_>>(),
                        offered_ids.get(),
                        bound_by_augment.get(),
                        active_snapshot.with(|s| json!([s.plan, s.skipped_buys])),
                        picked_ids.get(),
                        focus_ids.get(),
                        build_style.get(),
                        sorted_ids(e),
                    ])
                    .to_string()
                })
            })
        });
        let topics = Memo::new(move |_| mode_catalog.with(|c| coach_topics(game_mode.get(), c)));
        let coach_match = Memo::new(move |_| {
            enemies.with(|e| json!([chat_epoch.get(), use_simulation.get(), active_champion.get(), sorted_ids(e)]).to_string())
        });
        let review_log = Memo::new(move |_| {
            chat_epoch.track();
            use_simulation.track();
            current_scenario.track();
            Log::default()
        });
        let frame = Memo::new(move |_| active_snapshot.with(|s| picked_augments.with(|p| match_frame(s, p))));

        Self {
            view,
            catalog,
            catalog_source: RwSignal::new(format!("yama {}", game_data_version())),
            lcu,
            live_snapshot,
            use_simulation,
            scenario_id,
            current_scenario,
            sim_snapshot,
            decisions: RwSignal::new(Vec::new()),
            sim_message: RwSignal::new(String::new()),
            bound_slots,
            offered_ids,
            picked_ids,
            focus_ids,
            build_style,
            plan,
            last_match: StoredValue::new(None),
            scanning: RwSignal::new(false),
            auto_scan: RwSignal::new(storage::get(AUTO_SCAN_KEY).as_deref() != Some("0")),
            scan_error: RwSignal::new(None),
            cards_open: RwSignal::new(false),
            hud_locked: RwSignal::new(false),
            was_live: StoredValue::new(false),
            poll: StoredValue::new_local(None),
            last_scan: RwSignal::new(None),
            overlay_open: RwSignal::new(false),
            export_msg: RwSignal::new(None),
            exporting: RwSignal::new(false),
            settings_open: RwSignal::new(false),
            llm_settings: RwSignal::new(migrate_llm_settings(load_json_storage(LLM_KEY, default_llm_settings()))),
            riot_settings: RwSignal::new(load_json_storage(RIOT_KEY, default_riot_settings())),
            scout_reports: RwSignal::new(Vec::new()),
            scout_loading: RwSignal::new(false),
            scout_error: RwSignal::new(None),
            coach_advice: RwSignal::new(None),
            coach_error: RwSignal::new(String::new()),
            coach_ticket: StoredValue::new(0),
            conversation: RwSignal::new(Vec::new()),
            pending_question: RwSignal::new(String::new()),
            chat_epoch,
            opgg,
            archive_error: RwSignal::new(String::new()),
            recording: StoredValue::new_local(None),
            opgg_status: RwSignal::new(String::new()),
            opgg_ticket: StoredValue::new(0),
            llm_loading: RwSignal::new(false),
            asked_key: RwSignal::new(String::new()),
            active_snapshot,
            mode_catalog,
            picked_augments,
            enemies,
            threats,
            build,
            item_recs,
            situational,
            plan_options,
            card_count,
            bound_by_augment,
            augment_recs,
            coach_key,
            topics,
            coach_match,
            review_log,
            frame,
        }
    }

    // ---- Seçim ----

    fn selection(self) -> SelectionState {
        SelectionState {
            offered_ids: self.offered_ids.get_untracked(),
            picked_ids: self.picked_ids.get_untracked(),
            focus_ids: self.focus_ids.get_untracked(),
            build_style: self.build_style.get_untracked(),
            bound_slots: self.bound_slots.get_untracked(),
        }
    }

    fn apply_selection(self, next: SelectionState) {
        self.offered_ids.set(next.offered_ids);
        self.picked_ids.set(next.picked_ids);
        self.focus_ids.set(next.focus_ids);
        set_if_changed(self.build_style, next.build_style);
        self.bound_slots.set(next.bound_slots);
    }

    /// Kullanıcı eylemleri buradan geçer: yerel durumu günceller ve diğer pencereye iletir.
    fn update_selection(self, patch: impl FnOnce(&mut SelectionState)) {
        let mut next = self.selection();
        patch(&mut next);
        self.apply_selection(next.clone());
        // Simülasyon seçimleri canlı maçı izleyen diğer pencereye sızmasın.
        if !self.use_simulation.get_untracked() {
            bridge::broadcast_selection(next);
        }
    }

    // ---- Etkiler ----

    fn start_effects(self) {
        let view = self.view;
        let main = view == View::Main;

        hooks::use_effect(
            move || {
                (
                    self.chat_epoch.get(),
                    self.use_simulation.get(),
                    self.current_scenario.get(),
                    self.sim_snapshot.with(|s| s.active_champion.clone()),
                )
            },
            move |_| {
                if main {
                    self.plan.set(ItemPlan::default());
                }
            },
        );

        hooks::use_effect(
            move || self.use_simulation.get(),
            move |simulating| {
                if !simulating {
                    hooks::subscribe(bridge::listen_selection(move |next| self.apply_selection(next)));
                }
            },
        );

        // Simülasyonda senaryonun seçimleri yüklenir; canlıya geçince senaryo artıkları temizlenir.
        hooks::use_effect(
            move || (self.current_scenario.get(), self.use_simulation.get()),
            move |(index, simulating)| {
                let scenario = scenario(index);
                self.offered_ids.set(if simulating {
                    scenario.offered_augment_ids.clone()
                } else {
                    Vec::new()
                });
                self.picked_ids.set(if simulating {
                    scenario.picked_augment_ids.clone()
                } else {
                    Vec::new()
                });
                self.focus_ids.set(Vec::new());
                self.sim_snapshot.set(scenario.snapshot.clone());
                self.decisions.set(Vec::new());
                self.sim_message.set(String::new());
                self.last_match.set_value(None);
                self.bound_slots.set(BoundSlotMap::new());
            },
        );

        // Yeni maç (şampiyon değişti ya da süre geri sardı): önceki maçın eklentileri silinir.
        Effect::new(move |_| {
            let simulating = self.use_simulation.get();
            let live = self.live_snapshot.get();
            let Some(live) = live.filter(|s| !simulating && s.connected && !s.active_champion.is_empty()) else {
                return;
            };
            let restarted = self.last_match.with_value(|previous| {
                previous
                    .as_ref()
                    .is_some_and(|(champion, time)| *champion != live.active_champion || live.game_time < time - 30.0)
            });
            if restarted {
                self.chat_epoch.update(|n| *n += 1);
                self.offered_ids.set(Vec::new());
                self.picked_ids.set(Vec::new());
                self.focus_ids.set(Vec::new());
                self.bound_slots.set(BoundSlotMap::new());
                self.cards_open.set(false);
                self.last_scan.set(None);
            }
            self.last_match.set_value(Some((live.active_champion, live.game_time)));
        });

        // CommunityDragon kataloğundan pakette olmayan yeni eklentileri ekle
        spawn_local(async move {
            if let Ok(res) = bridge::fetch_static_catalog().await {
                if res.augments.is_empty() {
                    return;
                }
                self.catalog.set(merge_remote_catalog(&res.augments));
                self.catalog_source.set(format!("{} ({})", res.source, res.version));
            }
        });

        self.start_polling();

        Effect::new(move |_| {
            let lcu = self.lcu.get();
            let live = self.live_snapshot.get();
            let plan = self.plan.get();
            let simulating = self.use_simulation.get();
            if !main || !bridge::is_tauri_runtime() {
                return;
            }
            if let Some(mut snapshot) = live {
                snapshot.plan = Some(if simulating { ItemPlan::default() } else { plan });
                spawn_local(async move { bridge::emit_state(lcu.as_ref(), &snapshot).await });
            }
        });

        let champ = Memo::new(move |_| self.build.with(|b| (b.champ.id, b.champ.name.clone())));
        let champ_id = Memo::new(move |_| champ.with(|c| c.0));
        hooks::use_effect(
            move || champ_id.get(),
            move |id| {
                if id > 0 {
                    set_if_changed(self.build_style, load_build_style(id));
                }
            },
        );

        let wants_opgg = move || uses_opgg(self.active_snapshot.with(|s| s.game_mode)) && champ_id.get() > 0;
        hooks::use_effect(
            move || (wants_opgg(), champ.get()),
            move |(wanted, (id, name))| {
                self.opgg.set(None);
                self.opgg_status.set(String::new());
                let ticket = self.opgg_ticket.get_value() + 1;
                self.opgg_ticket.set_value(ticket);
                if !wanted || !bridge::is_tauri_runtime() {
                    return;
                }
                self.opgg_status.set("OP.GG verisi alınıyor...".into());
                spawn_local(async move {
                    let data = bridge::fetch_opgg_data(id, &name).await;
                    if self.opgg_ticket.get_value() != ticket {
                        return;
                    }
                    match data {
                        Ok(data) => {
                            self.opgg.set(data);
                            self.opgg_status.set("OP.GG maç verisi puanlara katıldı".into());
                        }
                        Err(_) => self
                            .opgg_status
                            .set("OP.GG verisi alınamadı; öneriler kurallarla hesaplanıyor".into()),
                    }
                });
            },
        );

        let champion = Memo::new(move |_| self.active_snapshot.with(|s| s.active_champion.clone()));
        hooks::use_effect(
            move || (champion.get(), self.use_simulation.get()),
            move |(champion, simulating)| {
                self.bound_slots.set(BoundSlotMap::new());
                let names = extract_champion_abilities(&champion);
                if main && !simulating {
                    spawn_local(async move {
                        let _ = bridge::set_overlay_abilities(&names.champion_key, &names.abilities).await;
                    });
                }
            },
        );

        // Arka plandaki taramayı yalnızca ana pencere ayarlar.
        if main {
            let scan_live = Memo::new(move |_| {
                !self.use_simulation.get()
                    && self.live_snapshot.with(|s| s.as_ref().is_some_and(|s| s.connected))
                    && matches!(
                        self.active_snapshot.with(|s| s.game_mode),
                        GameMode::Arena | GameMode::Aram | GameMode::AramMayhem
                    )
            });
            hooks::use_effect(
                move || (self.mode_catalog.get(), self.auto_scan.get(), scan_live.get()),
                move |(catalog, auto, live)| {
                    spawn_local(async move {
                        let _ = bridge::configure_scanner(&catalog, auto && live).await;
                    });
                },
            );
        }

        // Tarama sonucu her pencereye ayrı ayrı gelir; seçim burada yeniden yayınlanmaz.
        hooks::subscribe(bridge::listen_scan(move |result| self.on_scan_result(result)));
        hooks::subscribe(bridge::listen_overlay_state(
            move |visible| set_if_changed(self.overlay_open, visible),
            move |locked| set_if_changed(self.hud_locked, locked),
        ));

        if main {
            self.start_recording();
            self.start_review_log();
        }

        let enemy_count = Memo::new(move |_| self.enemies.with(Vec::len));
        let coach_match_seen = StoredValue::new(String::new());
        hooks::use_effect(
            move || (self.coach_match.get(), champion.get(), enemy_count.get()),
            move |(coach_match, champion, _enemies)| {
                if champion.is_empty() || coach_match_seen.with_value(|seen| *seen == coach_match) {
                    return;
                }
                coach_match_seen.set_value(coach_match);
                self.coach_ticket.update_value(|t| *t += 1);
                self.clear_conversation();
                set_if_changed(self.llm_loading, false);
            },
        );
    }

    /// LCU ve Live Client Data API yoklaması (arka uçtan gelen `blz:tick` ile).
    fn start_polling(self) {
        // Öteki pencereler canlı veriyi ana pencereden alır.
        if self.view != View::Main && bridge::is_tauri_runtime() {
            hooks::subscribe(bridge::listen_state(move |(lcu, snapshot)| {
                self.lcu.set(lcu);
                if let Some(plan) = snapshot.plan.clone() {
                    self.plan.set(plan);
                }
                self.live_snapshot.set(Some(snapshot));
            }));
            return;
        }
        let polling = Rc::new(Cell::new(false));
        let previous = Rc::new(std::cell::RefCell::new(None::<LiveGameSnapshot>));
        let poll: Rc<dyn Fn()> = Rc::new(move || {
            if polling.replace(true) {
                return;
            }
            let (polling, previous) = (polling.clone(), previous.clone());
            spawn_local(async move {
                let (lcu, raw) = futures::join!(bridge::poll_lcu_status(), bridge::poll_live_game());
                polling.set(false);
                let (lcu, Ok(raw)) = (lcu.ok(), raw) else { return };
                let queue = lcu.as_ref().map(|l| l.game_mode);
                let live = scan_session(previous.borrow().as_ref(), raw, js_sys::Date::now(), queue);
                *previous.borrow_mut() = Some(live.clone());
                if let Some(lcu) = lcu {
                    self.lcu.set(Some(lcu));
                }
                let connected = live.connected;
                self.live_snapshot.set(Some(live));
                // Yalnızca maç başlarken canlıya geçilir; maç sürerken simülasyonu açmak serbesttir.
                if connected && !self.was_live.get_value() {
                    set_if_changed(self.use_simulation, false);
                }
                self.was_live.set_value(connected);
            });
        });
        self.poll.set_value(Some(poll.clone()));
        poll();
        hooks::subscribe(bridge::listen_tick(move || poll()));
    }

    fn on_scan_result(self, result: OcrScanResult) {
        set_if_changed(self.scanning, false);
        if self.use_simulation.get_untracked() {
            return;
        }
        set_if_changed(self.scan_error, result.error.clone());
        if result.error.as_deref().is_some_and(|e| !e.is_empty()) {
            return;
        }
        let cards = result.cards.clone();
        let picked = result.picked_id;
        self.last_scan.set(Some(result));
        // Gizli pencerede zamanlayıcılar yavaşlar; öneri eski altın ve eşyayla hesaplanmasın.
        if let Some(poll) = self.poll.get_value() {
            poll();
        }
        if !cards.is_empty() {
            let mut ids: Vec<i64> = cards.iter().map(|c| c.matched_id.unwrap_or(0)).collect();
            if ids.len() < 3 {
                ids.resize(self.card_count.get_untracked(), 0);
            }
            self.offered_ids.set(ids);
            set_if_changed(self.cards_open, true);
            let next = self.bound_slots.with_untracked(|prev| reconcile_bound_slots(prev, &cards, true));
            self.bound_slots.set(next);
            return;
        }
        set_if_changed(self.cards_open, false);
        self.bound_slots.set(BoundSlotMap::new());
        let Some(picked) = picked else { return };
        self.picked_ids.update(|ids| {
            if !ids.contains(&picked) {
                ids.push(picked);
            }
        });
        self.offered_ids.set(Vec::new());
    }

    /// Canlı maçın karar anlarını IndexedDB'ye yazar.
    fn start_recording(self) {
        Effect::new(move |_| {
            // Bağımlılıkların tümü izlenir; gövde React'teki gibi hepsinin güncel halini görür.
            let snapshot = self.active_snapshot.get();
            let simulating = self.use_simulation.get();
            let style = self.build_style.get();
            let plan = self.plan.get();
            let picked_ids = self.picked_ids.get();
            let offered = self.offered_ids.get();
            let bound = self.bound_by_augment.get();
            let focus = self.focus_ids.get();
            let frame = self.frame.get();
            let opgg = self.opgg.get();
            self.chat_epoch.track();
            let picked = self.picked_augments.get();
            let items = self.item_recs.get();
            let cards = self.augment_recs.get();
            let stale = snapshot.stale_since.is_some_and(|t| t != 0.0);
            if simulating || !snapshot.connected || stale || !frame.players.iter().any(|p| p.me) {
                return;
            }
            let now = snapshot.game_time;
            let champion = snapshot.active_champion.clone();
            let mut pending = None;
            self.recording.update_value(|recording| {
                let Some(r) = recording
                    .as_mut()
                    .filter(|r| r.session.champion == champion && now >= r.last - 30.0)
                else {
                    let Ok(crypto) = window().crypto() else { return };
                    *recording = Some(Recording {
                        session: Session {
                            id: crypto.random_uuid(),
                            start: js_sys::Date::now(),
                            champion,
                            mode: snapshot.game_mode.as_str().into(),
                            stats: None,
                        },
                        last: -1.0,
                        serial: 0,
                        signature: String::new(),
                        written: Rc::default(),
                    });
                    return;
                };
                let signature = json!([
                    style,
                    plan,
                    picked_ids,
                    offered,
                    bound,
                    focus,
                    frame
                        .players
                        .iter()
                        .map(|p| json!([
                            p.level,
                            p.kills,
                            p.deaths,
                            p.assists,
                            p.items.iter().map(|i| [i.id, i.count]).collect::<Vec<_>>()
                        ]))
                        .collect::<Vec<_>>(),
                    opgg.is_some(),
                ])
                .to_string();
                if signature == r.signature && now - r.last < 10.0 {
                    return;
                }
                let meta = !r.written.get() || (r.session.stats.is_none() && opgg.is_some());
                if r.session.stats.is_none() {
                    r.session.stats = opgg.clone();
                }
                r.last = now;
                r.signature = signature;
                let tick = freeze_decision(&snapshot, &picked, &offered, &bound, &focus, &items, &cards, opgg.as_ref());
                pending = Some((r.session.clone(), tick, r.serial, meta, r.written.clone()));
                r.serial += 1;
            });
            if let Some((session, tick, serial, meta, written)) = pending {
                spawn_local(async move {
                    match append_tick(&session, &tick, serial, meta).await {
                        Ok(()) => written.set(true),
                        Err(error) => {
                            written.set(false);
                            self.archive_error.set(format!("Maç kaydı yazılamadı · {error}"));
                        }
                    }
                });
            }
        });
    }

    /// Bu maçta gösterilen önerilerin günlüğü (raporlara girer).
    fn start_review_log(self) {
        Effect::new(move |_| {
            let frame = self.frame.get();
            let log = self.review_log.get();
            let items = self.item_recs.get();
            let cards = self.augment_recs.get();
            let direction = self.build.with(|b| b.direction.clone());
            let offered = self.offered_ids.get();
            let picked = self.picked_ids.get();
            let bound = self.bound_by_augment.get();
            let enemies = self.enemies.get();
            let focus = self.focus_ids.get();
            let stale = self.active_snapshot.with_untracked(|s| s.stale_since.is_some_and(|t| t != 0.0));
            if stale || frame.players.is_empty() {
                return;
            }
            log.with(|log| {
                log.observe(frame.clone());
                let context = json!({ "frame": frame, "direction": direction, "focus": focused_names(&enemies, &focus) });
                let scores: Vec<_> = items.iter().map(|r| (r.item_id, r.score)).collect();
                log.record(
                    frame.second,
                    "item",
                    &json!([scores, direction]).to_string(),
                    extend(context.clone(), json!({ "items": items })),
                );
                if !cards.is_empty() {
                    let scores: Vec<f64> = cards.iter().map(|r| r.score).collect();
                    let shown: Vec<Value> = cards
                        .iter()
                        .map(|r| {
                            let mut card = extend(json!(card_choice(r)), json!({ "id": r.augment.id }));
                            if let Some(slot) = &r.resolved_slot {
                                card = extend(card, json!({ "slot": slot }));
                            }
                            card
                        })
                        .collect();
                    log.record(
                        frame.second,
                        "augment",
                        &json!([offered, bound, scores, picked, direction]).to_string(),
                        extend(context, json!({ "offeredIds": offered, "boundByAugment": bound, "cards": shown })),
                    );
                }
            });
        });
    }

    // ---- Eylemler ----

    fn change_style(self, style: BuildStyle) {
        if !self.use_simulation.get_untracked() {
            save_build_style(self.build.with_untracked(|b| b.champ.id), style);
        }
        self.update_selection(|s| s.build_style = style);
    }

    fn next_style(self) {
        let fitting = self.build.with_untracked(|b| style_options(&b.native));
        let current = self.build_style.get_untracked();
        let next = fitting
            .iter()
            .position(|o| o.id == current)
            .map_or(0, |at| (at + 1) % fitting.len());
        if let Some(option) = fitting.get(next) {
            self.change_style(option.id);
        }
    }

    fn scan_now(self) {
        self.scanning.set(true);
        spawn_local(async move {
            if let Err(error) = bridge::request_scan().await {
                self.scan_error.set(Some(error));
                self.scanning.set(false);
            }
        });
    }

    fn set_offered_slot(self, slot_index: usize, augment_id: Option<i64>) {
        let count = self.card_count.get_untracked();
        self.update_selection(|s| {
            let length = s.offered_ids.len().max(count).max(slot_index + 1);
            s.offered_ids.resize(length, 0);
            s.offered_ids[slot_index] = augment_id.unwrap_or(0);
            s.bound_slots.remove(&(slot_index as i64));
        });
    }

    fn pick_augment(self, augment: AugmentCatalogEntry) {
        if self.picked_ids.with_untracked(|ids| ids.contains(&augment.id)) {
            return;
        }
        if self.use_simulation.get_untracked() {
            let decision = self.augment_recs.with_untracked(|recs| {
                let mine = recs.iter().find(|r| r.augment.id == augment.id)?;
                let best = recs.first()?;
                Some(Decision {
                    kind: "augment",
                    name: augment.name_tr.clone(),
                    score: mine.score,
                    best_name: best.augment.name_tr.clone(),
                    best_score: best.score,
                })
            });
            if let Some(decision) = decision {
                self.log_decision(decision);
            }
        }
        self.update_selection(|s| {
            s.picked_ids.push(augment.id);
            s.offered_ids.clear();
            s.bound_slots.clear();
        });
    }

    fn log_decision(self, decision: Decision) {
        self.decisions.update(|list| list.push(decision));
    }

    fn start_simulation(self, mode: GameMode, champion: &str, rivals: &[String]) {
        self.sim_snapshot.set(start_simulation(mode, champion, rivals));
        self.decisions.set(Vec::new());
        self.sim_message.set(String::new());
        self.update_selection(|s| {
            s.offered_ids.clear();
            s.picked_ids.clear();
            s.focus_ids.clear();
            s.bound_slots.clear();
        });
    }

    fn simulated_buy(self, item: Option<Item>) {
        let Some(item) = item else { return };
        let problem = self.sim_snapshot.with_untracked(|s| why_not_buy(s, item)).filter(|p| !p.is_empty());
        self.sim_message.set(problem.clone().unwrap_or_default());
        if problem.is_some() {
            return;
        }
        let best = self.item_recs.with_untracked(|recs| recs.first().cloned());
        let score = self.active_snapshot.with_untracked(|s| {
            self.picked_augments.with_untracked(|p| {
                self.threats
                    .with_untracked(|t| self.opgg.with_untracked(|o| rate_item(item, s, p, t, o.as_ref())))
            })
        });
        if let Some(best) = best {
            self.log_decision(Decision {
                kind: "item",
                name: item.name_tr.clone(),
                score,
                best_name: best.name_tr,
                best_score: best.score,
            });
        }
        let next = self.sim_snapshot.with_untracked(|s| buy_item(s, item));
        self.sim_snapshot.set(next);
    }

    fn remove_picked(self, id: i64) {
        self.update_selection(|s| s.picked_ids.retain(|x| *x != id));
    }

    fn toggle_focus(self, riot_id: String) {
        self.update_selection(|s| {
            if s.focus_ids.contains(&riot_id) {
                s.focus_ids.retain(|x| *x != riot_id);
            } else {
                s.focus_ids.push(riot_id);
            }
        });
    }

    fn select_bound_slot(self, slot_index: i64, augment_id: i64, slot: Option<AbilitySlot>) {
        let next = self
            .bound_slots
            .with_untracked(|b| set_manual_bound_slot(b, slot_index, augment_id, slot));
        self.update_selection(|s| s.bound_slots = next);
    }

    fn export_item_set(self) {
        if self.exporting.get_untracked() {
            return;
        }
        self.exporting.set(true);
        self.export_msg.set(None);
        let (mode, map_id) = self.active_snapshot.with_untracked(|s| (s.game_mode, s.map_id));
        let map = map_id.filter(|id| *id != 0).unwrap_or(match mode {
            GameMode::Classic => 11,
            GameMode::Arena => 30,
            GameMode::Aram | GameMode::AramMayhem => 12,
            GameMode::Unknown => 0,
        });
        let style = self.build_style.get_untracked();
        let (champ_id, title) = self.build.with_untracked(|b| {
            let direction = if style == BuildStyle::Auto {
                String::new()
            } else {
                format!(" {}", b.direction)
            };
            (b.champ.id, format!("BLZ - {}{direction}", b.champ.name))
        });
        let ids: Vec<i64> = self
            .item_recs
            .with_untracked(|recs| unique(recs.iter().map(|i| i.item_id)))
            .into_iter()
            .filter(|id| can_recommend_item(*id, mode))
            .take(6)
            .collect();
        spawn_local(async move {
            let message = bridge::export_item_set(&title, champ_id, &ids, map)
                .await
                .unwrap_or_else(|error| error);
            self.export_msg.set(Some(message));
            self.exporting.set(false);
        });
    }

    fn toggle_overlay(self) {
        spawn_local(async move {
            if let Ok(visible) = bridge::toggle_overlay_window().await {
                set_if_changed(self.overlay_open, visible);
            }
        });
    }

    fn toggle_lock(self) {
        let locked = !self.hud_locked.get_untracked();
        spawn_local(async move {
            let _ = bridge::set_overlay_locked(locked).await;
        });
    }

    fn save_llm_settings(self, next: LlmSettings) {
        storage::set_json(LLM_KEY, &next);
        self.llm_settings.set(next);
    }

    fn save_riot_settings(self, next: RiotApiSettings) {
        storage::set_json(RIOT_KEY, &next);
        self.riot_settings.set(next);
    }

    fn toggle_auto_scan(self) {
        let next = !self.auto_scan.get_untracked();
        self.auto_scan.set(next);
        storage::set(AUTO_SCAN_KEY, if next { "1" } else { "0" });
    }

    fn scout(self, targets: Vec<ScoutTarget>, fallback: &'static str) {
        set_if_changed(self.scout_loading, true);
        self.scout_error.set(None);
        let settings = self.riot_settings.get_untracked();
        spawn_local(async move {
            if let Ok(res) = bridge::scout_lobby_players(&settings, &targets).await {
                if res.ok {
                    self.scout_reports.set(res.players);
                } else {
                    let error = res.error.filter(|e| !e.is_empty()).unwrap_or_else(|| fallback.into());
                    self.scout_error.set(Some(error));
                }
            }
            set_if_changed(self.scout_loading, false);
        });
    }

    fn scout_current_lobby(self) {
        let targets = self.active_snapshot.with_untracked(|s| {
            s.players
                .iter()
                .filter(|p| p.riot_id.contains('#'))
                .map(|p| ScoutTarget {
                    riot_id: p.riot_id.clone(),
                    champion_name: p.champion_name.clone(),
                    team: p.team.clone(),
                })
                .collect()
        });
        self.scout(targets, "Riot API lobi taraması başarısız oldu.");
    }

    fn scout_single(self, riot_id: String) {
        let target = ScoutTarget {
            riot_id,
            champion_name: String::new(),
            team: String::new(),
        };
        self.scout(vec![target], "Oyuncu sorgusu başarısız oldu.");
    }

    fn clear_conversation(self) {
        self.conversation.set(Vec::new());
        self.pending_question.set(String::new());
        self.coach_advice.set(None);
        self.coach_error.set(String::new());
        self.asked_key.set(String::new());
    }

    /// Boş soru "durum değerlendirmesi" ister. Bütün girdiler sorulduğu andaki haliyle kullanılır.
    fn ask_llm(self, question: String) {
        self.ask_llm_with_shortcut(question, None);
    }

    fn ask_llm_with_shortcut(self, question: String, shortcut: Option<CoachShortcut>) {
        let question = question.trim().to_string();
        let settings = self.llm_settings.get_untracked();
        if self.llm_loading.get_untracked() || self.active_snapshot.with_untracked(|s| s.active_champion.is_empty()) || !settings.enabled {
            return;
        }
        if shortcut == Some(CoachShortcut::Augment)
            && (!complete_offer(
                &self.offered_ids.get_untracked(),
                &self.mode_catalog.get_untracked(),
                &self.picked_ids.get_untracked(),
            ) || self.augment_recs.with_untracked(Vec::len) != self.offered_ids.with_untracked(Vec::len))
        {
            self.coach_error
                .set("Kartlar eksik veya yinelenmiş. Tekrar tara ya da kartları elle düzelt.".into());
            return;
        }
        let context_key = self.coach_key.get_untracked();
        let question = match shortcut {
            Some(CoachShortcut::Augment) => "Sunulan kartları karşılaştır.",
            Some(CoachShortcut::Item) => "Eşyalarımı değerlendir ve sıradaki alımları öner.",
            None => &question,
        }
        .to_string();
        let ticket = self.coach_ticket.get_value() + 1;
        self.coach_ticket.set_value(ticket);
        self.pending_question.set(question.clone());
        self.asked_key.set(self.coach_key.get_untracked());
        self.llm_loading.set(true);
        self.coach_advice.set(None);
        self.coach_error.set(String::new());

        let snapshot = self.active_snapshot.get_untracked();
        let picked = self.picked_augments.get_untracked();
        let offered = self.offered_ids.get_untracked();
        let threats = self.threats.get_untracked();
        let items = self.item_recs.get_untracked();
        let build = self.build.get_untracked();
        let focus = self.focus_ids.get_untracked();
        let log = self.review_log.get_untracked();
        let frame = self.frame.get_untracked();

        // Soru ya da durum istemi burada, sorulduğu andaki verilerle hazırlanır.
        let (prompt, request) = if question.is_empty() {
            let cards = self.augment_recs.get_untracked();
            let opgg = self.opgg.get_untracked();
            let request = build_coach_request(
                &snapshot,
                &picked,
                &items,
                &cards,
                &threats,
                &build,
                &focus,
                opgg.as_ref(),
                load_abilities(),
            );
            (request.prompt.clone(), Some(request))
        } else {
            let prompt = question_prompt_with_options(
                &question,
                &current_coach_history(&self.conversation.get_untracked(), &context_key),
                &self.topics.get_untracked(),
                &snapshot,
                &picked,
                &offered,
                &self.mode_catalog.get_untracked(),
                &threats,
                &self.bound_by_augment.get_untracked(),
                load_abilities(),
                &focus,
                &items,
                shortcut,
            );
            (prompt, None)
        };

        spawn_local(async move {
            let stale = move || ticket != self.coach_ticket.get_value();
            let reply = bridge::request_llm_advice(&settings, &prompt).await;
            if stale() {
                return;
            }
            let mut advice = None;
            let error = match (reply, &request) {
                (Err(error), _) => error,
                (Ok(res), Some(request)) => {
                    if res.ok {
                        advice = parse_coach_reply(&res.advice, request);
                        match advice {
                            Some(_) => String::new(),
                            None => "Model kullanılabilir bir cevap vermedi. Tekrar sor ya da ayarlardan başka model seç.".into(),
                        }
                    } else {
                        res.error
                            .filter(|e| !e.is_empty())
                            .unwrap_or_else(|| "LLM yanıtı alınamadı.".into())
                    }
                }
                (Ok(res), None) => {
                    let next_item = items
                        .iter()
                        .find(|rec| find_item(rec.item_id).is_some_and(|i| i.kind == ItemKind::Legendary))
                        .map(|rec| rec.item_id);
                    let answer = if res.ok {
                        parse_question_reply(&res.advice, snapshot.game_mode, next_item, &build.owned)
                    } else {
                        Ok(String::new())
                    };
                    match answer {
                        Ok(answer) if !answer.is_empty() => {
                            log.with(|log| {
                                log.record(
                                    frame.second,
                                    "question",
                                    &ticket.to_string(),
                                    json!({ "frame": frame, "question": question, "answer": answer, "raw": res.advice,
                                        "direction": build.direction, "offeredIds": offered, "threats": threats }),
                                );
                            });
                            self.conversation.update(|turns| {
                                let excess = turns.len().saturating_sub(9);
                                turns.drain(..excess);
                                turns.push(Turn {
                                    question,
                                    answer,
                                    second: Some(frame.second),
                                    context_key: Some(context_key.clone()),
                                });
                            });
                            self.pending_question.set(String::new());
                            self.llm_loading.set(false);
                            return;
                        }
                        Ok(_) => res
                            .error
                            .filter(|e| !e.is_empty())
                            .unwrap_or_else(|| "Koç yanıt vermedi. Sorunu tekrar gönderebilirsin.".into()),
                        Err(error) => error,
                    }
                }
            };
            log.with(|log| {
                log.record(
                    frame.second,
                    "coach",
                    &ticket.to_string(),
                    json!({ "frame": frame, "advice": advice_json(advice.as_ref()), "direction": build.direction,
                        "offeredIds": offered, "threats": threats }),
                );
            });
            self.coach_advice.set(advice);
            self.coach_error.set(error);
            self.llm_loading.set(false);
        });
    }

    /// "Bildir" düğmesinin kaydettiği rapor.
    fn capture_review(self, kind: ReviewKind) -> Value {
        let snapshot = self.active_snapshot.get_untracked();
        let picked = self.picked_augments.get_untracked();
        let threats = self.threats.get_untracked();
        let cards = self.augment_recs.get_untracked();
        let choices = match kind {
            ReviewKind::Item => self
                .opgg
                .with_untracked(|o| alternative_items(&snapshot, &picked, &threats, &[], o.as_ref(), 6))
                .iter()
                .map(item_choice)
                .collect::<Vec<_>>(),
            ReviewKind::Augment => {
                let mut sorted: Vec<&AugmentRecommendation> = cards.iter().collect();
                sorted.sort_by(|a, b| desc(a.score, b.score));
                sorted.into_iter().map(card_choice).collect()
            }
        };
        let frame = self.frame.get_untracked();
        let enemies = self.enemies.get_untracked();
        let focus = self.focus_ids.get_untracked();
        let settings = self.llm_settings.get_untracked();
        let (changes, decisions) = self
            .review_log
            .get_untracked()
            .with(|log| (json!(log.changes), json!(log.decisions)));
        let mut report = json!({
            "kind": kind.as_str(),
            "choices": choices,
            "second": frame.second,
            "createdAt": String::from(js_sys::Date::new_0().to_iso_string()),
            "version": "6.14.6",
            "catalog": game_data_version(),
            "plan": self.plan.get_untracked(),
        });
        let rest = json!({
            "simulation": self.use_simulation.get_untracked(),
            "frame": frame,
            "style": self.build_style.get_untracked(),
            "direction": self.build.with_untracked(|b| b.direction.clone()),
            "threats": threats,
            "focus": focused_names(&enemies, &focus),
            "changes": changes,
            "decisions": decisions,
            "items": self.item_recs.get_untracked(),
            "situational": self.situational.get_untracked(),
        });
        report = extend(report, rest);
        extend(
            report,
            json!({
                "offeredIds": self.offered_ids.get_untracked(),
                "boundByAugment": self.bound_by_augment.get_untracked(),
                "cards": cards,
                "conversation": self.conversation.get_untracked(),
                "coachAdvice": advice_json(self.coach_advice.get_untracked().as_ref()),
                "provider": settings.provider,
                "model": settings.model,
            }),
        )
    }
}

/// `{ ...base, ...extra }`.
fn extend(mut base: Value, extra: Value) -> Value {
    if let (Value::Object(base), Value::Object(extra)) = (&mut base, extra) {
        base.extend(extra);
    }
    base
}

fn focused_names<'a>(enemies: &'a [LivePlayer], focus: &[String]) -> Vec<&'a str> {
    let focus: HashSet<&str> = focus.iter().map(String::as_str).collect();
    enemies
        .iter()
        .filter(|p| focus.contains(p.riot_id.as_str()))
        .map(|p| p.champion_name.as_str())
        .collect()
}

fn pick_json<T: Serialize>(pick: &CoachPick<T>) -> Value {
    json!({ "rec": pick.rec, "why": pick.why, "agrees": pick.agrees })
}

/// `CoachAdvice` raporlara TS'teki alan adlarıyla girer.
fn advice_json(advice: Option<&CoachAdvice>) -> Value {
    let Some(a) = advice else { return Value::Null };
    let mut out = serde_json::Map::new();
    if let Some(card) = &a.card {
        out.insert("card".into(), pick_json(card));
    }
    out.insert("buys".into(), a.buys.iter().map(pick_json).collect());
    out.insert("play".into(), json!(a.play));
    out.insert("danger".into(), json!(a.danger));
    out.insert("dropped".into(), json!(a.dropped));
    Value::Object(out)
}

#[component]
pub fn App(view: View) -> impl IntoView {
    let state = State::new(view);
    let training = use_training();
    state.start_effects();
    match view {
        View::Cards => cards_view(state).into_any(),
        View::Overlay => overlay_view(state).into_any(),
        View::Main => main_view(state, training).into_any(),
    }
}

fn cards_view(state: State) -> impl IntoView {
    let cards = Signal::derive(move || {
        if state.cards_open.get() {
            state.last_scan.with(|s| s.as_ref().map(|s| s.cards.clone()).unwrap_or_default())
        } else {
            Vec::new()
        }
    });
    view! { <CardBadges cards=cards recommendations=state.augment_recs /> }
}

fn overlay_view(state: State) -> impl IntoView {
    view! {
        <OverlayView
            situational=state.situational
            snapshot=state.active_snapshot
            threats=state.threats
            items=state.item_recs
            augments=state.augment_recs
            offered_ids=state.offered_ids
            direction=Signal::derive(move || state.build.with(|b| b.direction.clone()))
            on_next_style=Callback::new(move |()| state.next_style())
            picked_augments=state.picked_augments
            on_pick_augment=Callback::new(move |augment| state.pick_augment(augment))
            on_remove_picked=Callback::new(move |id| state.remove_picked(id))
            cards_open=Signal::derive(move || state.cards_open.get() || state.use_simulation.get())
            scan_error=state.scan_error
            scanning=state.scanning
            on_scan_now=Callback::new(move |()| state.scan_now())
            bound_slots=state.bound_slots
            on_select_bound_slot=Callback::new(move |(index, id, slot)| state.select_bound_slot(index, id, slot))
            locked=state.hud_locked
            on_toggle_lock=Callback::new(move |()| state.toggle_lock())
        />
    }
}

fn main_view(state: State, training: Training) -> impl IntoView {
    view! {
        <div class="flex min-h-screen flex-col bg-zinc-950 text-zinc-100">
            {header(state)}
            {source_banner(state)}

            // Main Content
            <main class="mx-auto grid w-full max-w-7xl flex-1 grid-cols-1 gap-4 p-5 lg:grid-cols-12">
                {left_column(state)}
                {right_column(state, training)}
            </main>

            <SettingsModal
                open=state.settings_open
                riot_settings=state.riot_settings
                llm_settings=state.llm_settings
                on_change_riot=Callback::new(move |next| state.save_riot_settings(next))
                on_change_llm=Callback::new(move |next| state.save_llm_settings(next))
                on_close=Callback::new(move |()| state.settings_open.set(false))
            />
        </div>
    }
}

fn header(state: State) -> impl IntoView {
    let mode_badge = move || {
        state.active_snapshot.with(|s| match s.game_mode {
            GameMode::Arena => "ARENA".to_string(),
            GameMode::AramMayhem => "ARAM SAMATA".to_string(),
            _ if s.raw_game_mode.is_empty() => "GENEL".to_string(),
            _ => s.raw_game_mode.clone(),
        })
    };
    let lcu_connected = move || state.lcu.with(|l| l.as_ref().is_some_and(|l| l.connected));
    let live_connected = move || state.live_snapshot.with(|s| s.as_ref().is_some_and(|s| s.connected));
    let lcu_text = move || {
        state.lcu.with(|l| match l {
            Some(l) if l.connected => {
                let name = l.summoner_name.as_deref().filter(|n| !n.is_empty()).unwrap_or("Bağlı");
                format!("LCU: {name}")
            }
            _ => "LCU: Kapalı".into(),
        })
    };
    let live_text = move || {
        let simulating = state.use_simulation.get();
        state.live_snapshot.with(|s| match s {
            Some(s) if s.connected && s.stale_since.is_some_and(|t| t != 0.0) => {
                format!("Bağlantı bekleniyor · son veri {}", s.active_champion)
            }
            Some(s) if s.connected => format!("Canlı Maç: {}", s.active_champion),
            _ if simulating => "Simülasyon Aktif".into(),
            _ => "Maç Bekleniyor".into(),
        })
    };
    view! {
        // Top Bar
        <header class="flex flex-wrap items-center justify-between gap-3 border-b border-zinc-800/90 bg-zinc-900/70 px-5 py-3">
            <div class="flex items-center gap-3">
                <div class="flex h-8 w-8 items-center justify-center rounded-lg border border-amber-500/40 bg-amber-500/15 font-mono text-xs font-black text-amber-400">
                    "BLZ"
                </div>
                <div>
                    <div class="flex items-center gap-2">
                        <h1 class="text-sm font-bold tracking-tight text-zinc-100">"BLZ Tactician"</h1>
                        <span class="rounded border border-amber-500/30 bg-amber-500/10 px-1.5 py-0.5 font-mono text-[10px] font-semibold text-amber-300">
                            {mode_badge}
                        </span>
                    </div>
                    <p class="text-[11px] text-zinc-500">
                        "Arena & ARAM Şamata — Duruma Göre Eşya ve Eklenti Motoru (" {move || state.catalog_source.get()} ")"
                    </p>
                </div>
            </div>

            <div class="flex flex-wrap items-center gap-2">
                // LCU / Live status pills
                <div class="flex items-center gap-1.5 rounded-lg border border-zinc-800 bg-zinc-950 px-2.5 py-1.5 text-xs">
                    {move || {
                        let class = if lcu_connected() { "h-3.5 w-3.5 text-emerald-400" } else { "h-3.5 w-3.5 text-zinc-600" };
                        view! { <Radio class=class /> }
                    }}
                    <span class="text-zinc-400">{lcu_text}</span>
                </div>

                <div class="flex items-center gap-1.5 rounded-lg border border-zinc-800 bg-zinc-950 px-2.5 py-1.5 text-xs">
                    {move || {
                        let class = if live_connected() { "h-3.5 w-3.5 text-emerald-400" } else { "h-3.5 w-3.5 text-amber-400" };
                        view! { <Activity class=class /> }
                    }}
                    <span class="text-zinc-400">{live_text}</span>
                </div>

                <button
                    type="button"
                    on:click=move |_| state.toggle_overlay()
                    class=move || {
                        if state.overlay_open.get() {
                            "flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-medium transition border-amber-400 bg-amber-500/15 text-amber-300"
                        } else {
                            "flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-medium transition border-zinc-700 bg-zinc-800 text-zinc-200 hover:border-amber-400"
                        }
                    }
                >
                    <Layers class="h-3.5 w-3.5" />
                    <span>"Overlay " {move || if state.overlay_open.get() { "Açık" } else { "Aç" }} " (F8)"</span>
                </button>

                <button
                    type="button"
                    on:click=move |_| state.settings_open.set(true)
                    class="flex items-center gap-1.5 rounded-lg border border-zinc-700 bg-zinc-800 px-2.5 py-1.5 text-xs text-zinc-200 hover:border-amber-400"
                >
                    <Settings class="h-3.5 w-3.5" />
                    <span>"API & LLM"</span>
                </button>
            </div>
        </header>
    }
}

fn source_banner(state: State) -> impl IntoView {
    view! {
        // Simulation / Live Mode Banner
        <div class="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800/60 bg-zinc-900/40 px-5 py-2 text-xs">
            <div class="flex items-center gap-2">
                <FlaskConical class="h-3.5 w-3.5 text-amber-400" />
                <span class="font-medium text-zinc-300">"Veri Kaynağı:"</span>
                <button
                    type="button"
                    on:click=move |_| set_if_changed(state.use_simulation, false)
                    class=move || {
                        if !state.use_simulation.get() {
                            "rounded px-2 py-0.5 bg-emerald-500/20 font-semibold text-emerald-300"
                        } else {
                            "rounded px-2 py-0.5 text-zinc-500 hover:text-zinc-300"
                        }
                    }
                >
                    "Canlı Riot API"
                </button>
                <button
                    type="button"
                    on:click=move |_| set_if_changed(state.use_simulation, true)
                    class=move || {
                        if state.use_simulation.get() {
                            "rounded px-2 py-0.5 bg-amber-500/20 font-semibold text-amber-300"
                        } else {
                            "rounded px-2 py-0.5 text-zinc-500 hover:text-zinc-300"
                        }
                    }
                >
                    "Simülasyon"
                </button>
            </div>

            {move || {
                state.use_simulation.get()
                    .then(|| {
                        view! {
                            <div class="flex flex-wrap items-center gap-2">
                                <select
                                    on:change=move |e| set_if_changed(state.scenario_id, event_target_value(&e))
                                    class="rounded-md border border-zinc-700 bg-zinc-950 px-2.5 py-1 text-xs text-zinc-200 outline-none focus:border-amber-500"
                                >
                                    {mock_scenarios()
                                        .iter()
                                        .map(|sc| {
                                            view! {
                                                <option
                                                    value=sc.id.clone()
                                                    selected=state.scenario_id.with_untracked(|id| *id == sc.id)
                                                >
                                                    {sc.label.clone()}
                                                </option>
                                            }
                                        })
                                        .collect_view()}
                                </select>
                                <span class="hidden text-[11px] text-zinc-500 lg:inline">
                                    {move || scenario(state.current_scenario.get()).description.clone()}
                                </span>
                            </div>
                        }
                    })
            }}
        </div>
    }
}

fn left_column(state: State) -> impl IntoView {
    let simulating = Memo::new(move |_| state.use_simulation.get());
    let waiting = Memo::new(move |_| !state.use_simulation.get() && !state.live_snapshot.with(|s| s.as_ref().is_some_and(|s| s.connected)));
    let mayhem = Memo::new(move |_| state.active_snapshot.with(|s| s.game_mode == GameMode::AramMayhem));
    let has_cards = Memo::new(move |_| state.augment_recs.with(|r| !r.is_empty()));
    view! {
            // Left Column: Threat analysis + Augment Engine
            <section class="space-y-4 lg:col-span-7">
                {move || {
                    simulating.get()
                        .then(|| {
                            view! {
                                <SimulationPanel
                                    snapshot=state.sim_snapshot
                                    decisions=state.decisions
                                    message=state.sim_message
                                    on_start=Callback::new(move |(mode, champion, rivals): (GameMode, String, Vec<String>)| {
                                        state.start_simulation(mode, &champion, &rivals)
                                    })
                                    on_advance=Callback::new(move |seconds| {
                                        state.sim_message.set(String::new());
                                        let mut current = state.sim_snapshot.get_untracked();
                                        current.learned = None;
                                        state.sim_snapshot.set(advance(&current, seconds));
                                    })
                                    on_deal=Callback::new(move |()| {
                                        let count = state.card_count.get_untracked();
                                        let cards = state
                                            .mode_catalog
                                            .with_untracked(|catalog| {
                                                state.picked_ids.with_untracked(|picked| {
                                                    deal_cards(catalog, picked, &mut js_sys::Math::random, count)
                                                })
                                            });
                                        state.sim_message.set(if cards.is_empty() { "Bu modda eklenti yok.".into() } else { String::new() });
                                        state.update_selection(|s| s.offered_ids = cards);
                                    })
                                    on_buy=Callback::new(move |item| state.simulated_buy(Some(item)))
                                    on_remove_item=Callback::new(move |id| {
                                        let next = state.sim_snapshot.with_untracked(|s| remove_item(s, id));
                                        state.sim_snapshot.set(next);
                                    })
                                />
                            }
                        })
                }}

                {move || {
                    waiting.get()
                        .then(|| {
                            view! {
                                <SpellPanel
                                    select=Signal::derive(move || state.lcu.with(|l| l.as_ref().and_then(|l| l.champ_select.clone())))
                                    mode=Signal::derive(move || state.lcu.with(|l| l.as_ref().map(|l| l.game_mode).unwrap_or_default()))
                                />
                            }
                        })
                }}

                <ThreatMeter
                    profile=state.threats
                    enemies=state.enemies
                    focus_ids=state.focus_ids
                    on_toggle_focus=Callback::new(move |id| state.toggle_focus(id))
                    on_clear_focus=Callback::new(move |()| state.update_selection(|s| s.focus_ids.clear()))
                />

                {move || mayhem.get().then(|| mayhem_path(state))}
                <KeyedFor each=move || has_cards.get().then(|| state.coach_match.get()) key=String::clone let(_)>
    <ReviewButton
                                    kind=ReviewKind::Augment
                                    capture=Callback::new(move |()| state.capture_review(ReviewKind::Augment))
                                />
    </KeyedFor>
                <AugmentAdvisor
                    card_count=state.card_count
                    on_resize_offer=Callback::new(move |count| {
                        if !matches!(count, 3 | 4) { return; }
                        state.update_selection(|s| {
                            s.offered_ids.resize(count, 0);
                            s.bound_slots.retain(|index, _| *index >= 0 && *index < count as i64);
                        });
                    })
                    bound_slots=state.bound_slots
                    on_select_bound_slot=Callback::new(move |(index, id, slot)| state.select_bound_slot(index, id, slot))
                    catalog=state.mode_catalog
                    offered_ids=state.offered_ids
                    picked_augments=state.picked_augments
                    recommendations=state.augment_recs
                    scanning=state.scanning
                    auto_scan=state.auto_scan
                    last_scan=state.last_scan
                    scan_error=state.scan_error
                    on_scan_now=Callback::new(move |()| state.scan_now())
                    on_toggle_auto_scan=Callback::new(move |()| state.toggle_auto_scan())
                    on_set_offered_slot=Callback::new(move |(index, id)| state.set_offered_slot(index, id))
                    on_pick_augment=Callback::new(move |augment| state.pick_augment(augment))
                    on_remove_picked=Callback::new(move |id| state.remove_picked(id))
                />

                <LobbyScout
                    riot_settings=state.riot_settings
                    reports=state.scout_reports
                    loading=state.scout_loading
                    error=state.scout_error
                    on_scout_current_lobby=Callback::new(move |()| state.scout_current_lobby())
                    on_scout_single_id=Callback::new(move |id| state.scout_single(id))
                    on_open_settings=Callback::new(move |()| state.settings_open.set(true))
                />

                <KeyedFor each=move || [state.coach_match.get()] key=String::clone let(_)>
    {coach_panel(state)}
    </KeyedFor>
            </section>
        }
}

fn mayhem_path(state: State) -> impl IntoView {
    view! {
        <label class="flex items-center gap-2 text-xs text-zinc-400">
            "Şamata oyun yolu"
            <select
                on:change=move |e| {
                    state.change_style(BuildStyle::parse(&event_target_value(&e)).unwrap_or_default())
                }
                class="rounded border border-zinc-700 bg-zinc-900 px-2 py-1 text-zinc-200"
            >
                {move || {
                    state
                        .build
                        .with(|b| style_options(&b.native))
                        .into_iter()
                        .map(|o| {
                            let id = o.id;
                            view! {
                                <option value=id.as_str() prop:selected=move || state.build_style.get() == id>
                                    {o.label}
                                </option>
                            }
                        })
                        .collect_view()
                }}
            </select>
        </label>
    }
}

/// Maç değişince yeniden kurulur (taslak ve arama kutusu sıfırlanır).
fn coach_panel(state: State) -> impl IntoView {
    let error = Signal::derive(move || {
        let error = state.coach_error.get();
        if !error.is_empty() {
            return error;
        }
        let outdated = state
            .asked_key
            .with(|asked| !asked.is_empty() && state.coach_key.with(|key| key != asked));
        if outdated {
            "Durum değişti. Koç yanıtı soruyu sorduğun ana ait.".into()
        } else {
            String::new()
        }
    });
    let instant = Signal::derive(move || {
        let waiting = !state.asked_key.with(String::is_empty)
            && state.coach_advice.with(Option::is_none)
            && state.pending_question.with(String::is_empty)
            && state.conversation.with(Vec::is_empty);
        if !waiting {
            return String::new();
        }
        let cards = state.augment_recs.with(|recs| {
            recs.iter()
                .filter(|r| r.score > 0.0 && recs.first().is_some_and(|first| first.score == r.score))
                .map(|r| r.augment.name_tr.as_str())
                .collect::<Vec<_>>()
                .join(" / ")
        });
        let item = state.item_recs.with(|i| i.first().map(|i| i.name_tr.clone()).unwrap_or_default());
        [cards, item].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ")
    });
    view! {
        <CoachPanel
            provider=Signal::derive(move || state.llm_settings.with(|s| s.provider.clone()))
            topics=state.topics
            history=state.conversation
            pending=state.pending_question
            on_clear=Callback::new(move |()| state.clear_conversation())
            source=Signal::derive(move || {
                state
                    .llm_settings
                    .with(|s| if s.provider == "agy" { format!("AGY: {}", s.model) } else { s.provider.clone() })
            })
            enabled=Signal::derive(move || state.llm_settings.with(|s| s.enabled))
            has_match=Signal::derive(move || state.active_snapshot.with(|s| !s.active_champion.is_empty()))
            missing_enemies=Signal::derive(move || state.enemies.with(Vec::is_empty))
            can_compare=Signal::derive(move || complete_offer(&state.offered_ids.get(), &state.mode_catalog.get(), &state.picked_ids.get()))
            current_context_key=state.coach_key
            on_shortcut=Callback::new(move |shortcut| state.ask_llm_with_shortcut(String::new(), Some(shortcut)))
            loading=state.llm_loading
            advice=state.coach_advice
            error=error
            instant=instant
            on_ask=Callback::new(move |question| state.ask_llm(question))
            on_open_settings=Callback::new(move |()| state.settings_open.set(true))
        />
    }
}

fn right_column(state: State, training: Training) -> impl IntoView {
    let has_items = Memo::new(move |_| state.item_recs.with(|r| !r.is_empty()));
    let buy = Callback::new(move |id| state.simulated_buy(find_item(id)));
    let planning = PlanProps {
        snapshot: state.active_snapshot.into(),
        build: state.build.into(),
        change: Callback::new(move |plan| state.plan.set(plan)),
        options: state.plan_options.into(),
    };
    view! {
            // Right Column: Situational Item Advisor
            <section class="lg:col-span-5">
                <KeyedFor each=move || has_items.get().then(|| state.coach_match.get()) key=String::clone let(_)>
    <ReviewButton
                                    kind=ReviewKind::Item
                                    capture=Callback::new(move |()| state.capture_review(ReviewKind::Item))
                                />
    </KeyedFor>
                <ItemAdvisor
                    planning=planning
                    situational=state.situational
                    items=state.item_recs
                    build_profile=state.build
                    build_style=state.build_style
                    on_change_style=Callback::new(move |style| state.change_style(style))
                    has_players=Signal::derive(move || state.active_snapshot.with(|s| !s.players.is_empty()))
                    data_status=state.opgg_status
                    current_gold=Signal::derive(move || state.active_snapshot.with(|s| s.current_gold))
                    export_message=state.export_msg
                    exporting=state.exporting
                    on_export_to_lcu=Callback::new(move |()| state.export_item_set())
                    on_buy=Signal::derive(move || state.use_simulation.get().then_some(buy))
                />
                <ReplayPanel
                    error=state.archive_error
                    playing=Signal::derive(move || state.live_snapshot.with(|s| s.as_ref().is_some_and(|s| s.connected)))
                />
                <div class="mt-4">
                    <TrainingPanel
                        data=training.data
                        model=training.model
                        can_auto_sync=Signal::derive(move || {
                            state.view == View::Main && state.lcu.with(|l| l.as_ref().is_some_and(|l| l.connected))
                                && !state.live_snapshot.with(|s| s.as_ref().is_some_and(|s| s.connected))
                        })
                    />
                </div>
            </section>
        }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_and_settings_rules() {
        assert_eq!(View::from_mode(Some("cards")), View::Cards);
        assert_eq!(View::from_mode(Some("x")), View::Main);
        let mut old = default_llm_settings();
        old.model = "gemini-4-carbon-low".into();
        assert_eq!(migrate_llm_settings(old), default_llm_settings());
        assert_eq!(card_count_for("Jhin", GameMode::AramMayhem), 4);
        assert_eq!(card_count_for("Jhin", GameMode::Arena), 3);
    }
}
