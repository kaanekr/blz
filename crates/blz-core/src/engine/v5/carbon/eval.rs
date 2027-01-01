//! Formül değerlendirici, hedef savunması, EHP ve tek kartın Carbon değerlendirmesi.
use super::coeffs::{Formula, Record, ULTIMATE_PROFILES};
use super::sim::*;
use super::Context;
use crate::engine::v5::types::{get_champion, EffectiveStats, V5Ability};
use crate::js::{clamp, num, round, round1, round2};
use serde::Serialize;

fn resolve_stat(by: &str, stats: &EffectiveStats, level: f64, stacks: f64) -> f64 {
    let ap = or(stats.ap, 0.0);
    let ad = or(stats.total_ad, 65.0);
    let max_hp = or(stats.max_hp, 1600.0);
    let armor = or(stats.armor, 50.0);
    let base_armor = 28.0 + (clamp(level, 1.0, 18.0) - 1.0) * 4.2;
    let mr = or(stats.mr, 40.0);
    let base_mr = 30.0 + (clamp(level, 1.0, 18.0) - 1.0) * 1.45;
    let mana = or(stats.total_mana, or(stats.item_mana, 0.0));
    let crit_dmg = or(stats.crit_damage, 1.75);
    let bonus_as = (or(stats.attack_speed, 0.7) - 0.65).max(0.0);

    match by.to_lowercase().trim() {
        "ap" => ap,
        "ad" => ad,
        "bonus ad" => or(stats.bonus_ad, 0.0),
        "health" => max_hp,
        "bonus health" => or(stats.bonus_hp, 0.0),
        "bonus armor" => (armor - base_armor).max(0.0),
        "bonus magic resist" => (mr - base_mr).max(0.0),
        "mana" => mana,
        "crit chance" => clamp(or(stats.crit_chance, 0.0), 0.0, 1.0) * 100.0,
        "crit damage" => crit_dmg,
        "bonus crit damage" => (crit_dmg - 1.0).max(0.0),
        "bonus attack speed" => bonus_as * 100.0,
        "lethality" => or(stats.lethality, 0.0),
        "magic penetration" => stats.magic_pen_flat.unwrap_or(stats.magic_pen),
        "heal and shield power" => or(stats.heal_shield_power, 0.0) * 100.0,
        "ability haste" => or(stats.ability_haste, 0.0),
        "move speed" => or(stats.move_speed_flat, 345.0),
        "stacks" => or(stacks, 0.0),
        "ad*crit damage" => ad * crit_dmg,
        "ap*crit damage" => ap * crit_dmg,
        "crit damage*mana" => crit_dmg * mana,
        "ad*bonus attack speed" => ad * (1.0 + bonus_as),
        // Hedefin eksik canı bilinmiyor; sabit varsayım.
        "target's missing health" => 1000.0,
        _ => 0.0,
    }
}

/// Riot CDragon formül ağacı değerlendiricisi.
fn eval_formula(formula: Option<&Formula>, stats: &EffectiveStats, level: f64, stacks: f64) -> f64 {
    let Some(formula) = formula else { return 0.0 };
    let mut sum = 0.0;
    for part in &formula.parts {
        let value = or(part.value.unwrap_or(0.0), 0.0);
        match part.kind.as_str() {
            "levels" => sum += eval_level_curve(part.levels.as_deref().unwrap_or(&[]), level),
            "flat" => sum += value,
            "ratio" => sum += value * resolve_stat(part.by.as_deref().unwrap_or(""), stats, level, stacks),
            _ => {}
        }
    }
    if sum.is_finite() {
        sum
    } else {
        0.0
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetMitigation {
    pub known_builds: usize,
    pub enemy_count: usize,
    pub nearby: f64,
    pub avg_armor: f64,
    pub avg_mr: f64,
    pub avg_max_hp: f64,
    pub eff_armor: f64,
    pub eff_mr: f64,
    pub phys_mult: f64,
    pub magic_mult: f64,
    pub avg_ehp: f64,
    pub note: String,
}

/// Hedef savunması ve delme modeli (bilinmeyen rakiplere eşya uydurulmaz).
pub fn target_mitigation(stats: &EffectiveStats, level: f64, enemies: &[String], builds: &[String]) -> TargetMitigation {
    let lvl = clamp(or(level, 11.0), 1.0, 18.0);
    let list: Vec<&str> = enemies.iter().map(String::as_str).filter(|e| !e.is_empty()).collect();
    let base_armor = 28.0 + (lvl - 1.0) * 4.2;
    let base_mr = 30.0 + (lvl - 1.0) * 1.45;
    let mut avg_armor = base_armor;
    let mut avg_mr = base_mr;
    let mut avg_max_hp = 590.0 + (lvl - 1.0) * 98.0;
    let mut known = 0;

    if !list.is_empty() {
        let (mut sum_ar, mut sum_mr, mut sum_hp) = (0.0, 0.0, 0.0);
        for i in 0..list.len() {
            let (armor, mr, hp) = match builds.get(i).map_or("", String::as_str) {
                "Full Tank" => (95.0, 65.0, 1100.0),
                "Full AP" | "Full AD" | "Karma" | "Aşırı İyileştirme / Destek" => (12.0, 8.0, 120.0),
                // Bilinmeyen build: yalnızca doğal taban savunma.
                _ => (0.0, 0.0, 0.0),
            };
            known += (armor != 0.0) as usize;
            sum_ar += base_armor + armor;
            sum_mr += base_mr + mr;
            sum_hp += avg_max_hp + hp;
        }
        let n = list.len() as f64;
        avg_armor = sum_ar / n;
        avg_mr = sum_mr / n;
        avg_max_hp = sum_hp / n;
    }

    // İkincil hedefler yalnızca her yakın düşmana ayrı uygulanan hasarda sayılır.
    let len = list.len() as f64;
    let melee = list.iter().filter(|k| get_champion(k).is_some_and(|c| c.is_melee)).count() as f64;
    let nearby = 1.0 + (len - 1.0).max(0.0) * (0.08 + 0.22 * melee / len.max(1.0));
    let armor_pen = clamp(or(stats.armor_pen_pct.unwrap_or(0.0), 0.0), 0.0, 0.85);
    let flat_armor_pen = or(stats.lethality, 0.0).max(0.0) * (0.6 + 0.4 * (lvl / 18.0));
    let eff_armor = (avg_armor * (1.0 - armor_pen) - flat_armor_pen).max(0.0);

    let magic_pen_pct = clamp(or(stats.magic_pen_pct.unwrap_or(0.0), 0.0), 0.0, 0.85);
    let magic_pen_flat = stats.magic_pen_flat.unwrap_or(stats.magic_pen).max(0.0);
    let eff_mr = (avg_mr * (1.0 - magic_pen_pct) - magic_pen_flat).max(0.0);

    let phys_mult = 100.0 / (100.0 + eff_armor);
    let magic_mult = 100.0 / (100.0 + eff_mr);

    let note = if known > 0 {
        format!(
            "Rakip savunma ({known}/{} bilinen build): ort. {} Zırh (efektif {}, ×{}), {} BD (efektif {}, ×{}).",
            list.len(),
            num(round(avg_armor)),
            num(round(eff_armor)),
            num(round2(phys_mult)),
            num(round(avg_mr)),
            num(round(eff_mr)),
            num(round2(magic_mult))
        )
    } else {
        format!(
            "Rakip savunması bilinmiyor; sv {} taban direnç ({} Zırh / {} BD) kullanıldı.",
            num(lvl),
            num(round(avg_armor)),
            num(round(avg_mr))
        )
    };

    TargetMitigation {
        known_builds: known,
        enemy_count: list.len(),
        nearby: round2(nearby),
        avg_armor: round1(avg_armor),
        avg_mr: round1(avg_mr),
        avg_max_hp: round(avg_max_hp),
        eff_armor: round1(eff_armor),
        eff_mr: round1(eff_mr),
        phys_mult: round2(phys_mult),
        magic_mult: round2(magic_mult),
        avg_ehp: round(avg_max_hp * ((1.0 + avg_armor / 100.0) + (1.0 + avg_mr / 100.0)) / 2.0),
        note,
    }
}

/// Etkin can (EHP) savunma modeli. Alanlar yuvarlanmış; yöntemler yuvarlanmamış değerlerle çalışır.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ehp {
    pub max_hp: f64,
    pub armor: f64,
    pub mr: f64,
    pub phys_ehp: f64,
    pub magic_ehp: f64,
    pub avg_ehp: f64,
    pub resist_mult: f64,
    pub hsp_mult: f64,
    #[serde(skip)]
    raw_avg: f64,
    #[serde(skip)]
    raw_resist: f64,
    #[serde(skip)]
    raw_hsp: f64,
}

impl Ehp {
    fn new(stats: &EffectiveStats) -> Ehp {
        let max_hp = or(stats.max_hp, 1500.0).max(400.0);
        let armor = or(stats.armor, 50.0).max(0.0);
        let mr = or(stats.mr, 40.0).max(0.0);
        let phys = max_hp * (1.0 + armor / 100.0);
        let magic = max_hp * (1.0 + mr / 100.0);
        let avg = (phys + magic) / 2.0;
        let resist = avg / max_hp;
        let hsp = 1.0 + or(stats.heal_shield_power, 0.0).max(0.0);
        Ehp {
            max_hp,
            armor,
            mr,
            phys_ehp: round1(phys),
            magic_ehp: round1(magic),
            avg_ehp: round1(avg),
            resist_mult: round2(resist),
            hsp_mult: round2(hsp),
            raw_avg: avg,
            raw_resist: resist,
            raw_hsp: hsp,
        }
    }
    fn value_of_heal_or_shield(&self, raw: f64) -> f64 {
        raw * self.raw_resist * self.raw_hsp
    }
    fn gain_from_resists(&self, armor: f64, mr: f64) -> f64 {
        ((self.max_hp * (1.0 + (self.armor + armor) / 100.0)) + (self.max_hp * (1.0 + (self.mr + mr) / 100.0))) / 2.0 - self.raw_avg
    }
    fn gain_from_hp(&self, hp: f64) -> f64 {
        hp * self.raw_resist
    }
}

pub struct Evaluation {
    pub replace_combat: bool,
    pub catalog_class: String,
    pub coeff_found: bool,
    pub math_evaluated: bool,
    pub source: String,
    pub ehp: Ehp,
    pub sim: Sim,
    pub stack: Stack,
    pub cd_econ: CdEconomy,
    pub crit_info: CritInfo,
    pub mech_score: f64,
    pub trigger_score: f64,
    pub item_score: f64,
    pub future_score: f64,
    pub math_lines: Vec<String>,
}

#[derive(Default)]
struct Scores {
    mech: f64,
    trigger: f64,
    item: f64,
    future: f64,
    evaluated: bool,
    lines: Vec<String>,
}

struct Card<'a> {
    rec: Record,
    ctx: &'a Context<'a>,
    kit: Kit,
    ehp: Ehp,
    sim: Sim,
    stack: Stack,
    cd: CdEconomy,
}

impl Card<'_> {
    fn formula(&self, key: &str) -> Option<&Formula> {
        self.rec.formulas().iter().find(|f| f.key == key)
    }

    fn value(&self, f: Option<&Formula>) -> f64 {
        eval_formula(f, self.ctx.stats, self.ctx.level, 0.0)
    }

    /// Aktif / Kartopu türü etkiler: pencere boyunca toplanan hasar tek kalemde.
    fn scoped_formulas(&self, s: &mut Scores) {
        let (rec, sim, stats, tgt, champ) = (&self.rec, &self.sim, self.ctx.stats, &self.ctx.target, self.ctx.champ);
        let damage: Vec<&Formula> = rec
            .formulas()
            .iter()
            .filter(|f| f.role.starts_with("damage_") && f.role != "damage_amp")
            .collect();
        let dmg = |i: usize| self.value(damage.get(i).copied());
        let mut net = 0.0;
        if rec.id == 2098 {
            net = rec.value("BaseVitalDamage").unwrap_or(f64::NAN) * tgt.avg_max_hp;
            s.item = 18.0 * self.value(self.formula("VitalHeal")) / stats.max_hp;
            s.lines
                .push("Bir zayıf nokta isabeti, hedefin azami canının %6'sı gerçek hasar. Ek yükler hariç.".into());
        } else if rec.id == 1310 {
            let back = self.value(self.formula("BasicAttackDamage"));
            let ambush = self.value(self.formula("TotalDamage"));
            // Gizlilikten ilk vuruş ile koşullu arkadan vuruşlar ayrıdır.
            let behind = if champ.is_melee { 0.5 } else { 0.25 };
            net = (ambush * (1.0 + behind * 0.55) + back * behind * stats.attack_speed * 3.0) * tgt.phys_mult;
            s.lines
                .push("Görünmezlikten tek açılış. Arkadan vuruşlar ilk 3 sn için tahmini. Ölüm patlaması garanti sayılmaz.".into());
        } else if rec.id == 1006 {
            net = dmg(0) * sim.sub_ticks_per_proc * tgt.magic_mult;
            s.lines.push(format!(
                "Tek kullanımda {} vuruş, tüm hedeflere dağılan toplam hasar. İsabet etkileri hariç.",
                num(sim.sub_ticks_per_proc)
            ));
        } else if rec.id == 1027 {
            // Patlama gecikmeli. Atılma bir fırsattır, garanti isabet değil.
            let hit = if self.kit.hard_cc() > 0 { 0.65 } else { 0.45 };
            net = dmg(0) * sim.triggers10s * hit * tgt.phys_mult * (1.0 + 0.5 * (or(tgt.nearby, 1.0) - 1.0));
            s.lines.push(format!(
                "10 sn içinde {} temel atılma fırsatı. Gecikmeli patlama için tahmini isabet %{}.",
                num(sim.triggers10s),
                num(round(hit * 100.0))
            ));
        } else if rec.id == 3071 {
            net = (dmg(0) + dmg(1)) / 2.0 * tgt.magic_mult;
            s.lines.push("Tek kullanım, asgari ve azami hasarın ortalaması.".into());
        } else if rec.id == 3004 {
            let formulas = rec.formulas();
            net = (self.value(formulas.first()) + self.value(formulas.get(1))) / 2.0 * tgt.phys_mult;
            s.lines.push("Tek roket, orta mesafe tahmini. Eksik can hasarı hariç.".into());
        } else if let Some(f) = damage.first().filter(|_| rec.id != 2134) {
            let mult = if rec.id == 1358 || f.role == "damage_true" {
                1.0
            } else if f.role == "damage_physical" {
                tgt.phys_mult
            } else {
                tgt.magic_mult
            };
            net = dmg(0) * mult;
        }
        if net > 0.0 || rec.id == 1027 {
            let fraction = net / tgt.avg_max_hp;
            s.mech = if net > 0.0 { 6.0 + 18.0 * fraction } else { 0.0 };
            s.lines.push(format!(
                "Tahmini toplam ~{} hasar (hedef canının %{} kadarı).",
                num(round(net)),
                num(round1(fraction * 100.0))
            ));
            s.evaluated = true;
        }
    }

    fn riot_formulas(&self, s: &mut Scores) {
        let (rec, sim, stack, stats, tgt, ehp) = (&self.rec, &self.sim, &self.stack, self.ctx.stats, &self.ctx.target, &self.ehp);
        let level = self.ctx.level;
        let is_ap = self.ctx.path == "Full AP";
        let is_ad = self.ctx.path == "Full AD";
        let time_left = clamp((22.0 - self.ctx.minutes) / 18.0, 0.08, 1.0);
        let ref_target_ehp = tgt.avg_ehp.max(1200.0);
        let stacked = if stack.active { stack.avg_active_stacks10s } else { 0.0 };

        for f in rec.formulas() {
            let role = f.role.as_str();
            if rec.id == 2005 && role == "damage_physical" {
                // Normal ve düşük can kritik atışları aynı anda gerçekleşmez.
                // Hedef canı bilinmediği için temel hesapta normal atış kullan.
                if f.key != "Calc_Damage_Per_Shot" {
                    continue;
                }
                let shot = self.value(Some(f)) * tgt.phys_mult;
                let volley = shot * sim.sub_ticks_per_proc;
                // Hasar zaten azaltıldı. Zırhı EHP üzerinden ikinci kez uygulama.
                let targets = or(tgt.nearby, 1.0);
                let speed = self.value(rec.formulas().iter().find(|g| g.role == "move_speed"));
                s.mech += clamp(6.0 + volley * targets / tgt.avg_max_hp * 18.0, 2.0, 22.0);
                // Birikim sırasındaki ortalama hız, altı adımlı zincirin yarısında tahmin edilir.
                s.item += 30.0 * speed * 3.0;
                s.lines.push(format!(
                    "Salvo alanında tahmini {} hedef. Stil yükü başına %{} hareket hızı (ortalama 3 yük varsayımı).",
                    num(targets),
                    num(round2(speed * 100.0))
                ));
                s.evaluated = true;
                s.lines.push(format!(
                    "Tek tam salvo · 10 normal isabet × ~{} ≈ {} fiziksel hasar. Düşük can kritiği hariç.",
                    num(round(shot)),
                    num(round(volley))
                ));
                continue;
            }
            match role {
                "damage_magic" | "damage_physical" | "damage_true" | "damage_generic" => {
                    let raw = eval_formula(Some(f), stats, level, stacked);
                    if raw <= 0.0 {
                        continue;
                    }
                    let (mult, label) = match role {
                        "damage_true" => (1.0, "gerçek"),
                        "damage_physical" => (tgt.phys_mult, "fiziksel"),
                        _ => (tgt.magic_mult, "büyü"),
                    };
                    let per_proc = raw * mult;
                    let dmg3 = per_proc * sim.triggers3s;
                    let dmg10 = per_proc * sim.triggers10s;
                    let share = clamp(dmg10 / ref_target_ehp, 0.0, 2.0);
                    s.mech += clamp(6.0 + share * 18.0, 2.0, 22.0);
                    s.trigger += clamp((sim.triggers10s - 1.0) * 1.4, 0.0, 12.0);
                    s.item += clamp(((stats.ap + stats.bonus_ad) / 60.0) * 1.6, 0.0, 12.0);
                    s.evaluated = true;
                    let ticks = if sim.sub_ticks_per_proc > 1.0 {
                        format!(" ({} alt tik toplamı)", num(sim.sub_ticks_per_proc))
                    } else {
                        String::new()
                    };
                    s.lines.push(format!(
                        "[Riot AST] {} ({label}): ham ~{} × direnç({}) = ~{}/tetik{ticks} | 3sn: ~{} · 10sn ({} tetik): ~{} (hedef EHP %{})",
                        f.key,
                        num(round(raw)),
                        num(mult),
                        num(round(per_proc)),
                        num(round(dmg3)),
                        num(sim.triggers10s),
                        num(round(dmg10)),
                        num(round(share * 100.0))
                    ));
                }
                "max_hp_damage_magic" | "max_hp_damage_physical" | "max_hp_damage_true" | "max_hp_damage" => {
                    let pct = eval_formula(Some(f), stats, level, stacked);
                    if pct > 0.0 && pct <= 1.0 {
                        let mult = match role {
                            "max_hp_damage_true" => 1.0,
                            "max_hp_damage_physical" => tgt.phys_mult,
                            _ => tgt.magic_mult,
                        };
                        let dmg10 = tgt.avg_max_hp * pct * mult * sim.triggers10s;
                        s.mech += clamp((dmg10 / ref_target_ehp) * 20.0 + 5.0, 2.0, 22.0);
                        s.trigger += clamp((sim.triggers10s - 1.0) * 1.2, 0.0, 10.0);
                        s.evaluated = true;
                        s.lines.push(format!(
                            "[Riot AST] {}: hedef azami canın %{}'i -> 10sn net ~{} hasar (×{})",
                            f.key,
                            num(round1(pct * 100.0)),
                            num(round(dmg10)),
                            num(mult)
                        ));
                    }
                }
                "damage_amp" => {
                    let amp = eval_formula(Some(f), stats, level, stacked);
                    if amp > 0.0 && amp <= 5.0 {
                        s.mech += clamp(8.0 + amp * 10.0, 4.0, 22.0);
                        s.evaluated = true;
                        s.lines
                            .push(format!("[Riot AST] {}: +%{} hasar çarpanı", f.key, num(round(amp * 100.0))));
                    }
                }
                "shield" | "heal" | "missing_hp_heal" => {
                    if rec.id == 2099 && f.key == "Calc_Heal_Max" {
                        continue;
                    }
                    let raw = if rec.id == 2099 && f.key == "Calc_Heal_Min" {
                        (self.value(Some(f)) + self.value(self.formula("Calc_Heal_Max"))) / 2.0
                    } else if role == "missing_hp_heal" {
                        tgt.avg_max_hp * 0.4 * self.value(Some(f))
                    } else {
                        eval_formula(Some(f), stats, level, stacked)
                    };
                    if raw >= 1.0 {
                        let value = ehp.value_of_heal_or_shield(raw);
                        let own = clamp(value / ehp.avg_ehp, 0.0, 1.5);
                        s.mech += clamp(6.0 + own * 18.0, 3.0, 22.0);
                        s.evaluated = true;
                        s.lines.push(format!(
                            "[Riot AST] {}: ham ~{} -> EHP ~{} (kendi EHP %{}, direnç ×{})",
                            f.key,
                            num(round(raw)),
                            num(round(value)),
                            num(round(own * 100.0)),
                            num(ehp.resist_mult)
                        ));
                    }
                }
                "resist" => {
                    let val = eval_formula(Some(f), stats, level, stacked);
                    if val > 0.0 {
                        let gain = ehp.gain_from_resists(val, val);
                        s.mech += clamp(5.0 + (gain / ehp.avg_ehp) * 40.0, 2.0, 18.0);
                        s.evaluated = true;
                        s.lines.push(format!(
                            "[Riot AST] {}: +{} Zırh/BD -> +{} EHP (+%{})",
                            f.key,
                            num(round1(val)),
                            num(round(gain)),
                            num(round1((gain / ehp.avg_ehp) * 100.0))
                        ));
                    }
                }
                "lethality" | "penetration" => {
                    let val = eval_formula(Some(f), stats, level, stacked);
                    if val > 0.0 {
                        let useful = if is_ap || is_ad { 1.0 } else { 0.25 };
                        s.future += clamp(val * 0.5 * useful * time_left, 0.0, 10.0);
                        s.evaluated = true;
                        s.lines.push(format!(
                            "[Riot AST] {}: ~+{} (10sn ort. yük: {})",
                            f.key,
                            num(round1(val)),
                            num(stack.avg_active_stacks10s)
                        ));
                    }
                }
                _ => {}
            }
        }
    }

    /// Doğrulanmış sayısal Riot mekanikleri (values / resmi açıklama geçersiz kılmaları).
    fn quant_mechanics(&self, s: &mut Scores, tier: &str) {
        let (rec, stats, ehp, kit, champ) = (&self.rec, self.ctx.stats, &self.ehp, &self.kit, self.ctx.champ);
        let is_ap = self.ctx.path == "Full AP";
        let is_ad = self.ctx.path == "Full AD";
        let is_tank = self.ctx.path == "Full Tank";
        let is_heal = self.ctx.path == "Aşırı İyileştirme / Destek";
        let id = rec.id;
        let pct = |v: f64| num(round(v * 100.0));
        let (ap_amp, ad_amp, health_amp) = (rec.q("apAmp"), rec.q("adAmp"), rec.q("healthAmp"));

        if id == 3059 {
            let from_mana = stats.item_mana / or(rec.over("ManaToAPDenominator").unwrap_or(0.0), 10.0);
            let amp = or(rec.over("APAmp").unwrap_or(0.0), 0.15);
            let bonus = (stats.ap + from_mana) * amp;
            s.item += clamp(from_mana * 0.14 + bonus * 0.08, 0.0, 16.0);
            s.mech += if is_ap { 8.0 } else { -8.0 };
            s.evaluated = true;
            s.lines.push(format!(
                "[Riot] Mana->YG: +{} YG + %{} YG çarpanı (~+{} ek YG)",
                num(round1(from_mana)),
                pct(amp),
                num(round1(bonus))
            ));
        } else if id == 3094 {
            let cur_ap = 30.0 + stats.bonus_hp * 0.04;
            s.item += clamp(cur_ap * if is_ap { 0.12 } else { 0.06 }, 0.0, 14.0);
            s.mech += clamp(cur_ap * 0.10, 2.0, 16.0);
            s.evaluated = true;
            s.lines.push(format!(
                "[Riot] Zombeyin: 30 + 0,04 × {} ilave can = +{} YG (kesintisiz)",
                num(round(stats.bonus_hp)),
                num(round1(cur_ap))
            ));
        } else if ap_amp != 0.0 && id != 1053 && !(ad_amp != 0.0 && is_ad) {
            let gain = stats.ap * ap_amp;
            s.item += clamp(gain * if is_ap { 0.12 } else { 0.03 }, 0.0, 14.0);
            s.mech += if is_ap { 7.0 } else { -2.0 };
            s.evaluated = true;
            s.lines
                .push(format!("[Riot] APAmp +%{} -> ~+{} YG", pct(ap_amp), num(round1(gain))));
        }
        if ad_amp != 0.0 && id != 1053 && (ap_amp == 0.0 || is_ad) {
            let gain = if ap_amp != 0.0 { stats.bonus_ad } else { stats.total_ad } * ad_amp;
            s.item += clamp(gain * if is_ad { 0.16 } else { 0.03 }, 0.0, 14.0);
            s.mech += if is_ad { 7.0 } else { -2.0 };
            s.evaluated = true;
            s.lines
                .push(format!("[Riot] ADAmp +%{} -> ~+{} SG", pct(ad_amp), num(round1(gain))));
        }
        if health_amp != 0.0 && id != 1053 {
            let gain = ehp.gain_from_hp(stats.max_hp * health_amp);
            s.item += clamp((gain / ehp.avg_ehp) * 24.0, 0.0, 14.0);
            s.mech += if is_tank { 10.0 } else { 4.0 };
            s.evaluated = true;
            s.lines
                .push(format!("[Riot] HealthAmp +%{} -> +{} EHP", pct(health_amp), num(round(gain))));
        }
        let reduction = rec.q("damageReduction");
        if reduction != 0.0 && id != 1013 {
            let value = |key| rec.value(key).unwrap_or(f64::NAN);
            let chance = if id == 1080 {
                value("MaxChance").min(stats.crit_chance + value("CritChance"))
            } else {
                1.0
            };
            let gain = (1.0 / (1.0 - chance * reduction).max(0.25)) - 1.0;
            s.mech += clamp(gain * 28.0, if id == 1080 { 0.0 } else { 4.0 }, 18.0);
            s.evaluated = true;
            s.lines.push(format!(
                "[Riot] Hasar Azaltma %{} × %{} olasılık → +%{} EHP",
                pct(reduction),
                num(round1(chance * 100.0)),
                num(round1(gain * 100.0))
            ));
        }
        let pen = rec.q("percentPen");
        if pen > 0.0 {
            let usefulness = if is_ap || is_ad { 1.0 } else { 0.25 };
            s.mech += clamp(pen * 45.0 * usefulness, 2.0, 16.0);
            s.evaluated = true;
            s.lines.push(format!("[Riot] +%{} Zırh Delme / Büyü Nüfuzu", pct(pen)));
        }
        let shred = rec.q("shredPct");
        if shred > 0.0 && self.stack.active {
            let avg = self.stack.avg_active_stacks10s * shred * 100.0;
            s.mech += clamp(avg * 0.75, 2.0, 16.0);
            s.evaluated = true;
            s.lines.push(format!(
                "[Riot] Erozyon: 10sn ort. {} yük -> ~%{} zırh/BD eksiltme",
                num(self.stack.avg_active_stacks10s),
                num(round1(avg))
            ));
        }
        let per_ms = rec.q("bonusDmgPerMsDiff");
        if per_ms > 0.0 {
            let diff = (or(stats.move_speed_flat, 345.0) - 340.0).max(0.0);
            let bonus = diff * per_ms * 100.0;
            s.mech += clamp(5.0 + bonus * 0.9, 4.0, 18.0);
            s.evaluated = true;
            s.lines.push(format!(
                "[Riot] Hız farkı (~+{} HH) -> +%{} hasar",
                num(round(diff)),
                num(round1(bonus))
            ));
        }
        let hs_amp = rec.q("healShieldAmp");
        if hs_amp > 0.0 {
            let has = kit.has_heal_or_shield() || is_heal;
            s.mech += if has { clamp(hs_amp * 40.0, 4.0, 18.0) } else { -4.0 };
            s.evaluated = true;
            s.lines.push(format!("[Riot] +%{} İyileştirme ve Kalkan Gücü", pct(hs_amp)));
        }
        let minion = rec.q("minionDmgInc");
        if minion > 0.0 {
            let count = (kit.summon + kit.clone) as f64;
            s.mech += if count > 0.0 {
                clamp(12.0 + count * 6.0, 12.0, 24.0)
            } else {
                -14.0
            };
            s.evaluated = true;
            s.lines.push(format!(
                "[Riot] Çağrılan birim/klon (%{} artış): {} kaynak",
                pct(minion),
                num(count)
            ));
        }
        let stack_mod = rec.q("stackModifier");
        if stack_mod > 0.0 {
            s.mech += if champ.stack_types.is_empty() { -12.0 } else { 18.0 };
            s.evaluated = true;
            s.lines.push(format!("[Riot] Kalıcı yük çarpanı ×{}", num(stack_mod)));
        }
        if id == 1214 && (kit.verified_spin || kit.wiki_spin || tier == "oyun_ici_dogrulanmis" || tier == "kaynakla_dogrulanmis") {
            let core = kit.verified_spin || tier == "oyun_ici_dogrulanmis";
            s.mech += if core { 16.0 } else { 12.0 };
            s.evaluated = true;
            s.lines.push(format!(
                "[Riot] Dön Kazan: dönüş yeteneklerinde +%{} hasar, +{} YH",
                pct(or(rec.over("SpinDamageAmp").unwrap_or(0.0), 0.3)),
                num(or(rec.over("SpinHaste").unwrap_or(0.0), 30.0))
            ));
        }
    }

    /// #1004 Temeli Sağlam: güçlenen temel yeteneklerden önce kaybedilen ulti payını tahmin et.
    fn back_to_basics(&self, s: &mut Scores) {
        let (kit, stats, champ, level) = (&self.kit, self.ctx.stats, self.ctx.champ, self.ctx.level);
        let ult = kit.ult;
        let profile = ULTIMATE_PROFILES.get(&champ.key);
        let flag = |pick: fn(&super::coeffs::Flags) -> bool| profile.is_some_and(|p| pick(&p.flags));
        // Hazır tek rotasyon, azaltma öncesi birimlerle. Katsayı yoksa seviye ve
        // uyarlanabilir yatırımdan bir büyü yaklaşık hesaplanır.
        let unit = 60.0 + 10.0 * level + (stats.ap * 0.55).max(stats.bonus_ad * 0.8);
        let power = |a: &V5Ability| -> f64 {
            let Some(rows) = profile.and_then(|p| p.slots.get(&a.slot)).filter(|r| !r.is_empty()) else {
                return if a.damage_types.is_empty() { 0.0 } else { unit };
            };
            let total = rows.iter().fold(0.0, |sum, row| {
                sum + row.iter().fold(0.0, |d, (kind, values)| {
                    let stage = if a.slot == "R" && values.len() == 3 {
                        (level >= 11.0) as u8 as f64 + (level >= 16.0) as u8 as f64
                    } else {
                        round((values.len() as f64 - 1.0) * clamp((level - 1.0) / 17.0, 0.0, 1.0))
                    };
                    let scale = match kind.as_str() {
                        "" => 100.0,
                        "% AP" => stats.ap,
                        "% AD" => stats.total_ad,
                        "% bonus AD" => stats.bonus_ad,
                        _ => f64::NAN,
                    };
                    d + values.get(stage as usize).copied().unwrap_or(f64::NAN) * scale / 100.0
                })
            });
            total / rows.len() as f64
        };
        let utility = |a: &V5Ability| {
            unit * ((a.cc_type == "hard_cc") as u8 as f64
                + (a.heal_type != "none" || a.shield_type != "none") as u8 as f64
                + (a.mobility_type != "none") as u8 as f64 / 2.0)
        };
        let rotation = kit.basic.iter().fold(0.0, |sum, a| sum + (unit / 3.0).max(power(a) + utility(a)));
        let global_hit = flag(|f| f.global) && ult.is_some_and(|u| u.raw_range >= 10000.0 && !u.damage_types.is_empty());
        let targets = if global_hit {
            1.0 + 4.0 * 0.65
        } else if ult.is_some_and(|u| u.is_aoe) {
            1.5
        } else {
            1.0
        };
        let mut reasons: Vec<String> = Vec::new();
        let mut lost = 0.0;
        if let Some(ult) = ult {
            lost = (unit / 2.0).max(power(ult) + utility(ult)) * targets;
            if global_hit {
                reasons.push("harita geneli çoklu hedef".into());
            }
            if flag(|f| f.targeted) && !ult.damage_types.is_empty() {
                lost *= 1.2;
                reasons.push("hedef seçilen hasar".into());
            }
            if flag(|f| f.execute) {
                lost += unit / 2.0;
                reasons.push("koşullu infaz".into());
            }
            if flag(|f| f.save) {
                lost += unit;
                reasons.push("koruma".into());
            }
            if flag(|f| f.form) {
                lost += rotation;
                reasons.push("ikinci yetenek seti".into());
            }
            if flag(|f| f.copy) {
                lost += rotation * 0.65;
                reasons.push("rakip ultisini kopyalama".into());
            }
            if ult.cc_type == "hard_cc" {
                reasons.push("kitle kontrolü".into());
            }
            if ult.is_ammo_ult {
                lost += unit / 2.0;
                reasons.push("çoklu yük".into());
            }
            let tied: Vec<i64> = [1011, 1088, 1112, 1194, 1211, 1344, 1349, 1413, 3055, 3118]
                .into_iter()
                .filter(|id| self.ctx.owned.contains(id))
                .collect();
            if !tied.is_empty() {
                let repeat = tied.contains(&1088) as u8 as f64;
                lost += repeat * lost + (tied.len() as f64 - repeat) * unit;
                reasons.push(format!("{} ulti eklentisi devre dışı", tied.len()));
            }
        }
        let impact = lost / (rotation + lost).max(1.0);
        let basics = kit
            .basic
            .iter()
            .filter(|a| !a.damage_types.is_empty() || a.heal_type != "none" || a.shield_type != "none")
            .count();
        let coverage = basics as f64 / 3.0;
        let gain = (1.0 + self.rec.value("DamageAmp").unwrap_or(f64::NAN) * coverage) * (1.0 + 0.5 * self.cd.cast_rate_gain_pct / 100.0);
        let bonus = 40.0 * (gain - 1.0);
        let cost = 40.0 * gain * impact;
        s.mech = bonus - cost;
        s.evaluated = true;
        let name = ult.map(|u| u.name_tr.as_str()).filter(|n| !n.is_empty()).unwrap_or("R");
        s.lines.push(format!(
            "{name} mühürlenir. Tahmini ulti payı %{}. {basics} temel yetenek, +%35 etki ve +70 hız birlikte hesaplandı.",
            num(round(impact * 100.0))
        ));
        s.lines.push(format!(
            "Temel yetenek kazancı +{} · Ulti kaybı −{} · Net mekanik {}",
            num(round1(bonus)),
            num(round1(cost)),
            num(round1(s.mech))
        ));
        let reasons = if reasons.is_empty() {
            "yetenek etkisi".to_string()
        } else {
            reasons.join(", ")
        };
        let source = if profile.is_some_and(|p| p.slots.contains_key("R")) {
            "yerel 25.08 katsayıları"
        } else {
            "yaklaşık yetenek değeri"
        };
        s.lines.push(format!("Hazır komboda tahmin · {reasons} · {source}"));
    }

    /// Kart başına tek seçenekli özel hesaplar; hiçbiri uymuyorsa bekleme süresi kazancı.
    fn special(&self, s: &mut Scores) {
        let (rec, stats, ehp_tgt, level) = (&self.rec, self.ctx.stats, &self.ctx.target, self.ctx.level);
        let is_ad = self.ctx.path == "Full AD";
        let is_tank = self.ctx.path == "Full Tank";
        match rec.id {
            1053 => {
                // Dirilişte dönüşümlü biçimler. Uyarlanabilir güç bir kez verilir.
                let adaptive = if is_ad {
                    stats.total_ad * rec.q("adAmp")
                } else {
                    stats.ap * rec.q("apAmp")
                };
                let large = clamp(adaptive * if is_ad { 0.16 } else { 0.12 }, 0.0, 14.0)
                    + rec.q("healthAmp") * 24.0
                    + if is_tank { 10.0 } else { 4.0 };
                let small = clamp(self.cd.cast_rate_gain_pct * 0.14, 0.0, 14.0) + 6.0;
                s.mech = (large + small) / 2.0;
                s.evaluated = true;
                s.lines
                    .push("Dirilişte iki biçimden biri gelir. Güç ve can ile hız biçimleri eşit olasılıkla değerlendirildi.".into());
            }
            3063 => {
                let hp = stats.bonus_hp.max(0.0);
                let pen = 10.0 + 15.0 * (level - 1.0) / 17.0 + hp * 0.05;
                let useful = ehp_tgt.eff_armor.min(pen);
                let physical = if is_ad {
                    1.0
                } else if is_tank {
                    0.35
                } else {
                    0.12
                };
                let gain = physical * useful / (100.0 + ehp_tgt.eff_armor - useful);
                let retained = 1.0 - hp / stats.max_hp.max(1.0);
                // Yaklaşık göreli takas değeri: hasar çıktısı × kalan can.
                s.mech = 50.0 * ((1.0 + gain) * retained - 1.0);
                s.item = 0.0;
                s.trigger = 0.0;
                s.evaluated = true;
                s.lines.clear();
                s.lines.push(format!(
                    "−{} ilave can · +{} zırh deşme · hedefe etkili {}",
                    num(round(hp)),
                    num(round1(pen)),
                    num(round1(useful))
                ));
                s.lines.push(format!(
                    "Tahmini hasar +%{} · kalan can %{}",
                    num(round1(gain * 100.0)),
                    num(round1(retained * 100.0))
                ));
            }
            1004 => self.back_to_basics(s),
            1019 => {
                let moves = dash_basics(&self.kit);
                let flat = rec.q("flatHaste");
                let extra = moves.iter().fold(0.0, |n, a| {
                    let casts = |haste: f64| (9.99 / ability_cd_at_level(Some(a), level, haste)).floor();
                    n + casts(stats.ability_haste + flat) - casts(stats.ability_haste)
                });
                s.mech = if moves.is_empty() { -14.0 } else { 24.0 * extra / (extra + 3.0) };
                s.evaluated = true;
                s.lines.push(self.cd.detail.clone().unwrap_or_default());
                s.lines.push(format!("10 sn içinde en fazla {} ek kullanım fırsatı.", num(extra)));
            }
            _ => {
                if let Some(detail) = &self.cd.detail {
                    s.trigger += clamp(self.cd.cast_rate_gain_pct * 0.14, 0.0, 14.0);
                    s.evaluated = true;
                    s.lines.push(format!("[Riot] {detail}"));
                }
            }
        }
    }
}

/// Birleşik Carbon değerlendirmesi; katsayı kaydı yoksa None.
pub fn evaluate(id: i64, ctx: &Context, slot: Option<&str>, tier: &str) -> Option<Evaluation> {
    let rec = Record::load(id)?;
    let kit = summarize_kit(ctx.champ);
    let sim = simulate_combat_windows(&rec, ctx.champ, &kit, ctx.stats, ctx.level, ctx.owned, slot);
    let stack = simulate_stacking(&rec, &sim);
    let cd = cooldown_economy(&rec, ctx.champ, ctx.stats, &sim, ctx.level, slot);
    let crit_info = crit_contribution(&rec, ctx.champ, &kit, ctx.stats, ctx.path, slot);
    let card = Card {
        ehp: Ehp::new(ctx.stats),
        rec,
        ctx,
        kit,
        sim,
        stack,
        cd,
    };
    let (rec, sim, stack) = (&card.rec, &card.sim, &card.stack);
    let mut s = Scores::default();

    // Etkiler etkinleşme biçimine göre gruplanır. Kullanım sayısı, hedef ve kullanım başı
    // vuruş ayrı birimlerdir; pencerede toplanan hasara ek tetik ya da YG puanı verilmez.
    let scoped = sim.event_kind == "active" || sim.event_kind == "snowball" || rec.id == 1027 || rec.id == 2098;
    if scoped {
        card.scoped_formulas(&mut s);
    } else {
        card.riot_formulas(&mut s);
    }
    card.quant_mechanics(&mut s, tier);
    card.special(&mut s);

    if let Some(detail) = &crit_info.detail {
        s.item += clamp(crit_info.expected_dps_gain_pct * 0.25, 0.0, 14.0);
        s.evaluated = true;
        s.lines.push(format!("[Riot] {detail}"));
    }

    if stack.active {
        let max = stack
            .max_stacks
            .filter(|m| *m != 0.0)
            .map_or(String::new(), |m| format!(" / maks {}", num(m)));
        s.lines.push(format!(
            "[Yük≠Tetik] süre={}sn | 3sn ort.={} · 10sn ort.={}{max}{}",
            stack.stack_duration_sec.map_or("∞".to_string(), num),
            num(stack.avg_active_stacks3s),
            num(stack.avg_active_stacks10s),
            if stack.expired_between_hits {
                " [vuruş arası düştü!]"
            } else {
                ""
            }
        ));
    }
    if sim.icd_gated {
        let gate = match (sim.global_icd, sim.per_target_icd) {
            (Some(g), _) => format!("global {}sn", num(g)),
            (None, p) => format!("hedef başı {}sn", p.map_or("null".to_string(), num)),
        };
        s.lines.push(format!(
            "[ICD Kapısı] Ham olay {} -> gerçek 10sn tetik {} ({gate})",
            num(sim.raw_events10s),
            num(sim.triggers10s)
        ));
    }
    s.lines.push(ctx.target.note.clone());

    // Dürüst katalog sınıfı
    let catalog_class = if rec.source_class == "gercek_formul" && !s.evaluated {
        "mevcut_v5_tarafindan_hesaplanan".to_string()
    } else {
        rec.source_class.clone()
    };
    let id = rec.id;
    let replace_combat = scoped || [1004, 1019, 1053, 1079, 2005, 3063].contains(&id);
    let (coeff_found, source) = (rec.coeff_found, rec.source.clone());
    let Card { ehp, sim, stack, cd, .. } = card;

    Some(Evaluation {
        replace_combat,
        catalog_class,
        coeff_found,
        math_evaluated: s.evaluated,
        source,
        ehp,
        sim,
        stack,
        cd_econ: cd,
        crit_info,
        mech_score: round1(if id == 1004 { s.mech } else { clamp(s.mech, -16.0, 24.0) }),
        trigger_score: round1(clamp(s.trigger, -4.0, 16.0)),
        item_score: round1(clamp(s.item, -2.0, 16.0)),
        future_score: round1(clamp(s.future, 0.0, 12.0)),
        math_lines: s.lines,
    })
}
