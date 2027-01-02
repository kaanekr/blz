fn main() {
    // GNU ld otherwise auto-exports the dependency graph and can exceed PE's ordinal limit.
    // Keep explicit exports and leave the executable and MSVC builds unchanged.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu")
    {
        println!("cargo:rustc-cdylib-link-arg=-Wl,--exclude-all-symbols");
    }
    tauri_build::build()
}
