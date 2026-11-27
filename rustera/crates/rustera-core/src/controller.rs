//! The whole browser behaviour as a state machine. The Windows shell only turns
//! `Effect`s into engine calls and feeds engine events back, so everything here
//! can be tested without an engine.
use std::io;
use std::path::{Path, PathBuf};

use crate::apps::Apps;
use crate::bookmarks::Bookmarks;
use crate::downloads::{Downloads, State};
use crate::history::History;
use crate::json::Json;
use crate::modules::MODULES;
use crate::process::Job;
use crate::quick::QuickLinks;
use crate::settings::Settings;
use crate::tabs::{Tabs, NEW_TAB};
use crate::{omnibox, store};

/// Separates the command from its arguments in interface messages.
pub const SEP: char = '\u{1f}';
const MAX_WALLPAPER: usize = 4 * 1024 * 1024;
const PAGES: &[&str] = &[
    "newtab",
    "history",
    "bookmarks",
    "downloads",
    "settings",
    "modules",
    "tools",
    "passwords",
    "vpn",
    "ai",
    "studio",
    "files",
    "network",
    "system",
    "devices",
    "docker",
    "ssh",
    "api",
    "home",
    "notes",
    "archive",
    "database",
    "workspaces",
    "backup",
    "colors",
    "notifications",
    "privacy",
    "projects",
];
/// Commands a web page may trigger through keyboard shortcuts. Nothing here
/// reads or changes stored data except bookmarking the page the user is on.
const PAGE_COMMANDS: &[&str] = &[
    "newtab",
    "newprivate",
    "close",
    "reopen",
    "next_tab",
    "prev_tab",
    "tab_1",
    "tab_2",
    "tab_3",
    "tab_4",
    "tab_5",
    "tab_6",
    "tab_7",
    "tab_8",
    "tab_9",
    "focus_address",
    "palette",
    "bookmark_toggle",
    "open_history",
    "open_downloads",
    "fullscreen",
    "zoom_in",
    "zoom_out",
    "zoom_reset",
    "vault_fill",
];

#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Run an external program in the background and report to `job_done`.
    Run(Job),
    /// Run a generated script in a web page.
    Eval {
        tab: u64,
        js: String,
    },
    /// Open a program in its own console window.
    Console {
        program: &'static str,
        args: Vec<String>,
    },
    /// Open a fixed Windows tool.
    Launch {
        program: &'static str,
        args: &'static [&'static str],
    },
    SerialOpen(Job),
    SerialSend(String),
    SerialClose,
    CreateView {
        tab: u64,
        url: String,
        private: bool,
    },
    LoadUrl {
        tab: u64,
        url: String,
    },
    CloseView {
        tab: u64,
    },
    Script {
        tab: u64,
        js: &'static str,
    },
    Zoom {
        tab: u64,
        factor: f64,
    },
    Print {
        tab: u64,
    },
    DevTools {
        tab: u64,
    },
    FocusView {
        tab: u64,
    },
    /// Recalculate which view is visible and how large it is.
    Layout,
    /// Run a script in the interface.
    Ui(String),
    ToggleFullscreen,
    ClearBrowsingData,
    /// Save text as a new file in the download folder.
    ExportFile {
        name: &'static str,
        content: String,
    },
    ShowInFolder {
        path: String,
    },
    OpenDownloadFolder,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PageEvent {
    LoadStarted(String),
    LoadFinished(String),
    Title(String),
    /// Address change without a page load (single page applications).
    Url(String),
}

#[derive(Debug, Default)]
struct Dirty {
    settings: bool,
    session: bool,
    history: bool,
    bookmarks: bool,
    downloads: bool,
    quick: bool,
}

pub struct Controller {
    pub(crate) dir: PathBuf,
    pub(crate) apps: Apps,
    pub settings: Settings,
    pub tabs: Tabs,
    pub history: History,
    pub bookmarks: Bookmarks,
    pub downloads: Downloads,
    pub(crate) wallpaper: String,
    pub(crate) quick: QuickLinks,
    pub(crate) overlay: bool,
    chrome_height: u32,
    pub(crate) restart_needed: bool,
    dirty: Dirty,
}

fn call(function: &str, value: Json) -> Effect {
    Effect::Ui(format!(
        "window.rustera&&window.rustera.{function}({})",
        value.dump()
    ))
}

impl Controller {
    pub fn load(dir: &Path) -> io::Result<Self> {
        let read = |name: &str| store::read_optional(&dir.join(name));
        let rows = |name: &str| read(name).map(|t| store::decode(&t));
        let settings = Settings::parse(&read("settings.tsv")?);
        let tabs = if settings.restore_session {
            Tabs::restore(&rows("session.tsv")?)
        } else {
            Tabs::default()
        };
        Ok(Controller {
            dir: dir.to_path_buf(),
            history: History::from_rows(&rows("history.tsv")?),
            bookmarks: Bookmarks::from_rows(&rows("bookmarks.tsv")?),
            downloads: Downloads::from_rows(&rows("downloads.tsv")?),
            wallpaper: read("wallpaper.txt")?,
            quick: QuickLinks::from_rows(&rows("quick.tsv")?),
            apps: Apps::load(dir)?,
            settings,
            tabs,
            overlay: false,
            chrome_height: 84,
            restart_needed: false,
            dirty: Dirty::default(),
        })
    }

    /// Writes only what changed. A failed file stays marked for the next try.
    pub fn save(&mut self) -> io::Result<()> {
        let dir = self.dir.clone();
        let write = |name: &str, text: String| store::write_atomic(&dir.join(name), &text);
        if self.dirty.settings {
            write("settings.tsv", self.settings.serialize())?;
            self.dirty.settings = false;
        }
        if self.dirty.session {
            write("session.tsv", store::encode(&self.tabs.session_rows()))?;
            self.dirty.session = false;
        }
        if self.dirty.history {
            write("history.tsv", store::encode(&self.history.rows()))?;
            self.dirty.history = false;
        }
        if self.dirty.bookmarks {
            write("bookmarks.tsv", store::encode(&self.bookmarks.rows()))?;
            self.dirty.bookmarks = false;
        }
        if self.dirty.downloads {
            write("downloads.tsv", store::encode(&self.downloads.rows()))?;
            self.dirty.downloads = false;
        }
        if self.dirty.quick {
            write("quick.tsv", store::encode(&self.quick.rows()))?;
            self.dirty.quick = false;
        }
        Ok(())
    }

    pub fn chrome_height(&self) -> u32 {
        self.chrome_height
    }

    /// The tab whose engine view should be visible, if any.
    pub fn visible_view(&self) -> Option<u64> {
        let tab = self.tabs.active();
        (!self.overlay && tab.has_view && !tab.is_internal()).then_some(tab.id)
    }

    /// Makes sure the active tab has a view, then refreshes the window.
    pub(crate) fn show_active(&mut self, fx: &mut Vec<Effect>) {
        let id = self.tabs.active_id();
        if let Some(tab) = self.tabs.get_mut(id) {
            if !tab.has_view && !tab.is_internal() {
                tab.has_view = true;
                tab.loading = true;
                fx.push(Effect::CreateView {
                    tab: id,
                    url: tab.url.clone(),
                    private: tab.private,
                });
            }
        }
        self.dirty.session = true;
        fx.push(Effect::Layout);
        if self.visible_view().is_some() {
            fx.push(Effect::FocusView { tab: id });
        }
    }

    fn navigate_tab(&mut self, id: u64, url: &str, fx: &mut Vec<Effect>) {
        if let Some(page) = url.strip_prefix("rustera://") {
            if !PAGES.contains(&page) {
                return;
            }
        }
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        tab.url = url.to_string();
        tab.title.clear();
        if tab.is_internal() {
            tab.loading = false;
            if tab.has_view {
                tab.has_view = false;
                fx.push(Effect::CloseView { tab: id });
            }
        } else if tab.has_view {
            tab.loading = true;
            fx.push(Effect::LoadUrl {
                tab: id,
                url: url.to_string(),
            });
        }
        self.show_active(fx);
    }

    pub(crate) fn open_tab(&mut self, url: &str, private: bool, fx: &mut Vec<Effect>) {
        self.tabs.open(url, private);
        self.overlay = false;
        self.show_active(fx);
        if url == NEW_TAB {
            fx.push(call("focusAddress", Json::Bool(true)));
        }
    }

    /// Opens an internal page, reusing a tab that already shows it.
    pub(crate) fn open_page(&mut self, page: &str, fx: &mut Vec<Effect>) {
        if !PAGES.contains(&page) {
            return;
        }
        let url = format!("rustera://{page}");
        let existing = self.tabs.all().iter().find(|t| t.url == url).map(|t| t.id);
        match existing {
            Some(id) => {
                self.tabs.activate(id);
                self.show_active(fx);
            }
            None if self.tabs.active().url == NEW_TAB => {
                let id = self.tabs.active_id();
                self.navigate_tab(id, &url, fx);
            }
            None => self.open_tab(&url, false, fx),
        }
    }

    fn close_tab(&mut self, id: u64, fx: &mut Vec<Effect>) {
        if let Some(tab) = self.tabs.close(id) {
            if tab.has_view {
                fx.push(Effect::CloseView { tab: id });
            }
            self.show_active(fx);
        }
    }

    fn zoom(&mut self, step: i32, fx: &mut Vec<Effect>) {
        let id = self.tabs.active_id();
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        tab.zoom = if step == 0 {
            100
        } else {
            (tab.zoom as i32 + step).clamp(30, 300) as u32
        };
        if tab.has_view {
            fx.push(Effect::Zoom {
                tab: id,
                factor: f64::from(tab.zoom) / 100.0,
            });
        }
    }

    fn suggestions(&self, query: &str) -> Json {
        let q = query.trim().to_lowercase();
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        if let Some(result) = crate::calc::evaluate(&q) {
            out.push(Json::obj(vec![
                ("url", Json::str(result.clone())),
                ("title", Json::str(format!("= {result}"))),
                ("kind", Json::str("calc")),
            ]));
        }
        if !q.is_empty() {
            let marked = self
                .bookmarks
                .items()
                .iter()
                .filter(|b| format!("{} {}", b.url, b.title).to_lowercase().contains(&q))
                .map(|b| (b.url.as_str(), b.title.as_str(), "bookmark"));
            let visited = self
                .history
                .search(&q, 20)
                .into_iter()
                .map(|e| (e.url.as_str(), e.title.as_str(), "history"));
            for (url, title, kind) in marked.chain(visited) {
                if out.len() < 8 && seen.insert(url) {
                    out.push(Json::obj(vec![
                        ("url", Json::str(url)),
                        ("title", Json::str(title)),
                        ("kind", Json::str(kind)),
                    ]));
                }
            }
        }
        Json::obj(vec![("query", Json::str(query)), ("items", Json::Arr(out))])
    }

    /// Handles a message from the trusted interface view.
    pub fn command(&mut self, message: &str, now: u64) -> Vec<Effect> {
        let mut parts = message.split(SEP);
        let name = parts.next().unwrap_or("");
        let args: Vec<&str> = parts.collect();
        let arg = |i: usize| args.get(i).copied().unwrap_or("");
        let id = |i: usize| arg(i).parse::<u64>().ok();
        let active = self.tabs.active_id();
        let view = self.tabs.active().has_view.then_some(active);
        let mut fx = Vec::new();
        // Commands that change nothing visible skip the redraw.
        let mut redraw = true;

        match name {
            "ready" => {
                fx.push(call("wallpaper", Json::str(self.wallpaper.clone())));
                self.show_active(&mut fx);
            }
            "navigate" => {
                if let Some(url) = omnibox::resolve(arg(0), self.settings.search_template()) {
                    self.overlay = false;
                    self.navigate_tab(active, &url, &mut fx);
                }
            }
            "newtab" => self.open_tab(NEW_TAB, false, &mut fx),
            "newprivate" => self.open_tab(NEW_TAB, true, &mut fx),
            "open" => {
                if let Some(url) = omnibox::resolve(arg(0), self.settings.search_template()) {
                    self.open_tab(&url, false, &mut fx);
                }
            }
            "page" => self.open_page(arg(0), &mut fx),
            "open_history" => self.open_page("history", &mut fx),
            "open_downloads" => self.open_page("downloads", &mut fx),
            "activate" => {
                if id(0).is_some_and(|i| self.tabs.activate(i)) {
                    self.overlay = false;
                    self.show_active(&mut fx);
                }
            }
            "next_tab" | "prev_tab" => {
                self.tabs.cycle(if name == "next_tab" { 1 } else { -1 });
                self.show_active(&mut fx);
            }
            "close" => self.close_tab(id(0).unwrap_or(active), &mut fx),
            // Pinned tabs survive; closed tabs can be reopened as usual.
            "close_others" => {
                let keep = id(0).unwrap_or(active);
                if self.tabs.activate(keep) {
                    let others: Vec<u64> = self
                        .tabs
                        .all()
                        .iter()
                        .filter(|t| t.id != keep && !t.pinned)
                        .map(|t| t.id)
                        .collect();
                    for other in others {
                        self.close_tab(other, &mut fx);
                    }
                    self.show_active(&mut fx);
                }
            }
            // As in other browsers, 9 selects the last tab.
            "tab_1" | "tab_2" | "tab_3" | "tab_4" | "tab_5" | "tab_6" | "tab_7" | "tab_8"
            | "tab_9" => {
                let tabs = self.tabs.all();
                let target = match name {
                    "tab_9" => tabs.last(),
                    _ => name[4..]
                        .parse::<usize>()
                        .ok()
                        .and_then(|n| tabs.get(n - 1)),
                };
                if let Some(target) = target.map(|t| t.id) {
                    self.tabs.activate(target);
                    self.overlay = false;
                    self.show_active(&mut fx);
                }
            }
            "reopen" => {
                if self.tabs.reopen().is_some() {
                    self.show_active(&mut fx);
                }
            }
            "move" => {
                if let (Some(i), Some(to)) = (id(0), id(1)) {
                    self.tabs.move_to(i, to as usize);
                    self.dirty.session = true;
                }
            }
            "pin" => {
                self.tabs.toggle_pin(id(0).unwrap_or(active));
                self.dirty.session = true;
            }
            "duplicate" => {
                if let Some(t) = self.tabs.get(id(0).unwrap_or(active)).cloned() {
                    self.open_tab(&t.url, t.private, &mut fx);
                }
            }
            "back" => fx.extend(view.map(|tab| Effect::Script {
                tab,
                js: "history.back()",
            })),
            "forward" => fx.extend(view.map(|tab| Effect::Script {
                tab,
                js: "history.forward()",
            })),
            "reload" => fx.extend(view.map(|tab| Effect::Script {
                tab,
                js: "location.reload()",
            })),
            "stop" => {
                if let Some(tab) = view {
                    fx.push(Effect::Script {
                        tab,
                        js: "window.stop()",
                    });
                    if let Some(t) = self.tabs.get_mut(tab) {
                        t.loading = false;
                    }
                }
            }
            "home" => self.navigate_tab(active, NEW_TAB, &mut fx),
            "zoom_in" => self.zoom(10, &mut fx),
            "zoom_out" => self.zoom(-10, &mut fx),
            "zoom_reset" => self.zoom(0, &mut fx),
            "print" => fx.extend(view.map(|tab| Effect::Print { tab })),
            "devtools" => fx.extend(view.map(|tab| Effect::DevTools { tab })),
            "fullscreen" => fx.push(Effect::ToggleFullscreen),
            "focus_address" => fx.push(call("focusAddress", Json::Bool(true))),
            "palette" => fx.push(call("palette", Json::Bool(true))),
            "overlay" => {
                self.overlay = arg(0) == "1";
                fx.push(Effect::Layout);
                redraw = false;
            }
            "chrome_height" => {
                if let Ok(h) = arg(0).parse::<u32>() {
                    self.chrome_height = h.clamp(40, 240);
                    fx.push(Effect::Layout);
                }
                redraw = false;
            }
            "suggest" => {
                fx.push(call("suggestions", self.suggestions(arg(0))));
                redraw = false;
            }
            "bookmark_toggle" => {
                let tab = self.tabs.active().clone();
                match self.bookmarks.find(&tab.url).map(|b| b.id) {
                    Some(b) => self.bookmarks.remove(b),
                    None => {
                        self.bookmarks.add("", &tab.title, &tab.url);
                    }
                }
                self.dirty.bookmarks = true;
            }
            "bookmark_update" => {
                if let Some(i) = id(0) {
                    self.dirty.bookmarks |= self.bookmarks.update(i, arg(1), arg(2), arg(3));
                }
            }
            "bookmark_remove" => {
                if let Some(i) = id(0) {
                    self.bookmarks.remove(i);
                    self.dirty.bookmarks = true;
                }
            }
            "bookmark_import" => {
                let added = self.bookmarks.import_html(arg(0));
                self.dirty.bookmarks = true;
                fx.push(call("imported", Json::num(added as u64)));
            }
            "bookmark_export" => fx.push(Effect::ExportFile {
                name: "rustera-bookmarks.html",
                content: self.bookmarks.export_html(),
            }),
            "history_remove" => {
                if let Some(i) = id(0) {
                    self.history.remove(i);
                    self.dirty.history = true;
                }
            }
            "history_clear" => {
                let since = match arg(0) {
                    "hour" => Some(now.saturating_sub(3600)),
                    "day" => Some(now.saturating_sub(86_400)),
                    "week" => Some(now.saturating_sub(7 * 86_400)),
                    "all" => Some(0),
                    _ => None,
                };
                if let Some(since) = since {
                    self.history.clear_since(since);
                    self.dirty.history = true;
                }
            }
            "clear_browsing_data" => fx.push(Effect::ClearBrowsingData),
            "setting" => {
                if self.settings.set(arg(0), arg(1)) {
                    self.dirty.settings = true;
                    self.restart_needed |= arg(0) == "adblock" || arg(0) == "proxy";
                    fx.push(Effect::Layout);
                } else {
                    fx.push(call("error", Json::str("setting")));
                }
            }
            "wallpaper" => {
                let data = arg(0);
                let image = [
                    "data:image/png;base64,",
                    "data:image/jpeg;base64,",
                    "data:image/webp;base64,",
                ]
                .iter()
                .any(|p| data.starts_with(p));
                if image && data.len() <= MAX_WALLPAPER {
                    match store::write_atomic(&self.dir.join("wallpaper.txt"), data) {
                        Ok(()) => {
                            self.wallpaper = data.to_string();
                            self.settings.set("background", "image");
                            self.dirty.settings = true;
                            fx.push(call("wallpaper", Json::str(data)));
                        }
                        Err(e) => fx.push(call("error", Json::str(e.to_string()))),
                    }
                } else {
                    fx.push(call("error", Json::str("wallpaper")));
                }
            }
            // index (empty for a new button), title, address
            "quick_save" => match self.quick.set(arg(0).parse().ok(), arg(1), arg(2)) {
                Ok(()) => {
                    self.dirty.quick = true;
                    fx.push(call("quickSaved", Json::Bool(true)));
                }
                Err(code) => fx.push(call("error", Json::str(code))),
            },
            "quick_remove" => {
                if let Some(i) = id(0) {
                    self.dirty.quick |= self.quick.remove(i as usize);
                    fx.push(call("quickSaved", Json::Bool(true)));
                }
            }
            "quick_move" => {
                if let (Some(from), Some(to)) = (id(0), id(1)) {
                    self.dirty.quick |= self.quick.move_to(from as usize, to as usize);
                }
            }
            "wallpaper_remove" => match std::fs::remove_file(self.dir.join("wallpaper.txt")) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => {
                    fx.push(call("error", Json::str(e.to_string())));
                }
                _ => {
                    self.wallpaper.clear();
                    if self.settings.background == "image" {
                        self.settings.set("background", "aurora");
                        self.dirty.settings = true;
                    }
                    fx.push(call("wallpaper", Json::str("")));
                }
            },
            "download_show" => {
                if let Some(d) =
                    id(0).and_then(|i| self.downloads.items().iter().find(|d| d.id == i))
                {
                    fx.push(Effect::ShowInFolder {
                        path: d.path.clone(),
                    });
                }
            }
            "download_folder" => fx.push(Effect::OpenDownloadFolder),
            "download_clear" => {
                self.downloads.clear_finished();
                self.dirty.downloads = true;
            }
            _ => return self.app_command(name, &args, now),
        }
        if redraw {
            fx.push(self.render());
        }
        fx
    }

    /// Handles a shortcut forwarded from a web page. Arguments are not accepted.
    pub fn page_command(&mut self, tab: u64, name: &str, now: u64) -> Vec<Effect> {
        if tab != self.tabs.active_id() || !PAGE_COMMANDS.contains(&name) {
            return Vec::new();
        }
        self.command(name, now)
    }

    pub fn page_event(&mut self, id: u64, event: PageEvent, now: u64) -> Vec<Effect> {
        let Some(tab) = self.tabs.get_mut(id) else {
            return Vec::new();
        };
        // Late events from a view that was just closed.
        if !tab.has_view {
            return Vec::new();
        }
        match event {
            PageEvent::LoadStarted(url) => {
                tab.loading = true;
                if url != "about:blank" && url != tab.url {
                    tab.url = url;
                    tab.title.clear();
                }
            }
            PageEvent::LoadFinished(url) => {
                tab.loading = false;
                if url != "about:blank" {
                    tab.url = url;
                    if !tab.private {
                        self.history.visit(&tab.url, &tab.title, now);
                        self.dirty.history = true;
                    }
                }
            }
            PageEvent::Title(title) => {
                if tab.title == title {
                    return Vec::new();
                }
                tab.title = title;
                if !tab.private {
                    self.history.set_title(&tab.url, &tab.title);
                    self.dirty.history = true;
                }
            }
            PageEvent::Url(url) => {
                if tab.loading || url == tab.url || url == "about:blank" || url.is_empty() {
                    return Vec::new();
                }
                tab.url = url;
                if !tab.private {
                    self.history.visit(&tab.url, &tab.title, now);
                    self.dirty.history = true;
                }
            }
        }
        self.dirty.session = true;
        vec![self.render()]
    }

    /// A page asked to open a new window; it becomes a tab with the same privacy.
    pub fn popup(&mut self, from: u64, url: &str) -> Vec<Effect> {
        let lower = url.to_ascii_lowercase();
        if !(lower.starts_with("http://") || lower.starts_with("https://")) {
            return Vec::new();
        }
        let private = self.tabs.get(from).is_some_and(|t| t.private);
        let mut fx = Vec::new();
        self.open_tab(url, private, &mut fx);
        fx.push(self.render());
        fx
    }

    /// The shell could not create the engine view.
    pub fn view_failed(&mut self, id: u64, reason: &str) -> Vec<Effect> {
        if let Some(t) = self.tabs.get_mut(id) {
            t.has_view = false;
            t.loading = false;
        }
        vec![
            Effect::Layout,
            call("error", Json::str(reason)),
            self.render(),
        ]
    }

    pub fn download_started(&mut self, url: &str, path: &str) -> Vec<Effect> {
        self.downloads.start(url, path);
        self.dirty.downloads = true;
        vec![call("downloadStarted", Json::str(path)), self.render()]
    }

    pub fn download_finished(&mut self, url: &str, path: Option<&str>, ok: bool) -> Vec<Effect> {
        self.downloads.finish(url, path, ok);
        self.dirty.downloads = true;
        vec![self.render()]
    }

    pub fn render(&self) -> Effect {
        call("render", self.state())
    }

    fn state(&self) -> Json {
        let s = Json::str;
        let active = self.tabs.active();
        let tabs = self
            .tabs
            .all()
            .iter()
            .map(|t| {
                Json::obj(vec![
                    ("id", Json::num(t.id)),
                    ("url", s(t.url.as_str())),
                    ("title", s(t.title.as_str())),
                    ("pinned", Json::Bool(t.pinned)),
                    ("private", Json::Bool(t.private)),
                    ("loading", Json::Bool(t.loading)),
                    ("zoom", Json::num(u64::from(t.zoom))),
                ])
            })
            .collect();
        let bookmarks = self
            .bookmarks
            .items()
            .iter()
            .map(|b| {
                Json::obj(vec![
                    ("id", Json::num(b.id)),
                    ("folder", s(b.folder.as_str())),
                    ("title", s(b.title.as_str())),
                    ("url", s(b.url.as_str())),
                ])
            })
            .collect();
        // Large lists are only sent to the page that shows them.
        let history = if active.url == "rustera://history" {
            self.history
                .entries()
                .iter()
                .rev()
                .take(1000)
                .map(|e| {
                    Json::obj(vec![
                        ("id", Json::num(e.id)),
                        ("time", Json::num(e.time)),
                        ("url", s(e.url.as_str())),
                        ("title", s(e.title.as_str())),
                    ])
                })
                .collect()
        } else {
            Vec::new()
        };
        let quick = self
            .quick
            .items()
            .iter()
            .map(|(title, url)| {
                Json::obj(vec![("title", s(title.as_str())), ("url", s(url.as_str()))])
            })
            .collect();
        let downloads = self
            .downloads
            .items()
            .iter()
            .rev()
            .map(|d| {
                let state = match d.state {
                    State::Running => "running",
                    State::Done => "done",
                    State::Failed => "failed",
                };
                Json::obj(vec![
                    ("id", Json::num(d.id)),
                    ("url", s(d.url.as_str())),
                    ("path", s(d.path.as_str())),
                    ("state", s(state)),
                ])
            })
            .collect();
        let modules = if active.url == "rustera://modules" {
            MODULES
                .iter()
                .map(|m| {
                    Json::obj(vec![
                        ("name", s(m.name)),
                        ("status", s(m.status.name())),
                        ("note", s(m.note)),
                    ])
                })
                .collect()
        } else {
            Vec::new()
        };
        Json::obj(vec![
            ("active", Json::num(active.id)),
            (
                "bookmarked",
                Json::Bool(self.bookmarks.find(&active.url).is_some()),
            ),
            ("restartNeeded", Json::Bool(self.restart_needed)),
            ("version", s(env!("CARGO_PKG_VERSION"))),
            ("tabs", Json::Arr(tabs)),
            ("bookmarks", Json::Arr(bookmarks)),
            ("quick", Json::Arr(quick)),
            ("history", Json::Arr(history)),
            ("downloads", Json::Arr(downloads)),
            ("modules", Json::Arr(modules)),
            ("settings", self.settings.to_json()),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Temp(PathBuf);
    impl Temp {
        fn new(name: &str) -> Self {
            let p = std::env::temp_dir().join(format!("rustera-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&p);
            Temp(p)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn cmd(c: &mut Controller, parts: &[&str]) -> Vec<Effect> {
        c.command(&parts.join(&SEP.to_string()), 1000)
    }
    fn visit(c: &mut Controller, url: &str) -> u64 {
        cmd(c, &["navigate", url]);
        let id = c.tabs.active_id();
        c.page_event(
            id,
            PageEvent::LoadFinished(c.tabs.active().url.clone()),
            1000,
        );
        id
    }

    #[test]
    fn navigation_creates_then_reuses_view() {
        let t = Temp::new("nav");
        let mut c = Controller::load(&t.0).unwrap();
        let fx = cmd(&mut c, &["navigate", "example.com"]);
        assert!(fx
            .iter()
            .any(|e| matches!(e, Effect::CreateView { url, .. } if url == "https://example.com")));
        let fx = cmd(&mut c, &["navigate", "example.org"]);
        assert!(fx.iter().any(|e| matches!(e, Effect::LoadUrl { .. })));
        assert!(!fx.iter().any(|e| matches!(e, Effect::CreateView { .. })));
        let id = c.tabs.active_id();
        assert_eq!(c.visible_view(), Some(id));
        cmd(&mut c, &["overlay", "1"]);
        assert_eq!(c.visible_view(), None);
        cmd(&mut c, &["overlay", "0"]);
        let fx = cmd(&mut c, &["home"]);
        assert!(fx.contains(&Effect::CloseView { tab: id }));
        assert_eq!(c.visible_view(), None);
    }

    #[test]
    fn data_survives_restart_and_tabs_load_lazily() {
        let t = Temp::new("persist");
        {
            let mut c = Controller::load(&t.0).unwrap();
            visit(&mut c, "a.example");
            cmd(&mut c, &["bookmark_toggle"]);
            cmd(&mut c, &["newtab"]);
            visit(&mut c, "b.example");
            cmd(&mut c, &["setting", "theme", "light"]);
            c.save().unwrap();
        }
        let mut c = Controller::load(&t.0).unwrap();
        assert_eq!(c.tabs.all().len(), 2);
        assert_eq!(c.history.entries().len(), 2);
        assert_eq!(c.bookmarks.items().len(), 1);
        assert_eq!(c.settings.theme, "light");
        let fx = cmd(&mut c, &["ready"]);
        let created = fx
            .iter()
            .filter(|e| matches!(e, Effect::CreateView { .. }))
            .count();
        assert_eq!(created, 1);
    }

    #[test]
    fn private_tabs_leave_no_trace() {
        let t = Temp::new("private");
        let mut c = Controller::load(&t.0).unwrap();
        cmd(&mut c, &["newprivate"]);
        let id = visit(&mut c, "secret.example");
        c.page_event(id, PageEvent::Title("Secret".into()), 1);
        c.page_event(id, PageEvent::Url("https://secret.example/2".into()), 1);
        c.popup(id, "https://secret.example/popup");
        assert!(c.tabs.active().private);
        c.save().unwrap();
        assert!(c.history.entries().is_empty());
        for file in std::fs::read_dir(&t.0).unwrap() {
            let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
            assert!(!text.contains("secret"));
        }
    }

    #[test]
    fn web_pages_have_limited_commands() {
        let t = Temp::new("pagecmd");
        let mut c = Controller::load(&t.0).unwrap();
        let id = visit(&mut c, "a.example");
        for bad in [
            "history_clear\u{1f}all",
            "clear_browsing_data",
            "navigate\u{1f}x.com",
            "setting",
        ] {
            assert!(c.page_command(id, bad, 1).is_empty());
        }
        assert!(c.page_command(id + 99, "newtab", 1).is_empty());
        assert!(!c.page_command(id, "newtab", 1).is_empty());
        assert_eq!(c.history.entries().len(), 1);
    }

    #[test]
    fn popups_reject_non_web_urls_and_unknown_pages_are_ignored() {
        let t = Temp::new("popup");
        let mut c = Controller::load(&t.0).unwrap();
        assert!(c.popup(1, "javascript:alert(1)").is_empty());
        assert!(c.popup(1, "file:///c:/x").is_empty());
        cmd(&mut c, &["navigate", "rustera://nope"]);
        assert_eq!(c.tabs.active().url, NEW_TAB);
        cmd(&mut c, &["page", "settings"]);
        cmd(&mut c, &["page", "settings"]);
        assert_eq!(c.tabs.all().len(), 1);
    }

    #[test]
    fn late_events_and_single_page_navigation() {
        let t = Temp::new("spa");
        let mut c = Controller::load(&t.0).unwrap();
        cmd(&mut c, &["navigate", "a.example"]);
        let id = c.tabs.active_id();
        assert!(c
            .page_event(id, PageEvent::Url("https://old.example".into()), 1)
            .is_empty());
        c.page_event(id, PageEvent::LoadFinished("https://a.example/".into()), 1);
        c.page_event(id, PageEvent::Url("https://a.example/next".into()), 2);
        assert_eq!(c.history.entries().len(), 2);
        cmd(&mut c, &["home"]);
        assert!(c
            .page_event(id, PageEvent::LoadFinished("https://a.example/".into()), 3)
            .is_empty());
        assert_eq!(c.tabs.active().url, NEW_TAB);
    }

    #[test]
    fn tab_numbers_close_others_and_calculator() {
        let dir = std::env::temp_dir().join(format!("rustera-tabs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut c = Controller::load(&dir).unwrap();
        let first = c.tabs.active_id();
        cmd(&mut c, &["newtab"]);
        cmd(&mut c, &["newtab"]);
        let last = c.tabs.active_id();
        c.page_command(last, "tab_1", 0);
        assert_eq!(c.tabs.active_id(), first);
        c.page_command(first, "tab_9", 0);
        assert_eq!(c.tabs.active_id(), last);
        cmd(&mut c, &["tab_7"]);
        assert_eq!(c.tabs.active_id(), last);
        cmd(&mut c, &["pin", &first.to_string()]);
        cmd(&mut c, &["newtab"]);
        cmd(&mut c, &["close_others", &last.to_string()]);
        let left: Vec<u64> = c.tabs.all().iter().map(|t| t.id).collect();
        assert_eq!(left, [first, last]);
        assert!(c.suggestions("2+2").dump().contains("calc"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn quick_buttons_persist_and_wallpaper_can_be_removed() {
        let t = Temp::new("quick");
        let mut c = Controller::load(&t.0).unwrap();
        let fx = cmd(&mut c, &["quick_save", "", "Сайт", "example.com"]);
        assert!(format!("{fx:?}").contains("quickSaved"));
        let fx = cmd(&mut c, &["quick_save", "", "x", "not a site"]);
        assert!(!format!("{fx:?}").contains("quickSaved"));
        cmd(&mut c, &["wallpaper", "data:image/png;base64,AAAA"]);
        c.save().unwrap();
        let mut c = Controller::load(&t.0).unwrap();
        assert_eq!(c.quick.items().len(), 1);
        assert_eq!(c.settings.background, "image");
        cmd(&mut c, &["wallpaper_remove"]);
        assert_eq!(c.settings.background, "aurora");
        assert!(c.wallpaper.is_empty() && !t.0.join("wallpaper.txt").exists());
        cmd(&mut c, &["quick_remove", "0"]);
        assert!(c.quick.items().is_empty());
    }

    #[test]
    fn closing_zoom_clearing_and_wallpaper() {
        let t = Temp::new("misc");
        let mut c = Controller::load(&t.0).unwrap();
        let id = visit(&mut c, "a.example");
        let fx = cmd(&mut c, &["zoom_in"]);
        assert!(fx.contains(&Effect::Zoom {
            tab: id,
            factor: 1.1
        }));
        cmd(&mut c, &["history_clear", "bogus"]);
        assert_eq!(c.history.entries().len(), 1);
        cmd(&mut c, &["history_clear", "hour"]);
        assert!(c.history.entries().is_empty());
        let fx = cmd(&mut c, &["close", &id.to_string()]);
        assert!(fx.contains(&Effect::CloseView { tab: id }));
        cmd(&mut c, &["wallpaper", "data:text/html;base64,AAAA"]);
        assert_eq!(c.settings.background, "aurora");
        cmd(&mut c, &["wallpaper", "data:image/png;base64,AAAA"]);
        assert_eq!(c.settings.background, "image");
        c.command("", 1);
        c.command("close\u{1f}not-a-number\u{1f}\u{1f}", 1);
    }
}
