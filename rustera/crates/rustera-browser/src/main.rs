// No console window in release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    if let Err(e) = app::run() {
        win::error_box(&format!(
            "RUSTERA Browser не удалось запустить / failed to start:\n\n{e}\n\n\
             Проверьте, что установлен Microsoft Edge WebView2 Runtime:\n\
             https://developer.microsoft.com/microsoft-edge/webview2/"
        ));
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("RUSTERA Browser runs on Windows 10/11. Core tests: cargo test -p rustera-core");
}
