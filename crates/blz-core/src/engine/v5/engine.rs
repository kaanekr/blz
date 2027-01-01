use super::types::*;

pub fn norm_path_name(_path: &str) -> String {
    todo!()
}
pub fn champ_playstyles(_champ_key: &str) -> Vec<&'static V5Playstyle> {
    todo!()
}
/// Şampiyon tanınmazsa ilk kayıt kullanılır.
pub fn compute_effective_stats(
    _champ: &str,
    _path: &str,
    _level: f64,
    _items: &[i64],
    _bonus: &std::collections::HashMap<String, f64>,
    _owned: &[i64],
) -> EffectiveStats {
    todo!()
}
pub fn rank(_input: &RankInput) -> RankOutput {
    todo!()
}
