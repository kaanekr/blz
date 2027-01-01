//! 6-7) Doğal can büyümesi ve ortak mekanik katkı (sayısal bileşenler + mathLines).
use super::context::EnemyInfo;
use super::kit::{ability, base_cd, Kit};
use super::{level_label_score, resolve_playstyle, AD, AP, HEAL, TANK};
use crate::engine::v5::types::*;
use crate::js::{clamp, num, round, round1};

/// Kalıcı can istifi belgeli şampiyonlarda (Cho'Gath R, Sion W, Swain P vb.) beklenen büyüme.
fn innate_hp_growth(champ: &V5Champion, time_left: f64) -> f64 {
    if !champ.has_perm_hp_stack {
        return 0.0;
    }
    let stacks = |slot: &str| champ.abilities.get(slot).is_some_and(|a| a.is_permanent_stack);
    if stacks("R") {
        38.0 * time_left // Ulti ile infaz yükleri (ör. Feast)
    } else if stacks("W") {
        28.0 * time_left // Minyon/skor yükleri (ör. Soul Furnace)
    } else if stacks("P") {
        22.0 * time_left // Pasif yükler (ör. Ravenous Flock)
    } else {
        18.0 * time_left
    }
}

pub(super) struct Input<'a> {
    pub aug: &'static V5Augment,
    pub champ: &'static V5Champion,
    pub kit: &'a Kit,
    pub stats: &'a EffectiveStats,
    pub trig: &'a TriggerProfile,
    pub path: &'a str,
    pub minutes: f64,
    pub enemy: &'a EnemyInfo,
    pub effective_slot: Option<&'a str>,
    pub owned: &'a [i64],
    pub evidence: &'a str,
}

#[derive(Default)]
pub(super) struct Contribution {
    pub base_power: f64,
    /// Şampiyon mekanik uyumu
    pub mech: f64,
    /// Tetik sıklığı değeri
    pub trigger: f64,
    /// Mevcut eşya sinerjisi
    pub item: f64,
    /// Oyun evresi zamanlaması
    pub phase: f64,
    /// Gelecek ölçeklenme potansiyeli
    pub future: f64,
    /// Anti-sinerji / uyumsuzluk cezası
    pub penalty: f64,
    pub has_math_formula: bool,
    pub lines: Vec<String>,
}

/// Şablon dizgisindeki `${Math.round(v)}`.
fn r0(v: f64) -> String {
    num(round(v))
}

/// Şablon dizgisindeki `${round1(v)}`.
fn r1(v: f64) -> String {
    num(round1(v))
}

fn yes(b: bool, v: f64) -> f64 {
    if b {
        v
    } else {
        0.0
    }
}

pub(super) fn contribution(input: &Input) -> Contribution {
    let &Input {
        aug,
        champ,
        kit,
        stats,
        trig,
        path,
        minutes,
        enemy,
        effective_slot,
        owned,
        evidence,
    } = input;
    let time_left = clamp((22.0 - minutes) / 18.0, 0.08, 1.0);
    let mut c = Contribution {
        has_math_formula: aug.formula_mode == "exact" || aug.formula_mode == "estimated",
        // Nadirliğe göre taban bütçe
        base_power: match aug.tier.as_str() {
            "Prismatic" => 50.0,
            "Gold" => 44.0,
            _ => 38.0,
        },
        ..Default::default()
    };
    let has = |id: i64| owned.contains(&id);

    let ap_path = path == AP;
    let ad_path = path == AD;
    let tank_path = path == TANK;
    let heal_path = path == HEAL;

    // Şampiyonun YG kullanım oranı (yetenek ölçeklemeleri + yoldan türetilir)
    let ap_base = if ap_path {
        0.85
    } else if heal_path {
        0.65
    } else if tank_path {
        0.25
    } else {
        0.12
    };
    let ap_use = clamp(ap_base + f64::min(0.28, kit.ap_scalings * 0.08), 0.08, 1.0);

    let family = aug.trigger_family.as_str();
    match family {
        "hive_stack_on_hit" => {
            // #3086 ARILAR!!! - kovan; isabet, çoklu isabet, gölge/klon kopyaları ve YG/SG ile ölçeklenir
            let per_trigger = 26.0 + stats.level * 3.5 + stats.ap * 0.14 + stats.bonus_ad * 0.22;
            let dmg10 = per_trigger * trig.window10s_triggers;
            let ref_ehp = 2200.0 + stats.level * 140.0;
            let share = clamp(dmg10 / ref_ehp, 0.0, 2.2);
            c.mech = clamp(
                6.0 + (kit.shadow * 7.0) + (kit.clone * 5.0) + (kit.multi_hit * 4.0) + (kit.dot * 3.0),
                0.0,
                24.0,
            );
            c.trigger = clamp((trig.window10s_triggers - 6.0) * 0.85, -4.0, 22.0);
            c.item = clamp(
                stats.ap * 0.015 + stats.bonus_ad * 0.025 + (stats.attack_speed - 0.85) * 6.0,
                -1.0,
                10.0,
            );
            c.future = if ap_path || ad_path { 5.0 * time_left } else { 1.5 * time_left };
            c.has_math_formula = true;
            c.lines.push(format!(
                "10 sn kovan/isabet tetiği: {} (gölge/klon çarpanı: ×{})",
                num(trig.window10s_triggers),
                num(trig.copy_mult)
            ));
            c.lines.push(format!(
                "Tahmini 10 sn arı hasarı: ~{} (rakip EHP'nin %{}'i)",
                r0(dmg10),
                r0(share * 100.0)
            ));
        }

        "spell_crit_all" => {
            // #1048 Mücevherli Eldiven - TÜM yetenekler kritik vurabilir
            let base = if ap_path {
                0.84
            } else if tank_path {
                0.62
            } else if heal_path {
                0.55
            } else {
                0.42
            };
            let share = clamp(
                base + yes(kit.ap_scalings >= 3.0, 0.08) - yes(kit.on_hit >= 2.0 && ad_path, 0.18),
                0.22,
                0.96,
            );
            let crit = clamp(stats.crit_chance + 0.25 + 0.045 * (stats.ap / 100.0), 0.25, 1.0);
            let expected = share * crit * 0.45; // +%45 taban kritik bonus hasarı
            c.mech = clamp(expected * 72.0, 2.0, 26.0);
            c.trigger = clamp((trig.window3s_triggers - 1.5) * 2.4, -2.0, 12.0);
            c.item = clamp(stats.ap * 0.026 + stats.crit_chance * 18.0, 0.0, 16.0);
            c.future = if ap_path {
                8.5 * time_left
            } else if ad_path {
                2.5 * time_left
            } else {
                1.5 * time_left
            };
            c.has_math_formula = true;
            c.lines.push(format!(
                "Yetenek hasar payı: %{} | Büyü kritik şansı: %{}",
                r0(share * 100.0),
                r0(crit * 100.0)
            ));
            c.lines.push(format!(
                "Beklenen toplam hasar artışı: +%{} (taban kritik +%45)",
                r1(expected * 100.0)
            ));
            if !ap_path && stats.ap < 60.0 && stats.crit_chance < 0.25 {
                c.penalty -= 6.0;
                c.lines.push(format!(
                    "Düşük YG ({}) ve düşük kritik (%{}) nedeniyle büyü kritik verimi sınırlı.",
                    r0(stats.ap),
                    r0(stats.crit_chance * 100.0)
                ));
            }
        }

        "spell_crit_bound" => {
            // #3123 Mücevherli Bileklik - tek bağlı yetenek kritik vurur
            let slot = effective_slot.unwrap_or("R");
            let slot_ab = ability(champ, slot);
            let is_r = slot == "R";
            let big_ult = is_r && slot_ab.is_some_and(|a| a.is_multi_hit || a.is_aoe || a.is_channel);
            let share = if is_r {
                if big_ult {
                    0.34
                } else {
                    0.22
                }
            } else if slot_ab.is_some_and(|a| a.is_multi_hit) {
                0.26
            } else {
                0.18
            };
            let crit = clamp(stats.crit_chance + 0.20, 0.20, 1.0);
            let gain = share * crit * 0.55;
            c.mech = clamp(gain * 95.0 + yes(is_r && big_ult, 7.0), 2.0, 24.0);
            c.trigger = clamp(trig.window10s_triggers * 2.1, 0.0, 12.0);
            c.item = clamp(stats.crit_chance * 20.0 + stats.ap * 0.012 + stats.bonus_ad * 0.018, 0.0, 14.0);
            c.future = if ad_path || ap_path { 5.5 * time_left } else { 1.0 * time_left };
            c.has_math_formula = true;
            c.lines.push(format!(
                "Bağlı yetenek ({slot}): tahmini hasar payı %{}, kritik şansı %{}",
                r0(share * 100.0),
                r0(crit * 100.0)
            ));
            c.lines.push(format!("Beklenen toplam hasar artışı: +%{}", r1(gain * 100.0)));
        }

        "on_attack_ap" => {
            // #1129 Efsunlu Saldırılar (Marksmage) - ON-ATTACK %75 YG! #1029 tetiklemez!
            let per_attack = f64::max(0.0, stats.ap) * 0.75;
            let dmg3 = per_attack * trig.window3s_triggers;
            let dmg10 = per_attack * trig.window10s_triggers;
            let ref_ehp = 2300.0 + stats.level * 130.0;
            let burst = clamp(dmg3 / ref_ehp, 0.0, 1.5);
            c.mech = clamp(
                (if ap_path { 7.0 } else { -2.0 })
                    + (kit.empowered * 5.0)
                    + (kit.on_attack * 4.0)
                    + yes(kit.dash_blink > 0.0 && champ.is_melee, 4.0),
                -4.0,
                22.0,
            );
            c.trigger = clamp((trig.window3s_triggers - 2.0) * 2.6 + burst * 10.0, -3.0, 18.0);
            c.item = clamp(stats.ap * 0.032 + (stats.attack_speed - 0.8) * 7.0, -2.0, 16.0);
            c.future = yes(ap_path, 8.0 * time_left);
            if !ap_path && stats.ap < 50.0 {
                c.penalty -= 16.0;
                c.lines.push(format!(
                    "UYARI: YG={} çok düşük; %75 YG isabet hasarı neredeyse sıfır.",
                    r0(stats.ap)
                ));
            }
            c.has_math_formula = true;
            c.lines.push(format!(
                "Saldırı başı +%75 YG: +{} hasar | 3 sn kombo: ~{} | 10 sn: ~{}",
                r0(per_attack),
                r0(dmg3),
                r0(dmg10)
            ));
            if has(1029) {
                c.lines
                    .push("UYARI: #1029 Olağandışı Silah bu kartı TETİKLEMEZ (on-attack ≠ on-hit).".into());
            }
        }

        "on_hit_cd_refund" => {
            // #1058 Mistik Yumruk - on-hit başına temel yeteneklere düz 1,25 sn CD iadesi
            let refund = (trig.window10s_triggers / 10.0) * 1.25;
            let avg = trig.eff_avg_cd;
            // Döngü kazancı: temel yetenekler ne kadar hızlı geri geliyor
            let cycle = clamp(refund / f64::max(1.2, avg * 0.45), 0.0, 1.35);
            let loop_bonus = yes(kit.recast > 0.0, 6.0);
            let melee_bonus = yes(champ.is_melee && avg <= 6.5, 5.0);
            c.mech = clamp(cycle * 13.0 + loop_bonus + melee_bonus + (kit.on_hit * 3.0), 0.0, 25.0);
            c.trigger = clamp((trig.window10s_triggers - 6.0) * 0.9, -3.0, 18.0);
            c.item = clamp(
                (stats.attack_speed - 0.8) * 12.0 + stats.on_hit_item_count * 4.5 + yes(has(1029), 9.0),
                -2.0,
                16.0,
            );
            c.future = if kit.recast > 0.0 || !tank_path {
                5.0 * time_left
            } else {
                2.5 * time_left
            };
            c.has_math_formula = true;
            c.lines.push(format!(
                "10 sn on-hit: {} -> saniyede ~{} sn düz CD iadesi",
                num(trig.window10s_triggers),
                r1(refund)
            ));
            c.lines.push(format!(
                "Ort. temel bekleme ({} sn) için döngü hızlanması: ~+%{}",
                num(avg),
                r0(cycle * 100.0)
            ));
        }

        "ability_applies_on_hit" => {
            // #1029 Olağandışı Silah - yetenekler on-hit uygular (hedef başı 1 sn ICD)
            let partner = has(1058) || has(3086) || stats.on_hit_item_count > 0.0;
            c.mech = clamp(8.0 + (kit.recast * 4.0) + (kit.aoe * 2.5) + (kit.shadow * 3.5), 2.0, 22.0);
            c.trigger = clamp((trig.window10s_triggers - 3.0) * 1.4, -2.0, 15.0);
            c.item = clamp(stats.on_hit_item_count * 5.5 + yes(partner, 5.0), 0.0, 16.0);
            c.future = 5.5 * time_left;
            c.has_math_formula = true;
            c.lines.push(format!(
                "Hedef başı 1 sn ICD altında 10 sn tetik: {} (çoklu hedef ×{})",
                num(trig.window10s_triggers),
                num(trig.multi_target_factor)
            ));
            if has(1129) {
                c.lines
                    .push("ENGEL: #1129 Efsunlu Saldırılar 'on-attack' olduğundan bu karttan faydalanmaz.".into());
            }
        }

        "heal_to_damage" => {
            // #1015 Ölüm Döngüsü - iyileşme ve yenilenmenin %70'i hasar olur
            let base_heal = 90.0 + stats.level * 12.0;
            let per_cast = (if kit.self_heal > 0.0 {
                base_heal + stats.ap * 0.55 + stats.bonus_hp * 0.12
            } else {
                0.0
            }) + yes(kit.minion_heal, 75.0 + stats.ap * 0.35);
            // Kaynaktaki `?.`: pasifi olmayan şampiyonda da pasif yenilenme sayılır.
            let p_heals = champ.abilities.get("P").is_none_or(|a| a.heal_type != "none");
            let r_heals = champ.abilities.get("R").is_some_and(|a| a.heal_type != "none" && !a.is_channel);
            let regen10 = yes(p_heals, 65.0 + stats.max_hp * 0.08) + yes(r_heals && tank_path, stats.max_hp * 0.22);
            let vol10 = (per_cast * f64::min(4.2, trig.window10s_triggers * 0.55) + regen10) * (1.0 + stats.heal_shield_power);
            let dmg10 = vol10 * 0.70;
            if !(kit.self_heal > 0.0 || kit.ally_heal > 0.0) {
                c.mech = -10.0;
                c.penalty -= 12.0;
                c.lines
                    .push("Doğal iyileştirme yeteneği yok; yalnız eşya/eklenti can çalmasıyla sınırlı.".into());
            } else {
                let ref_ehp = 2300.0 + stats.level * 130.0;
                c.mech = clamp(
                    (dmg10 / ref_ehp) * 32.0 + yes(kit.minion_heal, 4.5) + yes(heal_path, 5.0),
                    4.0,
                    26.0,
                );
                c.trigger = clamp(trig.window10s_triggers * 1.4, 0.0, 12.0);
                c.item = clamp(
                    stats.ap * 0.014 + stats.bonus_hp * 0.008 + stats.heal_shield_power * 22.0,
                    0.0,
                    14.0,
                );
                let strong = (ap_path && kit.self_heal > 0.0) || (tank_path && kit.self_heal >= 2.0) || heal_path;
                c.future = if strong { 6.5 * time_left } else { 2.5 * time_left };
                c.lines.push(format!(
                    "Tahmini 10 sn iyileşme hacmi: ~{} -> Ölüm Döngüsü hasarı (%70): ~{}",
                    r0(vol10),
                    r0(dmg10)
                ));
            }
            c.has_math_formula = true;
        }

        "hp_to_ap_conversion" => {
            // #3094 Zombeyin - 30 + 0,04 × bonusHp YG (KESİNTİSİZ — 249/250 uçurumu YOK!)
            let current = 30.0 + stats.bonus_hp * 0.04;
            let innate = innate_hp_growth(champ, time_left);
            let future_hp = innate + stats.route_expected_hp_gain * (0.45 + 0.55 * time_left);
            let future_ap = future_hp * 0.04;
            let total = current + future_ap;

            let current_val = current * ap_use;
            let future_val = future_ap * ap_use;
            let perm = champ.has_perm_hp_stack;

            // Yumuşak doğrusal-içbükey eğri (hiçbir yerde basamak eşiği yok!)
            c.mech = clamp(current_val * 0.145, -2.0, 22.0);
            c.item = clamp((stats.bonus_hp * 0.04) * ap_use * 0.12, 0.0, 14.0);
            c.future = clamp(future_val * 0.15 + yes(perm, 4.5 * ap_use * time_left), 0.0, 16.0);
            c.phase = yes(perm && time_left > 0.5, 3.5 * time_left);
            c.trigger = 0.0;

            if !ap_path && kit.ap_scalings <= 1.0 && !perm {
                c.penalty -= 8.0;
                c.lines.push(format!(
                    "Düşük YG kullanım oranı (%{}): kazanılan YG verimli tüketilemiyor.",
                    r0(ap_use * 100.0)
                ));
            }
            c.has_math_formula = true;
            c.lines.push(format!(
                "Mevcut ilave can: {} -> +{} YG (30 + 0,04 × bonusHP, kesintisiz)",
                r0(stats.bonus_hp),
                r1(current)
            ));
            c.lines.push(format!(
                "Gelecek can potansiyeli: +{} (doğal istif: +{}) -> +{} YG",
                r0(future_hp),
                r0(innate),
                r1(future_ap)
            ));
            c.lines.push(format!(
                "Şampiyon YG kullanım katsayısı: %{} (toplam beklenen ~{} YG)",
                r0(ap_use * 100.0),
                r1(total)
            ));
        }

        "ap_to_haste_conversion" => {
            // #1030 Evreka! - YG'nin %30'u Yetenek Hızı olur
            let delta = f64::max(0.0, stats.ap) * 0.30;
            let old_rate = 1.0 + stats.ability_haste / 100.0;
            let new_rate = 1.0 + (stats.ability_haste + delta) / 100.0;
            let gain = (new_rate / old_rate) - 1.0;
            let future_haste = stats.route_expected_ap_gain * 0.30 * time_left;

            c.mech = clamp(gain * 34.0 + (if ap_path { 5.0 } else { -3.0 }), -5.0, 22.0);
            c.item = clamp(delta * 0.095, 0.0, 15.0);
            c.future = clamp(future_haste * 0.075, 0.0, 10.0);
            if has(1098) {
                c.lines.push(format!(
                    "Aktif zincir: kazanılan +{} Yetenek Hızı #1098 Süratle ile Hareket Hızına dönüşür.",
                    r0(delta)
                ));
            }
            if !ap_path && stats.ap < 60.0 {
                c.penalty -= 12.0;
                c.lines
                    .push(format!("Düşük YG ({}) -> yalnız +{} Yetenek Hızı.", r0(stats.ap), r1(delta)));
            }
            c.has_math_formula = true;
            c.lines.push(format!(
                "+%30 YG dönüşümü: +{} Yetenek Hızı -> gerçek rotasyon artışı +%{}",
                r1(delta),
                r1(gain * 100.0)
            ));
        }

        "haste_to_ms_conversion" => {
            // #1098 Süratle - Yetenek Hızının %70'i Hareket Hızı olur
            let flat = f64::max(0.0, stats.ability_haste) * 0.70;
            // LoL yumuşak HH tavanı (>415 => %80, >490 => %50)
            let raw_total = stats.move_speed_flat + flat;
            let eff = if raw_total > 490.0 {
                flat * 0.62
            } else if raw_total > 415.0 {
                flat * 0.80
            } else {
                flat
            };

            c.mech = clamp(eff * 0.19 + (if champ.is_melee { 3.5 } else { 1.5 }), 0.0, 22.0);
            c.item = clamp(stats.ability_haste * 0.08, 0.0, 14.0);
            c.future = if has(1030) || ap_path { 4.5 * time_left } else { 2.0 * time_left };
            c.has_math_formula = true;
            c.lines.push(format!(
                "Mevcut Yetenek Hızı: {} -> +{} düz HH (yumuşak tavan sonrası ~+{} efektif HH)",
                r0(stats.ability_haste),
                r1(flat),
                r1(eff)
            ));
        }

        "item_mana_to_ap" => {
            // #3059 Mana Yoksa Problem Yok - 10 eşya manası -> 1 YG
            if !champ.uses_mana {
                c.mech = -16.0;
                c.item = 0.0;
                c.future = 0.0;
                c.penalty -= 24.0;
                c.has_math_formula = true;
                c.lines.push(format!(
                    "UYUMSUZ: {} manasız şampiyon; eşya manasından YG dönüşümü = 0.",
                    champ.name
                ));
            } else {
                let cur_ap = stats.item_mana * 0.10;
                let fut_mana = stats.route_expected_mana_item_gain * (0.4 + 0.6 * time_left);
                let fut_ap = fut_mana * 0.10;
                if stats.item_mana <= 0.0 && !ap_path {
                    c.mech = -10.0;
                    c.penalty -= 16.0;
                    c.lines.push(format!("0 eşya manası ve {path} yolu -> dönüşüm katkısı ~0 YG."));
                } else {
                    c.mech = clamp((cur_ap * 0.17) + (if ap_path { 3.5 } else { -2.0 }), -4.0, 22.0);
                    c.item = clamp(cur_ap * 0.14, 0.0, 16.0);
                    c.future = clamp(fut_ap * 0.13 * ap_use, 0.0, 11.0);
                    c.lines
                        .push(format!("Eşya manası: {} -> +{} YG (10:1 dönüşüm)", r0(stats.item_mana), r1(cur_ap)));
                    c.lines
                        .push(format!("Gelecek beklenen eşya manası: +{} -> +{} YG", r0(fut_mana), r1(fut_ap)));
                }
                c.has_math_formula = true;
            }
        }

        "lifeline_shield" => {
            // #1333 Kaçış Planı - %35 can altında %65 maks can kalkanı + %150 HH
            let shield = stats.max_hp * 0.65;
            let burst = if enemy.burst_ratio != 0.0 { enemy.burst_ratio } else { 0.45 };
            // Tankta yüksek ham kalkan, kırılgan taşıyıcıda dalışa karşı yüksek hayatta kalma değeri
            let leverage = if tank_path { 0.52 } else { 1.05 };
            c.mech = clamp((shield / 260.0) * leverage + burst * 7.5, 4.0, 20.0);
            c.item = clamp((stats.bonus_hp / 350.0) * 2.4, 0.0, 9.0);
            c.phase = if minutes >= 12.0 { 3.0 } else { 1.2 };
            c.has_math_formula = true;
            c.lines
                .push(format!("Can <%35 kalkanı: ~{} (%65 maks can) + %150 Hareket Hızı", r0(shield)));
            c.lines.push(format!(
                "Rakip patlama tehdidi (%{}) nedeniyle hayatta kalma çarpanı: ×{}",
                r0(burst * 100.0),
                r1(leverage)
            ));
        }

        "burst_pen_stack" => {
            // #2083 Diş Perisi - patlama hasarı kalıcı zırh deşme ve büyü nüfuzu verir
            let burst = level_label_score(&resolve_playstyle(&champ.key, path).burst);
            let pen_use = if ap_path || ad_path { 1.0 } else { 0.22 };
            let time_factor = clamp((22.0 - minutes) / 18.0, 0.12, 1.0);
            c.mech = clamp(burst * pen_use * 16.0 - yes(tank_path, 8.0), -8.0, 18.0);
            c.phase = clamp((time_factor - 0.45) * 18.0, -8.0, 10.0);
            c.future = clamp(burst * pen_use * time_factor * 14.0, 0.0, 14.0);
            if tank_path {
                c.penalty -= 12.0;
                c.lines
                    .push("Full Tank yolunda zırh deşme / büyü nüfuzu istifi düşük değer üretir.".into());
            }
            c.has_math_formula = true;
            c.lines.push(format!(
                "Patlama potansiyeli: %{} | Kalan süre çarpanı: ×{} (dk {})",
                r0(burst * 100.0),
                r1(time_factor),
                num(minutes)
            ));
        }

        "spin_amplification" => {
            // #1214 Dön Kazan (kanıt düzeyi + kit bekleme döngüsüyle; şampiyona özel kod yok)
            let core = evidence == "oyun_ici_dogrulanmis" || kit.verified_spin;
            let wiki = evidence == "kaynakla_dogrulanmis" || kit.wiki_spin;
            let disputed = evidence == "belirsiz" || kit.disputed_spin;
            if core || wiki {
                let spins = if trig.window10s_triggers > 0.0 {
                    trig.window10s_triggers
                } else {
                    clamp(10.0 / trig.eff_min_cd * 0.65, 1.5, 4.5)
                };
                c.mech = if core { 21.0 } else { 17.0 };
                c.trigger = clamp(spins * 2.2, 4.0, 14.0);
                c.future = 4.5 * time_left;
                let label = if core { "çekirdek doğrulanmış" } else { "Wiki/AramHex adayı" };
                c.lines.push(format!("Dönüş yeteneği ({label}) -> 10 sn döngü: {}", r1(spins)));
            } else if disputed {
                c.mech = 9.0;
                c.trigger = 4.0;
                c.lines
                    .push("Tartışmalı dönüş etkileşimi; merkez puan korundu, güven aralığı genişletildi.".into());
            } else {
                c.mech = -14.0;
                c.penalty -= 18.0;
                c.lines.push("Bu şampiyonda bilinen dönüş yeteneği bulunmuyor.".into());
            }
            c.has_math_formula = true;
        }

        "ultimate_reset_or_haste" => {
            // #3055 Nihai Uyanış / #1349 Ulti Devrimi / #1088 Üstün Dâhi
            let impact = kit.ult.map_or(0.4, |u| {
                clamp(
                    (if u.is_aoe { 0.35 } else { 0.15 })
                        + (if u.cc_type == "hard_cc" { 0.35 } else { 0.10 })
                        + (if u.cooldowns.first().is_some_and(|cd| *cd >= 80.0) {
                            0.25
                        } else {
                            0.08
                        }),
                    0.25,
                    1.0,
                )
            });
            let discount = if kit.is_ammo_ult { 0.58 } else { 1.0 }; // Tek şarj sıfırlama << tam ulti sıfırlama
            let value = impact * discount;
            let basics = if aug.id == 3055 { kit.basic.len() as f64 * 1.1 } else { 0.0 };
            c.mech = clamp(value * 24.0 + basics, 3.0, 24.0);
            c.trigger = clamp(if kit.is_ammo_ult { 2.5 } else { trig.eff_ult_cd / 12.0 }, 1.0, 12.0);
            c.item = clamp(stats.ability_haste * 0.025, 0.0, 5.0);
            c.has_math_formula = true;
            if kit.is_ammo_ult {
                c.lines.push(format!(
                    "Şarj/cephane tabanlı ulti: tek sıfırlama tüm savaş ultisi yerine 1 şarj değeri üretir (×{}).",
                    num(discount)
                ));
            } else {
                c.lines.push(format!(
                    "Ulti etki skoru: %{} | Efektif ulti CD: {} sn",
                    r0(impact * 100.0),
                    num(trig.eff_ult_cd)
                ));
            }
        }

        "bound_haste_to_dmg_lock" => {
            // #3060 Tek Kişilik Dev Kadro: 100 Yetenek Hızı başına +%75 hasar, bağlı yetenekte hız kapanır
            let slot = effective_slot.unwrap_or("Q");
            let slot_cd = ability(champ, slot).map_or(8.0, |a| f64::max(1.0, base_cd(Some(a), stats.level)));
            let per_slot = if ap_path {
                14.0
            } else if ad_path {
                10.0
            } else {
                12.0
            };
            let expected_haste = stats.ability_haste + stats.empty_slots * per_slot;
            let gain = 0.75 * (stats.ability_haste / 100.0);
            let fut_gain = 0.75 * (expected_haste / 100.0);
            // Spam yetenekler YH kaybından çok zarar görür; uzun bekleyen güçlü yetenekler kazanır
            let lock_cost = if slot_cd <= 4.5 {
                10.5
            } else if slot_cd <= 7.0 {
                5.5
            } else {
                1.5
            };
            c.mech = clamp(12.0 + gain * 24.0 - lock_cost, -8.0, 26.0);
            c.item = clamp(stats.ability_haste * 0.14, 0.0, 16.0);
            c.future = clamp((fut_gain - gain) * 14.0 * time_left, 0.0, 10.0);
            c.has_math_formula = true;
            c.lines.push(format!(
                "Bağlı yetenek {slot} (taban CD {} sn): mevcut {} YH -> +%{} hasar (YH kilidi cezası: -{})",
                r1(slot_cd),
                r0(stats.ability_haste),
                r0(gain * 100.0),
                num(lock_cost)
            ));
        }

        "slot_haste" => {
            // #1103 Q, #1150 W, #1151 E (+100 YH), #1019 Atılma (+175 YH), #1068 Genel (+60 YH)
            let target = match aug.id {
                1103 => Some("Q"),
                1150 => Some("W"),
                1151 => Some("E"),
                _ => None,
            };
            let bonus = aug.coeff("flatHaste").filter(|v| *v != 0.0).unwrap_or(match aug.id {
                1019 => 175.0,
                1068 => 60.0,
                _ => 100.0,
            });
            let old_rate = 1.0 + stats.ability_haste / 100.0;
            let new_rate = 1.0 + (stats.ability_haste + bonus) / 100.0;
            let gain = (new_rate / old_rate) - 1.0;
            if aug.id == 1019 {
                if kit.dash_blink == 0.0 {
                    c.mech = -14.0;
                    c.penalty -= 16.0;
                    c.lines.push("Doğal atılma/ışınlanma yeteneği yok; 175 YH boşa gider.".into());
                } else {
                    c.mech = clamp(8.0 + kit.dash_blink * 7.0 + gain * 14.0, 8.0, 26.0);
                    c.trigger = clamp(kit.dash_blink * 5.0, 4.0, 14.0);
                    c.lines.push(format!(
                        "{} hareket yeteneği için +{} YH -> +%{} kullanım sıklığı.",
                        num(kit.dash_blink),
                        num(bonus),
                        r0(gain * 100.0)
                    ));
                }
            } else if let Some(target) = target {
                let ab = ability(champ, target);
                let cd = ab.map_or(8.0, |a| f64::max(1.0, base_cd(Some(a), stats.level)));
                let impact = (if ab.is_some_and(|a| a.is_aoe) { 1.2 } else { 1.0 })
                    * (if ab.is_some_and(|a| a.cc_type == "hard_cc") { 1.25 } else { 1.0 })
                    * (if ab.is_some_and(|a| a.is_multi_hit) { 1.18 } else { 1.0 });
                c.mech = clamp(6.0 + gain * 22.0 * impact + (if cd >= 8.0 { 4.0 } else { 1.0 }), 4.0, 25.0);
                c.trigger = clamp(gain * 16.0, 2.0, 12.0);
                let name = ab.map(|a| a.name_tr.as_str()).filter(|n| !n.is_empty()).unwrap_or(target);
                c.lines.push(format!(
                    "{target} ({name}, taban CD {} sn): +{} YH -> +%{} kullanım sıklığı.",
                    r1(cd),
                    num(bonus),
                    r0(gain * 100.0)
                ));
            } else {
                c.mech = clamp(6.0 + gain * 28.0, 4.0, 22.0);
                c.trigger = clamp(gain * 14.0, 2.0, 10.0);
                c.lines.push(format!(
                    "Genel +{} YH -> tüm yeteneklerde +%{} rotasyon artışı.",
                    num(bonus),
                    r0(gain * 100.0)
                ));
            }
            c.has_math_formula = true;
        }

        "seal_ult_buff_basics" => {
            // #1004 Temeli Sağlam: R mühürlenir, temel yetenek hasar/iyileştirme/kalkanı +%35 ve 70 YH
            let r_impact = kit.ult.map_or(0.3, |u| {
                (if u.is_aoe { 0.3 } else { 0.15 }) + (if u.cc_type == "hard_cc" { 0.35 } else { 0.05 })
            });
            let basics = clamp(
                0.45 + kit.aoe * 0.12 + kit.self_heal * 0.15 + kit.ally_heal * 0.2 + yes(kit.recast > 0.0, 0.2),
                0.3,
                1.2,
            );
            c.mech = clamp((basics * 22.0) - (r_impact * 18.0) + 8.0, -4.0, 26.0);
            c.trigger = clamp((70.0 / (100.0 + stats.ability_haste)) * 18.0, 3.0, 12.0);
            c.lines.push(format!(
                "Ulti mühürleme kaybı: -{}% | Temel yetenek güçlenme (+%35) + 70 YH değeri.",
                r0(r_impact * 100.0)
            ));
            c.has_math_formula = true;
        }

        "dot_and_item_crit" => {
            // #1092 Zafiyet: eşya ve DoT etkileri kritik vurabilir (+%25 kritik)
            let dot_weight = kit.dot * 7.5 + kit.summon * 3.5;
            let crit = clamp(stats.crit_chance + 0.25, 0.25, 1.0);
            c.mech = clamp(4.0 + dot_weight + crit * 10.0, 2.0, 24.0);
            c.item = clamp(stats.crit_chance * 18.0 + (stats.on_hit_item_count * 3.5), 0.0, 14.0);
            c.future = if kit.dot > 0.0 || ad_path || ap_path {
                5.0 * time_left
            } else {
                1.5 * time_left
            };
            c.lines.push(format!(
                "DoT yetenek sayısı: {} | Efektif kritik şansı: %{}",
                num(kit.dot),
                r0(crit * 100.0)
            ));
            c.has_math_formula = true;
        }

        "resist_shred_stack" => {
            // #1028 Erozyon: rakip zırh ve BD'sini %30'a kadar eksiltir
            let shred = clamp(trig.window10s_triggers * 0.9, 2.0, 20.0);
            c.mech = clamp(
                6.0 + shred * 0.75 + (kit.multi_hit * 2.5) + (kit.dot * 3.0) + (kit.aoe * 1.5),
                4.0,
                22.0,
            );
            c.trigger = clamp((trig.window10s_triggers - 4.0) * 0.85, 0.0, 10.0);
            c.lines.push(format!(
                "10 sn isabet: {} -> tahmini %{} zırh/BD eksiltme (tavan %30).",
                num(trig.window10s_triggers),
                r0(shred * 1.5)
            ));
            c.has_math_formula = true;
        }

        "long_range_poke" => {
            // #2103 Keskin Nişancı Tohumu / #1113 Yetenekli Keskin Nişancı (600+ menzil!)
            let long = kit.basic.iter().filter(|a| a.raw_range >= 700.0).count() as f64;
            let medium = kit.basic.iter().filter(|a| a.raw_range >= 550.0 && a.raw_range < 700.0).count() as f64;
            if long == 0.0 && medium == 0.0 && champ.is_melee {
                c.mech = -10.0;
                c.penalty -= 10.0;
                c.lines
                    .push("Uzaktan (600+ menzil) temel yetenek yok; tetikleme oranı çok düşük.".into());
            } else {
                c.mech = clamp(long * 9.5 + medium * 3.5 + (if ap_path { 5.0 } else { 2.0 }), 0.0, 24.0);
                c.trigger = clamp(long * 4.0 + medium * 1.5, 0.0, 12.0);
                c.lines
                    .push(format!("700+ menzil yetenek: {}, 550–699 menzil: {}.", num(long), num(medium)));
            }
            c.has_math_formula = true;
        }

        "snowball_engage" => {
            // #1392 Aziz Kartopu / #2088 Kartopu Savaşı (kendi girişini sağlar — atılma ŞARTI YOK!)
            let wants = champ.is_melee || tank_path || kit.hard_cc >= 1.0;
            c.mech = if wants {
                clamp(12.0 + yes(champ.is_melee, 6.0) + (kit.hard_cc * 3.0), 8.0, 25.0)
            } else {
                3.0
            };
            c.trigger = if wants { 6.0 } else { 2.0 };
            c.lines.push(format!(
                "Kartopu kendi girişini sağlar; yakın dövüş/KK uyumu: {}.",
                if wants { "yüksek" } else { "sınırlı" }
            ));
            c.has_math_formula = true;
        }

        "ms_diff_damage" => {
            // #1026 Gözünü Kırpma: hedeften her 10 fazla HH için +%1 hasar (atılma şartı yok!)
            let advantage = f64::max(0.0, stats.move_speed_flat - 340.0);
            let pct = round(advantage / 10.0) + (kit.soft_cc * 3.0) + (kit.dash_blink * 2.0);
            c.mech = clamp(6.0 + pct * 1.15, 4.0, 22.0);
            c.item = clamp(advantage * 0.09, 0.0, 10.0);
            c.lines.push(format!(
                "Tahmini hareket hızı avantajı (+{} HH) ve yavaşlatmalarla ~+%{} ilave hasar.",
                r0(advantage),
                num(pct)
            ));
            c.has_math_formula = true;
        }

        "summon_amp" => {
            // #1104 Seçkin Kuvvetler: çağrılan birim/klon +%40 boyut, can ve hasar
            let count = kit.summon + kit.clone;
            if count == 0.0 {
                c.mech = -16.0;
                c.penalty -= 20.0;
                c.lines.push("Bu şampiyonda çağrılan birim veya klon bulunmuyor.".into());
            } else {
                c.mech = clamp(14.0 + count * 7.5, 14.0, 26.0);
                c.future = 5.0 * time_left;
                c.lines
                    .push(format!("{} çağrılan birim/klon +%40 can, boyut ve hasar kazanır.", num(count)));
            }
            c.has_math_formula = true;
        }

        "perm_stack_amp" => {
            // #1204 Zahmetsiz Yük: kalıcı yetenek yükleri +%100
            if champ.stack_types.is_empty() {
                c.mech = -14.0;
                c.penalty -= 18.0;
                c.lines
                    .push("Bu şampiyonda kalıcı yük biriktiren doğal yetenek tespit edilmedi.".into());
            } else {
                c.mech = clamp(16.0 + champ.stack_types.len() as f64 * 4.0, 16.0, 25.0);
                c.future = clamp(12.0 * time_left, 2.0, 12.0);
                c.lines
                    .push(format!("Kalıcı yük türleri ({}) iki kat hızlanır.", champ.stack_types.join(", ")));
            }
            c.has_math_formula = true;
        }

        "attack_range_amp" => {
            // #1170 (+75/+50), #1071 (+150/+100), #1115 (+250/+150) Saldırı Menzili
            let raw = aug.coeff("flatAttackRange").filter(|v| *v != 0.0).unwrap_or(match aug.id {
                1115 => 250.0,
                1071 => 150.0,
                _ => 75.0,
            });
            let bonus = if champ.is_melee { raw } else { round(raw * 0.65) };
            let aa_value = if ad_path {
                1.0
            } else if kit.on_hit > 0.0 || kit.empowered > 0.0 {
                0.85
            } else {
                0.35
            };
            c.mech = clamp((bonus / 12.0) * aa_value + yes(champ.is_melee && ad_path, 4.0), 1.0, 24.0);
            c.item = clamp((stats.attack_speed - 0.7) * 6.0 * aa_value, 0.0, 8.0);
            c.lines.push(format!(
                "Saldırı menzili +{} birim (saldırı değeri katsayısı: ×{}).",
                num(bonus),
                r1(aa_value)
            ));
            c.has_math_formula = true;
        }

        "item_haste_or_quest" => {
            // #1002 Apex Inventor (+100 Eşya Hızı), #1152 Heartsteel x3, #1156 Wooglet vb.
            match aug.id {
                1002 => {
                    let count = stats.valid_items.len() as f64;
                    c.mech = clamp(10.0 + count * 3.0 + (if tank_path { 4.0 } else { 1.0 }), 6.0, 24.0);
                    c.lines.push(format!(
                        "100 Eşya Hızı (~%50 eşya BS azalması); aktif/pasif eşya sayısı: {}.",
                        num(count)
                    ));
                }
                1152 => {
                    c.mech = if tank_path { 18.0 } else { 2.0 };
                    c.future = yes(tank_path, 8.0 * time_left);
                    c.lines
                        .push("Çelikyürek yüklerini 3× yapar; Full Tank yolunda yüksek ölçeklenme.".into());
                }
                1156 => {
                    c.mech = if ap_path { 19.0 } else { -4.0 };
                    c.future = yes(ap_path, 8.0 * time_left);
                    c.lines
                        .push("Wooglet görevi: Rabadon + Zhonya tamamlandığında dev YG sıçraması.".into());
                }
                _ => {
                    c.mech = 8.0;
                    c.lines
                        .push(format!("Eşya tabanlı geliştirme / görev eklentisi ({}).", aug.name_tr));
                }
            }
            c.has_math_formula = true;
        }

        "hp_sacrifice_or_tank_bulk" => {
            // #1013 Semavi Beden (+1500 can, -%10 hasar), #1041 Izbandut (+%35 can, +%15 değişken), #1020
            match aug.id {
                1013 => {
                    c.mech = if tank_path {
                        21.0
                    } else if heal_path {
                        10.0
                    } else {
                        -8.0
                    };
                    if !tank_path && !heal_path {
                        c.penalty -= 10.0;
                    }
                    c.lines
                        .push("+1500 Can, -%10 hasar: Full Tank için çok güçlü, taşıyıcı yollarda hasar kaybı.".into());
                }
                1041 => {
                    c.mech = clamp(11.0 + (if tank_path { 11.0 } else { 4.0 }) + (stats.bonus_hp * 0.004), 8.0, 25.0);
                    c.item = clamp((stats.bonus_hp * 0.35) / 140.0, 0.0, 12.0);
                    c.lines
                        .push(format!("+%35 Can (+~{} can) ve +%15 Değişken Kuvvet.", r0(stats.max_hp * 0.35)));
                }
                _ => {
                    c.mech = if tank_path { 15.0 } else { 6.0 };
                    c.lines.push(format!("Can/hayatta kalma eklentisi ({}).", aug.name_tr));
                }
            }
            c.has_math_formula = true;
        }

        "hp_to_lethality" => {
            // #3063 Boğulmuşun Nefesi: 100 ilave can -> 5 Zırh Deşme
            let leth = stats.bonus_hp * 0.05;
            let usage = if ad_path {
                1.0
            } else if tank_path {
                0.35
            } else {
                0.12
            };
            c.mech = clamp(6.0 + leth * 0.45 * usage + (if ad_path { 4.0 } else { -4.0 }), -4.0, 22.0);
            c.item = clamp(leth * 0.28 * usage, 0.0, 12.0);
            c.lines.push(format!(
                "İlave can {} -> +{} Zırh Deşme (kullanım oranı: ×{}).",
                r0(stats.bonus_hp),
                r1(leth),
                num(usage)
            ));
            c.has_math_formula = true;
        }

        "summoner_engage" => {
            // #3079 Ölüm Dansı: sihirdar büyüsü yerine 5 sn ölümsüz ışınlanma + skorda iyileşme
            let dive = champ.is_melee || kit.dash_blink > 0.0 || ad_path || ap_path;
            c.mech = if dive { 16.0 } else { 6.0 };
            c.trigger = 5.0;
            c.lines
                .push("Kendi ışınlanmasını ve 5 sn ölümsüzlük penceresini verir; skor alma potansiyeliyle ölçeklenir.".into());
            c.has_math_formula = true;
        }

        _ => generic(input, &mut c, time_left),
    }

    c.base_power = round1(c.base_power);
    c.mech = round1(c.mech);
    c.trigger = round1(c.trigger);
    c.item = round1(c.item);
    c.phase = round1(c.phase);
    c.future = round1(c.future);
    c.penalty = round1(c.penalty);
    c
}

/// Kalan tüm eklentiler için ortak genel değerlendirme.
fn generic(input: &Input, c: &mut Contribution, time_left: f64) {
    let &Input {
        aug,
        champ,
        kit,
        stats,
        trig,
        path,
        effective_slot,
        ..
    } = input;
    let ap_path = path == AP;
    let ad_path = path == AD;
    let tank_path = path == TANK;
    let heal_path = path == HEAL;
    let given = |key: &str| aug.gives(key);
    let heals = kit.self_heal > 0.0 || kit.ally_heal > 0.0;
    let heal_or_shield = kit.self_heal + kit.ally_heal + kit.self_shield + kit.ally_shield > 0.0;
    let mut fit = 0.0;

    if given("ap") && ap_path {
        fit += 6.5;
    }
    if given("ap") && ad_path && !given("ad") {
        fit -= 5.0;
    }
    if (given("ad") || given("lethality") || given("crit")) && ad_path {
        fit += 6.5;
    }
    if (given("ad") || given("lethality")) && ap_path && !given("ap") {
        fit -= 4.5;
    }
    if (given("hp") || given("armor") || given("mr")) && tank_path {
        fit += 7.0;
    }
    if given("heal_power") && (heals || heal_path) {
        fit += 7.0;
    }
    if given("haste") {
        fit += clamp(5.0 - trig.eff_avg_cd * 0.12, 1.5, 5.5);
    }
    if given("as") && (ad_path || kit.on_hit > 0.0 || kit.empowered > 0.0) {
        fit += 4.5;
    }
    if given("magic_pen") && ap_path {
        fit += 5.5;
    }
    if given("lethality") && ad_path {
        fit += 5.5;
    }

    // Açıklamadan ayrıştırılmış gerçek çarpımsal stat kazançları
    let pct = |key: &str| aug.coeff(key).filter(|v| *v != 0.0);
    if let Some(p) = pct("pctAdGain") {
        let gain = stats.total_ad * p;
        c.item += clamp(gain * (if ad_path { 0.22 } else { 0.04 }), 0.0, 14.0);
        c.lines.push(format!("+%{} SG -> ~+{} SG.", r0(p * 100.0), r0(gain)));
    }
    if let Some(p) = pct("pctApGain") {
        let gain = f64::max(80.0, stats.ap) * p;
        c.item += clamp(gain * (if ap_path { 0.16 } else { 0.03 }), 0.0, 14.0);
        c.lines.push(format!("+%{} YG -> ~+{} YG.", r0(p * 100.0), r0(gain)));
    }
    if let Some(p) = pct("pctAsGain") {
        fit += if ad_path || kit.on_hit > 0.0 { p * 14.0 } else { p * 3.0 };
        c.lines.push(format!("+%{} Saldırı Hızı.", r0(p * 100.0)));
    }
    if let Some(p) = pct("pctCritGain") {
        fit += if ad_path { p * 22.0 } else { p * 5.0 };
        c.lines.push(format!("+%{} Kritik Vuruş İhtimali.", r0(p * 100.0)));
    }
    if let Some(p) = pct("pctPenGain") {
        fit += if ap_path || ad_path { p * 55.0 } else { 2.0 };
        c.lines.push(format!("+%{} Zırh Delme / Büyü Nüfuzu.", r0(p * 100.0)));
    }
    if let Some(p) = pct("pctHealShieldGain") {
        fit += if heal_path || heal_or_shield { p * 35.0 } else { -3.0 };
        c.lines.push(format!("+%{} İyileştirme ve Kalkan Gücü.", r0(p * 100.0)));
    }

    match aug.trigger_family.as_str() {
        "heal_event" => fit += if heal_or_shield { 7.5 } else { -6.5 },
        "shield_event" => fit += if kit.self_shield + kit.ally_shield > 0.0 { 7.0 } else { -6.0 },
        "dash_blink" => fit += if kit.dash_blink > 0.0 { 7.0 } else { -5.5 },
        "cc_apply" => {
            fit += if kit.hard_cc > 0.0 {
                7.0
            } else if kit.soft_cc > 0.0 {
                2.5
            } else {
                -5.5
            }
        }
        "crit_hit" => fit += yes(ad_path, 5.5) + stats.crit_chance * 10.0,
        "on_hit_or_attack" => fit += (kit.on_hit * 3.5) + (kit.empowered * 3.0) + yes(ad_path, 3.5),
        "bound_slot" => {
            if let Some((slot, ab)) = effective_slot.and_then(|s| Some((s, ability(champ, s)?))) {
                let cd = base_cd(Some(ab), stats.level);
                fit += clamp(10.0 - cd * 0.45, 2.0, 9.0) + yes(ab.is_aoe, 2.5) + yes(ab.is_multi_hit, 2.0);
                c.lines
                    .push(format!("Bağlı yetenek {slot} ({}): taban CD ~{} sn.", ab.name_tr, r1(cd)));
            }
        }
        "takedown_reset" => {
            let ps = resolve_playstyle(&champ.key, path);
            fit += level_label_score(&ps.burst) * 6.5 + kit.full_reset * 3.0;
        }
        _ => {}
    }

    if aug.wants("aoe") && kit.aoe >= 2.0 {
        fit += 2.5;
    }
    if aug.wants("dot") && kit.dot >= 1.0 {
        fit += 2.5;
    }
    if aug.wants("projectile") && kit.proj >= 2.0 {
        fit += 2.0;
    }
    if aug.wants("low_cd") && trig.eff_min_cd <= 4.5 {
        fit += 2.5;
    }

    // Açıklamadan ayrıştırılan sayısal ölçekleme katkısı
    if let Some(ratio) = aug.coeff("damageApRatio") {
        let dmg = stats.ap * ratio;
        c.item += clamp(dmg * 0.04, 0.0, 10.0);
        c.lines
            .push(format!("YG ölçeklemesi (%{}): ~+{} hasar/tetik.", r0(ratio * 100.0), r0(dmg)));
    }
    if let Some(ratio) = aug.coeff("damageBonusAdRatio") {
        let dmg = stats.bonus_ad * ratio;
        c.item += clamp(dmg * 0.05, 0.0, 10.0);
        c.lines
            .push(format!("İlave SG ölçeklemesi (%{}): ~+{} hasar/tetik.", r0(ratio * 100.0), r0(dmg)));
    }
    if let Some(ratio) = aug.coeff("damageMaxHpPct") {
        c.item += clamp(ratio * 120.0, 0.0, 8.0);
        c.lines.push(format!("Azami can oranı (%{}).", r1(ratio * 100.0)));
    }

    c.mech = clamp(fit, -12.0, 22.0);
    c.trigger = clamp((trig.window10s_triggers - 4.0) * 0.75, -3.0, 10.0);
    let scaling = level_label_score(&resolve_playstyle(&champ.key, path).scaling);
    c.future = clamp(scaling * 4.5 * time_left, 0.0, 6.0);
    if c.lines.is_empty() {
        c.lines.push(format!(
            "Ortak mekanik kuralı ({}): 10 sn tahmini tetik {}.",
            aug.trigger_family,
            num(trig.window10s_triggers)
        ));
    }
}
