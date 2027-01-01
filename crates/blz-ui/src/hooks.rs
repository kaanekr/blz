//! React'in `useEffect` davranışını Leptos üstünde kuran küçük yardımcılar.
use crate::bridge::Unlisten;
use leptos::prelude::*;
use leptos::task::spawn_local;
use send_wrapper::SendWrapper;
use std::cell::{Cell, RefCell};
use std::future::Future;
use std::rc::Rc;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

/// `useEffect(run, [deps])`: yalnızca `deps` değeri değişince çalışır; gövde başka sinyal izlemez.
/// Gövdede `cleanup` ile kayıt edilen temizlik bir sonraki çalışmadan önce çağrılır.
pub fn use_effect<D>(deps: impl Fn() -> D + Send + Sync + 'static, run: impl Fn(D) + 'static)
where
    D: PartialEq + Clone + Send + Sync + 'static,
{
    let deps = Memo::new(move |_| deps());
    Effect::new(move |_| {
        let value = deps.get();
        untrack(|| run(value));
    });
}

/// Yalnızca tarayıcı iş parçacığında yaşayan temizlik işi.
pub fn cleanup(f: impl FnOnce() + 'static) {
    let f = SendWrapper::new(f);
    on_cleanup(move || f.take()());
}

/// Değer aynıysa abonelere haber vermez (React'in ilkel değerlerde yaptığı gibi).
pub fn set_if_changed<T: PartialEq + Send + Sync + 'static>(signal: RwSignal<T>, value: T) {
    if signal.with_untracked(|old| *old != value) {
        signal.set(value);
    }
}

/// `listen(..).then(..)`: dinleyici hazır olmadan temizlenirse hemen bırakılır.
pub fn subscribe(listening: impl Future<Output = Unlisten> + 'static) {
    let disposed = Rc::new(Cell::new(false));
    let stop = Rc::new(RefCell::new(None::<Unlisten>));
    {
        let (disposed, stop) = (disposed.clone(), stop.clone());
        spawn_local(async move {
            let unlisten = listening.await;
            if disposed.get() {
                unlisten.stop();
            } else {
                *stop.borrow_mut() = Some(unlisten);
            }
        });
    }
    cleanup(move || {
        disposed.set(true);
        if let Some(unlisten) = stop.borrow_mut().take() {
            unlisten.stop();
        }
    });
}

/// `window.addEventListener` + temizlikte `removeEventListener`.
pub fn window_listener(name: &'static str, handler: impl FnMut(web_sys::Event) + 'static) {
    let closure = Closure::<dyn FnMut(web_sys::Event)>::new(handler);
    let _ = window().add_event_listener_with_callback(name, closure.as_ref().unchecked_ref());
    cleanup(move || {
        let _ = window().remove_event_listener_with_callback(name, closure.as_ref().unchecked_ref());
    });
}
