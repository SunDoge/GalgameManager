#![allow(clippy::unreadable_literal)] // actuallly its readable ^o^
#![allow(clippy::needless_borrows_for_generic_args)] // https://github.com/rust-lang/rust-clippy/issues/17717

// Backend i18n: compile-time embedded JSON dictionaries under `locales/`.
// Adding a language = dropping a new `locales/<locale>.json` file in; missing
// keys fall back to en-US. The macro must be invoked at the crate root.
rust_i18n::i18n!("locales", fallback = "en-US");

pub mod archive;
pub mod bindings;
pub mod color;
pub mod db;
pub mod error;
pub mod exec;
pub mod host;
pub mod http;
mod logging;
pub mod plugin;
pub mod steam;
pub mod sync;
#[cfg(feature = "tauri-app")]
mod tauri_commands;
#[cfg(feature = "tauri-app")]
pub mod tray;
pub mod update;
pub mod utils;

#[cfg(feature = "tauri-app")]
mod desktop;
#[cfg(feature = "tauri-app")]
pub use desktop::run;

/// Sync rust-i18n's global locale from the app config. Called at startup
/// and whenever a config patch changes the language (see
/// `bindings::patch_config`, which also rebuilds the tray menu).
pub(crate) fn sync_locale_from_config() {
    let language = db::CONFIG.lock().settings.appearance.language.clone();
    rust_i18n::set_locale(&language);
}

#[cfg(test)]
mod i18n_tests {
    use std::collections::HashSet;

    use rust_i18n::t;

    /// Every locale file must cover the full en-US key set, so a missing
    /// translation fails here instead of shipping fallback text. Scales to
    /// new languages: dropping another `locales/*.json` in extends the check.
    #[test]
    fn all_locales_cover_the_fallback_key_set() {
        let dir = format!("{}/locales", env!("CARGO_MANIFEST_DIR"));
        let base: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(format!("{dir}/en-US.json")).unwrap())
                .unwrap();
        let base_keys: HashSet<&str> = base
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        for locale in rust_i18n::available_locales!() {
            let file = std::fs::read_to_string(format!("{dir}/{locale}.json")).unwrap();
            let value: serde_json::Value = serde_json::from_str(&file).unwrap();
            let keys: HashSet<&str> = value
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect();
            let missing: Vec<&str> = base_keys.difference(&keys).copied().collect();
            assert!(missing.is_empty(), "{locale} is missing keys: {missing:?}");
        }
    }

    #[test]
    fn t_translates_and_interpolates() {
        rust_i18n::set_locale("zh-CN");
        assert_eq!(t!("tray.quit"), "退出");
        assert_eq!(t!("hint.uploading", game = "X"), "正在上传: X...");
        rust_i18n::set_locale("en-US");
        assert_eq!(t!("tray.quit"), "Quit");
    }
}
