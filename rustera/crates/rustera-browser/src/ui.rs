//! The interface is compiled into the executable: nothing is loaded from disk or network.

pub fn html() -> String {
    include_str!("../ui/index.html")
        .replace("/*STYLE*/", include_str!("../ui/style.css"))
        .replace(
            "/*SCRIPT*/",
            concat!(
                include_str!("../ui/app.js"),
                include_str!("../ui/tools.js"),
                include_str!("../ui/home.js")
            ),
        )
}

/// Forwards browser shortcuts pressed inside web pages. `token` stays inside the
/// closure, so page scripts cannot forge these messages.
pub fn shortcut_script(token: &str) -> String {
    include_str!("../ui/shortcuts.js").replace("__TOKEN__", token)
}
