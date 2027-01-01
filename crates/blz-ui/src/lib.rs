//! BLZ Tactician arayüzü (Leptos, CSR). Motor ve veri tipleri `blz-core` kasasından gelir.
// `cargo test` SSR özelliğini açınca iç içe görünüm tipleri varsayılan sınırı aşıyor.
#![recursion_limit = "512"]
pub mod app;
pub mod archive;
pub mod bridge;
pub mod components;
pub mod hooks;
pub mod icons;
pub mod keyed_for;
pub mod storage;
pub mod training;
pub mod usage;
