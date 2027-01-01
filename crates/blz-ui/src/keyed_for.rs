//! Leptos 0.8'in `<For>`'u, tek güncellemede hem sıra değişip hem satır eklenir/çıkarılırsa satırları
//! yanlış yere koyabiliyor (tachys 0.2 `diff`: yerinde kalan satırların kendi sırası denetlenmiyor).
//! Yalnızca sıralama ve yalnızca ekleme/çıkarma doğru çalıştığı için karışık güncelleme ikiye bölünür.
use leptos::prelude::*;
use leptos::task::{spawn_local, tick};
use std::collections::HashSet;
use std::hash::Hash;

/// Karışık güncellemede önce gösterilecek ara liste: eski satırların yeni sıraya dizilmiş hali.
/// Tek adımda güvenle geçilebiliyorsa None.
fn reorder_first<T: Clone, K: Eq + Hash>(old: &[T], new: &[T], key: impl Fn(&T) -> K) -> Option<Vec<T>> {
    let old_keys: Vec<K> = old.iter().map(&key).collect();
    let new_keys: HashSet<K> = new.iter().map(&key).collect();
    let old_set: HashSet<&K> = old_keys.iter().collect();
    let kept: Vec<&T> = new.iter().filter(|t| old_set.contains(&key(t))).collect();
    let in_order = old_keys
        .iter()
        .filter(|k| new_keys.contains(k))
        .eq(kept.iter().map(|t| key(t)).collect::<Vec<_>>().iter());
    if in_order || (kept.len() == old.len() && kept.len() == new.len()) {
        return None;
    }
    let leaving = old.iter().filter(|t| !new_keys.contains(&key(t)));
    Some(kept.into_iter().chain(leaving).cloned().collect())
}

/// `<For>` ile aynı kullanım.
#[component]
pub fn KeyedFor<IF, I, T, KF, K, EF, N>(each: IF, key: KF, children: EF) -> impl IntoView
where
    IF: Fn() -> I + Send + Sync + 'static,
    I: IntoIterator<Item = T> + 'static,
    T: Clone + Send + Sync + 'static,
    KF: Fn(&T) -> K + Send + Sync + Clone + 'static,
    K: Eq + Hash + 'static,
    EF: Fn(T) -> N + Send + Clone + 'static,
    N: IntoView + 'static,
{
    let collect = move || each().into_iter().collect::<Vec<T>>();
    let shown = RwSignal::new(untrack(&collect));
    let version = StoredValue::new(0_u64);
    let order_key = key.clone();
    Effect::new(move |first: Option<()>| {
        let next = collect();
        if first.is_none() && shown.with_untracked(|old| old.iter().map(&order_key).eq(next.iter().map(&order_key))) {
            return;
        }
        version.update_value(|v| *v += 1);
        let current = version.get_value();
        match shown.with_untracked(|old| reorder_first(old, &next, &order_key)) {
            None => shown.set(next),
            Some(step) => {
                shown.set(step);
                spawn_local(async move {
                    tick().await;
                    if version.try_get_value() == Some(current) {
                        shown.set(next);
                    }
                });
            }
        }
    });
    view! { <For each=move || shown.get() key=key children=children /> }
}

#[cfg(test)]
mod tests {
    use super::reorder_first;

    #[test]
    fn splits_only_mixed_updates() {
        let step = |old: &[i32], new: &[i32]| reorder_first(old, new, |v| *v);
        assert_eq!(step(&[6, 1, 4], &[3, 2, 4, 1, 6]), Some(vec![4, 1, 6]));
        assert_eq!(step(&[1, 2, 3], &[3, 1]), Some(vec![3, 1, 2]));
        assert_eq!(step(&[1, 2, 3], &[3, 2, 1]), None);
        assert_eq!(step(&[1, 2, 3], &[1, 4, 3]), None);
        assert_eq!(step(&[], &[1, 2]), None);
    }
}
