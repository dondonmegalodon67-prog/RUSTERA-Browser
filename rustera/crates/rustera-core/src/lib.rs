//! Platform independent logic of RUSTERA Browser. No third-party dependencies.
pub mod adblock;
mod apps;
pub mod bookmarks;
pub mod calc;
pub mod controller;
pub mod downloads;
pub mod history;
pub mod json;
pub mod modules;
pub mod omnibox;
pub mod process;
pub mod quick;
pub mod serial;
pub mod settings;
pub mod store;
pub mod tabs;
pub mod tools;
pub mod util;
pub mod vault;
pub mod web;

pub use controller::{Controller, Effect, PageEvent};

/// Chromium switches shared by every view. SmartScreen stays enabled.
pub fn engine_arguments(settings: &settings::Settings, blocklist: &str) -> String {
    let mut args = String::from("--disable-features=msWebOOUI,msPdfOOUI");
    if settings.adblock {
        args.push(' ');
        args.push_str(&adblock::resolver_argument(blocklist));
    }
    if !settings.proxy.is_empty() {
        args.push_str(&format!(" --proxy-server={}", settings.proxy));
    }
    args
}

/// Seconds since the Unix epoch.
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
