use super::build_profile::Passives;
use crate::data::champions::{ChampRole, ChampionMeta, DamageClass, Deals};
use crate::data::items::{StatKey, StatMap};
use serde::{Deserialize, Serialize};

/// Oyuncunun seçtiği build yönü; `Auto` eşyalardan okur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuildStyle {
    #[default]
    Auto,
    FullW,
    Ad,
    Crit,
    OnHit,
    Lethality,
    Ap,
    Bruiser,
    Tank,
    Support,
}

impl BuildStyle {
    /// Kaynaktaki BUILD_STYLES sırası (`Auto` hariç).
    pub const RULES: [Self; 9] = [
        Self::FullW,
        Self::Ad,
        Self::Crit,
        Self::OnHit,
        Self::Lethality,
        Self::Ap,
        Self::Bruiser,
        Self::Tank,
        Self::Support,
    ];
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::FullW => "full_w",
            Self::Ad => "ad",
            Self::Crit => "crit",
            Self::OnHit => "on_hit",
            Self::Lethality => "lethality",
            Self::Ap => "ap",
            Self::Bruiser => "bruiser",
            Self::Tank => "tank",
            Self::Support => "support",
        }
    }
    pub fn parse(text: &str) -> Option<Self> {
        std::iter::once(Self::Auto).chain(Self::RULES).find(|s| s.as_str() == text)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StyleOption {
    pub id: BuildStyle,
    pub label: String,
    pub fits: bool,
}

pub(crate) fn is_ap(c: &ChampionMeta) -> bool {
    c.damage == DamageClass::Ap || (c.damage == DamageClass::Tank && c.deals == Deals::Ap)
}

fn uses_ad(c: &ChampionMeta) -> bool {
    c.damage == DamageClass::Hybrid || !is_ap(c)
}

/// Şampiyon bu yönde hangi rol gibi oynanır; eşya ve eklenti kuralları buna göre çalışır.
pub(crate) struct StyleRule {
    pub label: &'static str,
    pub role: ChampRole,
    style: BuildStyle,
}

impl StyleRule {
    pub fn damage(&self, c: &ChampionMeta) -> DamageClass {
        match self.style {
            BuildStyle::OnHit if is_ap(c) || c.damage == DamageClass::Hybrid => DamageClass::Hybrid,
            BuildStyle::Bruiser if is_ap(c) => DamageClass::Ap,
            BuildStyle::Ap | BuildStyle::Support => DamageClass::Ap,
            BuildStyle::Tank => DamageClass::Tank,
            _ => DamageClass::Ad,
        }
    }

    pub fn apply_weights(&self, w: &mut StatMap) {
        use StatKey::*;
        let list: &[(StatKey, f64)] = match self.style {
            BuildStyle::FullW => &[
                (Hp, 1.2),
                (Ad, 1.2),
                (Haste, 0.55),
                (As, 0.1),
                (Armor, 0.15),
                (Mr, 0.15),
                (ArmorPen, 0.0),
                (Lethality, 0.0),
            ],
            BuildStyle::Ad => &[(Ad, 1.0), (Haste, 0.65), (As, 0.5)],
            BuildStyle::Crit => &[(Crit, 1.0), (As, 0.75), (Lethality, 0.2)],
            BuildStyle::OnHit => &[(As, 1.1), (Crit, 0.1), (Lethality, 0.05)],
            BuildStyle::Lethality => &[(Lethality, 1.1), (Crit, 0.05)],
            _ => &[],
        };
        for (key, value) in list {
            w[*key] = *value;
        }
    }

    pub fn apply_passives(&self, p: &mut Passives) {
        if self.style == BuildStyle::OnHit {
            p.on_hit = 1.2;
        }
    }

    /// Kiti bu yöne yatkın mı? Değilse de seçilebilir, yalnızca soluk gösterilir.
    pub fn fits(&self, c: &ChampionMeta) -> bool {
        use ChampRole::{Bruiser, Enchanter, Marksman, Skirmisher, Tank};
        match self.style {
            BuildStyle::Auto => true,
            BuildStyle::FullW => c.key == "sett",
            BuildStyle::Ad => uses_ad(c),
            BuildStyle::Crit => uses_ad(c) && (c.has("crit") || matches!(c.role, Marksman | Skirmisher)),
            BuildStyle::OnHit => c.has("on_hit") || c.has("attack_speed") || (uses_ad(c) && matches!(c.role, Marksman | Skirmisher)),
            BuildStyle::Lethality => uses_ad(c) && c.role != Tank && c.role != Enchanter,
            BuildStyle::Ap => is_ap(c) || c.damage == DamageClass::Hybrid || c.deals != Deals::Ad,
            BuildStyle::Bruiser => !c.ranged && c.role != Enchanter,
            BuildStyle::Tank => c.role == Tank || c.role == Bruiser || c.has("hp_stacker"),
            BuildStyle::Support => c.role == Enchanter || c.has("ally_support"),
        }
    }
}

/// `Auto` için None.
pub(crate) fn style_rule(style: BuildStyle) -> Option<StyleRule> {
    let (label, role) = match style {
        BuildStyle::Auto => return None,
        BuildStyle::FullW => ("Full W · Can + AD", ChampRole::Bruiser),
        BuildStyle::Ad => ("AD", ChampRole::Skirmisher),
        BuildStyle::Crit => ("Kritik", ChampRole::Marksman),
        BuildStyle::OnHit => ("İsabet", ChampRole::Skirmisher),
        BuildStyle::Lethality => ("Zırh deşme", ChampRole::Assassin),
        BuildStyle::Ap => ("AP", ChampRole::Mage),
        BuildStyle::Bruiser => ("Dövüşçü", ChampRole::Bruiser),
        BuildStyle::Tank => ("Tank", ChampRole::Tank),
        BuildStyle::Support => ("Destek", ChampRole::Enchanter),
    };
    Some(StyleRule { label, role, style })
}

/// `Auto` için None.
pub fn style_label(style: BuildStyle) -> Option<&'static str> {
    style_rule(style).map(|r| r.label)
}

/// Yatkınlık sıralamayı belirler, oyuncunun seçimini kısıtlamaz.
pub fn style_options(champ: &ChampionMeta) -> Vec<StyleOption> {
    let mut options: Vec<StyleOption> = BuildStyle::RULES
        .into_iter()
        .filter_map(style_rule)
        .filter(|rule| rule.style != BuildStyle::FullW || rule.fits(champ))
        .map(|rule| StyleOption {
            id: rule.style,
            label: rule.label.into(),
            fits: rule.fits(champ),
        })
        .collect();
    options.sort_by_key(|o| !o.fits);
    options.insert(
        0,
        StyleOption {
            id: BuildStyle::Auto,
            label: "Otomatik".into(),
            fits: true,
        },
    );
    options
}

/// V5 oynanış yolu ("Full AP" | "Full AD" | "Full Tank" | "Aşırı İyileştirme / Destek").
/// Eşya profiliyle aynı hasar yönü. Alt tür yalnız ilgili nitelikleri değiştirir.
pub fn manual_path(style: Option<BuildStyle>, champ: &ChampionMeta) -> Option<&'static str> {
    let rule = style_rule(style?)?;
    Some(match rule.style {
        BuildStyle::Support => "Aşırı İyileştirme / Destek",
        BuildStyle::Tank => "Full Tank",
        _ if rule.damage(champ) == DamageClass::Ap => "Full AP",
        _ => "Full AD",
    })
}
