use blz_ui::app::{App, View};
use leptos::prelude::*;
use wasm_bindgen::JsCast;

fn main() {
    console_error_panic_hook::set_once();
    let search = window().location().search().unwrap_or_default();
    let mode = web_sys::UrlSearchParams::new_with_str(&search).ok().and_then(|p| p.get("mode"));
    let view = View::from_mode(mode.as_deref());
    let root = document()
        .get_element_by_id("root")
        .expect("#root")
        .unchecked_into::<web_sys::HtmlElement>();
    leptos::mount::mount_to(root, move || view! { <App view=view /> }).forget();
}
