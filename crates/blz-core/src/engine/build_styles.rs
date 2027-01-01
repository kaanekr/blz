use crate::data::champions::ChampionMeta;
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

/// `Auto` için None.
pub fn style_label(_style: BuildStyle) -> Option<&'static str> {
    todo!()
}
pub fn style_options(_champ: &ChampionMeta) -> Vec<StyleOption> {
    todo!()
}
/// V5 oynanış yolu ("Full AP" | "Full AD" | "Full Tank" | "Aşırı İyileştirme / Destek").
pub fn manual_path(_style: Option<BuildStyle>, _champ: &ChampionMeta) -> Option<&'static str> {
    todo!()
}
