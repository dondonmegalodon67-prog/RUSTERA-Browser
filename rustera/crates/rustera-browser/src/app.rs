//! Window, engine views and the event loop.
use std::borrow::Cow;
use std::collections::hash_map::RandomState;
use std::collections::HashMap;
use std::error::Error;
use std::hash::{BuildHasher, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rustera_core::json::Json;
use rustera_core::process::{self, JobResult};
use rustera_core::serial;
use rustera_core::{downloads, now, Controller, Effect, PageEvent};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop, EventLoopBuilder, EventLoopProxy};
use tao::window::{Fullscreen, Window, WindowBuilder};
use wry::dpi::{PhysicalPosition, PhysicalSize};
use wry::http::header::CONTENT_TYPE;
use wry::http::{HeaderValue, Request, Response, StatusCode};
use wry::{
    NewWindowResponse, PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder,
    WebViewBuilderExtWindows,
};

use crate::{ui, win};

/// Engine callbacks only post events: creating or destroying views from inside a
/// callback can deadlock WebView2.
enum AppEvent {
    Ui(String),
    PageShortcut(u64, String),
    Page(u64, PageEvent),
    Popup(u64, String),
    DownloadStarted(String, String),
    DownloadFinished(String, Option<String>, bool),
    JobDone(JobResult),
    SerialData(String),
}

struct Paths {
    profile: PathBuf,
}

/// `portable.flag` next to the executable keeps all data in that folder.
/// `--profile NAME` selects a separate profile.
fn paths() -> Result<Paths, Box<dyn Error>> {
    let exe = std::env::current_exe()?;
    let exe_dir = exe.parent().ok_or("no executable folder")?;
    let root = if exe_dir.join("portable.flag").exists() {
        exe_dir.join("data")
    } else {
        PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is not set")?)
            .join("RUSTERA Browser")
    };
    let args: Vec<String> = std::env::args().collect();
    let name = args
        .iter()
        .position(|a| a == "--profile")
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
        .unwrap_or("default");
    let valid = !name.is_empty()
        && name.len() <= 40
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '-' || c == '_');
    if !valid {
        return Err("profile name may contain only letters, digits, - and _".into());
    }
    // The prefix avoids reserved Windows names such as CON.
    Ok(Paths {
        profile: root.join("profiles").join(format!("p-{name}")),
    })
}

fn random_token() -> String {
    // RandomState is seeded from the operating system random generator.
    (0..2)
        .map(|_| format!("{:016x}", RandomState::new().build_hasher().finish()))
        .collect()
}

fn download_dir(setting: &str) -> PathBuf {
    if !setting.is_empty() {
        return PathBuf::from(setting);
    }
    std::env::var_os("USERPROFILE")
        .map(|p| PathBuf::from(p).join("Downloads"))
        .unwrap_or_else(std::env::temp_dir)
}

struct Shell {
    // Field order is drop order: views go before their context and window.
    views: HashMap<u64, WebView>,
    ui: WebView,
    context: WebContext,
    window: Window,
    controller: Controller,
    proxy: EventLoopProxy<AppEvent>,
    browser_args: String,
    token: String,
    downloads: Arc<Mutex<PathBuf>>,
    serial: Option<serial::Session>,
}

impl Shell {
    fn create_view(&mut self, tab: u64, url: &str, private: bool) -> wry::Result<()> {
        let page = self.proxy.clone();
        let title = self.proxy.clone();
        let popup = self.proxy.clone();
        let started = self.proxy.clone();
        let finished = self.proxy.clone();
        let shortcut = self.proxy.clone();
        let token = self.token.clone();
        let target = self.downloads.clone();
        let mut reserved: Vec<PathBuf> = Vec::new();

        let view = WebViewBuilder::new_with_web_context(&mut self.context)
            .with_url(url)
            .with_visible(false)
            .with_incognito(private)
            .with_devtools(true)
            .with_additional_browser_args(self.browser_args.clone())
            .with_initialization_script(ui::shortcut_script(&self.token))
            .with_ipc_handler(move |request: Request<String>| {
                // Web content is untrusted: require the token; the controller
                // additionally allows only a fixed list of commands.
                if let Some(command) = request
                    .body()
                    .strip_prefix(token.as_str())
                    .and_then(|r| r.strip_prefix(':'))
                {
                    let _ = shortcut.send_event(AppEvent::PageShortcut(tab, command.to_string()));
                }
            })
            .with_on_page_load_handler(move |event, url| {
                let event = match event {
                    PageLoadEvent::Started => PageEvent::LoadStarted(url),
                    PageLoadEvent::Finished => PageEvent::LoadFinished(url),
                };
                let _ = page.send_event(AppEvent::Page(tab, event));
            })
            .with_document_title_changed_handler(move |text| {
                let _ = title.send_event(AppEvent::Page(tab, PageEvent::Title(text)));
            })
            .with_new_window_req_handler(move |url, features| {
                // Sized popups (sign-in windows) need their opener, so the engine
                // shows them itself. Ordinary links become tabs.
                let web = url.starts_with("https://") || url.starts_with("http://");
                if features.size.is_some() && web {
                    NewWindowResponse::Allow
                } else {
                    let _ = popup.send_event(AppEvent::Popup(tab, url));
                    NewWindowResponse::Deny
                }
            })
            .with_download_started_handler(move |url, path| {
                let Ok(dir) = target.lock().map(|d| d.clone()) else {
                    return false;
                };
                if std::fs::create_dir_all(&dir).is_err() {
                    return false;
                }
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let chosen = downloads::unique_path(&dir, &name, |p| {
                    p.exists() || reserved.iter().any(|r| r.as_path() == p)
                });
                reserved.push(chosen.clone());
                *path = chosen;
                let _ = started.send_event(AppEvent::DownloadStarted(
                    url,
                    path.to_string_lossy().into_owned(),
                ));
                true
            })
            .with_download_completed_handler(move |url, path, success| {
                let path = path.map(|p| p.to_string_lossy().into_owned());
                let _ = finished.send_event(AppEvent::DownloadFinished(url, path, success));
            })
            .build_as_child(&self.window)?;
        self.views.insert(tab, view);
        Ok(())
    }

    fn layout(&mut self) {
        let size = self.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return; // minimized
        }
        let rect = |y: u32, height: u32| Rect {
            position: PhysicalPosition::new(0i32, y as i32).into(),
            size: PhysicalSize::new(size.width, height).into(),
        };
        let chrome = (f64::from(self.controller.chrome_height()) * self.window.scale_factor())
            .round() as u32;
        let chrome = chrome.min(size.height);
        let visible = self.controller.visible_view();
        for (id, view) in &self.views {
            if Some(*id) == visible {
                let _ = view.set_bounds(rect(chrome, size.height - chrome));
                let _ = view.set_visible(true);
            } else {
                let _ = view.set_visible(false);
            }
        }
        // Without a visible page the interface fills the window.
        let shown = visible.is_some_and(|id| self.views.contains_key(&id));
        let _ = self
            .ui
            .set_bounds(rect(0, if shown { chrome } else { size.height }));
    }

    fn report(&self, message: &str) {
        let js = format!(
            "window.rustera&&window.rustera.error({})",
            rustera_core::json::Json::str(message).dump()
        );
        let _ = self.ui.evaluate_script(&js);
    }

    fn apply(&mut self, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::Run(job) => {
                    // External tools never block the window.
                    let proxy = self.proxy.clone();
                    std::thread::spawn(move || {
                        let _ = proxy.send_event(AppEvent::JobDone(process::run(&job)));
                    });
                }
                Effect::Eval { tab, js } => {
                    if let Some(v) = self.views.get(&tab) {
                        let _ = v.evaluate_script(&js);
                    }
                }
                Effect::Console { program, args } => {
                    // `cmd /k` keeps the window open so messages stay readable.
                    // The controller allows no shell characters in these values.
                    let mut line = vec!["cmd.exe".to_string(), "/d".into(), "/k".into()];
                    line.push(program.into());
                    line.extend(args);
                    self.start(&line);
                }
                Effect::Launch { program, args } => {
                    let mut line = vec![program.to_string()];
                    line.extend(args.iter().map(|a| a.to_string()));
                    self.start(&line);
                }
                Effect::SerialOpen(job) => {
                    self.serial = None; // releases the previous port first
                    let proxy = self.proxy.clone();
                    let opened = serial::Session::open(&job, move |text| {
                        let _ = proxy.send_event(AppEvent::SerialData(text));
                    });
                    match opened {
                        Ok(session) => self.serial = Some(session),
                        Err(e) => self.report(&e.to_string()),
                    }
                }
                Effect::SerialSend(text) => match self.serial.as_mut().map(|s| s.send(&text)) {
                    Some(Ok(())) => {}
                    Some(Err(e)) => self.report(&e.to_string()),
                    None => self.report("closed"),
                },
                Effect::SerialClose => self.serial = None,
                Effect::CreateView { tab, url, private } => {
                    if let Err(e) = self.create_view(tab, &url, private) {
                        let more = self.controller.view_failed(tab, &e.to_string());
                        self.apply(more);
                    }
                }
                Effect::LoadUrl { tab, url } => {
                    if let Some(v) = self.views.get(&tab) {
                        if let Err(e) = v.load_url(&url) {
                            self.report(&e.to_string());
                        }
                    }
                }
                Effect::CloseView { tab } => {
                    self.views.remove(&tab);
                }
                Effect::Script { tab, js } => {
                    if let Some(v) = self.views.get(&tab) {
                        let _ = v.evaluate_script(js);
                    }
                }
                Effect::Zoom { tab, factor } => {
                    if let Some(v) = self.views.get(&tab) {
                        let _ = v.zoom(factor);
                    }
                }
                Effect::Print { tab } => {
                    if let Some(Err(e)) = self.views.get(&tab).map(|v| v.print()) {
                        self.report(&e.to_string());
                    }
                }
                Effect::DevTools { tab } => {
                    if let Some(v) = self.views.get(&tab) {
                        v.open_devtools();
                    }
                }
                Effect::FocusView { tab } => {
                    if let Some(v) = self.views.get(&tab) {
                        let _ = v.focus();
                    }
                }
                Effect::Layout => {
                    if let Ok(mut dir) = self.downloads.lock() {
                        *dir = download_dir(&self.controller.settings.download_dir);
                    }
                    self.layout();
                }
                Effect::Ui(js) => {
                    // Typing in the address bar needs keyboard focus on the interface.
                    // Match the start only: page titles also appear inside scripts.
                    let wants_keys = ["focusAddress(", "palette("]
                        .iter()
                        .any(|f| js.starts_with(&format!("window.rustera&&window.rustera.{f}")));
                    if wants_keys {
                        let _ = self.ui.focus();
                    }
                    let _ = self.ui.evaluate_script(&js);
                }
                Effect::ToggleFullscreen => {
                    let next = match self.window.fullscreen() {
                        Some(_) => None,
                        None => Some(Fullscreen::Borderless(None)),
                    };
                    self.window.set_fullscreen(next);
                }
                Effect::ClearBrowsingData => match self.ui.clear_all_browsing_data() {
                    Ok(()) => {
                        let _ = self
                            .ui
                            .evaluate_script("window.rustera&&window.rustera.cleared()");
                    }
                    Err(e) => self.report(&e.to_string()),
                },
                Effect::ExportFile { name, content } => {
                    let dir = download_dir(&self.controller.settings.download_dir);
                    let path = downloads::unique_path(&dir, name, |p| p.exists());
                    let result =
                        std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&path, content));
                    match result {
                        Ok(()) => show_in_folder(&path),
                        Err(e) => self.report(&e.to_string()),
                    }
                }
                Effect::ShowInFolder { path } => show_in_folder(Path::new(&path)),
                Effect::OpenDownloadFolder => {
                    let dir = download_dir(&self.controller.settings.download_dir);
                    let _ = std::fs::create_dir_all(&dir);
                    if let Err(e) = Command::new("explorer.exe").arg(&dir).spawn() {
                        self.report(&e.to_string());
                    }
                }
            }
        }
    }

    fn handle(&mut self, event: AppEvent) {
        let effects = match event {
            AppEvent::Ui(message) => self.controller.command(&message, now()),
            AppEvent::PageShortcut(tab, name) => self.controller.page_command(tab, &name, now()),
            AppEvent::Page(tab, event) => self.controller.page_event(tab, event, now()),
            AppEvent::Popup(tab, url) => self.controller.popup(tab, &url),
            AppEvent::DownloadStarted(url, path) => self.controller.download_started(&url, &path),
            AppEvent::DownloadFinished(url, path, ok) => {
                self.controller.download_finished(&url, path.as_deref(), ok)
            }
            AppEvent::JobDone(result) => self.controller.job_done(result),
            AppEvent::SerialData(text) => vec![Effect::Ui(format!(
                "window.rustera&&window.rustera.data(\"serial\",{})",
                Json::str(text).dump()
            ))],
        };
        self.apply(effects);
    }

    /// Single page applications change the address without loading a page.
    fn poll_url(&mut self) {
        let id = self.controller.tabs.active_id();
        if let Some(Ok(url)) = self.views.get(&id).map(|v| v.url()) {
            self.handle(AppEvent::Page(id, PageEvent::Url(url)));
        }
    }

    /// Starts a program through the Windows shell, which handles elevation
    /// prompts and gives console programs their own window.
    fn start(&self, line: &[String]) {
        let mut command = Command::new("cmd.exe");
        command.args(["/d", "/c", "start", ""]).args(line);
        process::hide_window(&mut command);
        if let Err(e) = command.spawn() {
            self.report(&e.to_string());
        }
    }

    fn save(&mut self) {
        if let Err(e) = self.controller.save() {
            self.report(&e.to_string());
        }
    }
}

fn show_in_folder(path: &Path) {
    use std::os::windows::process::CommandExt;
    // Explorer parses its own command line. Windows paths cannot contain quotes.
    // Files are only selected, never opened or executed.
    let _ = Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{}\"", path.display()))
        .spawn();
}

/// The only document the interface protocol serves.
fn ui_response(path: &str) -> Response<Cow<'static, [u8]>> {
    let found = path == "/";
    let body: Cow<'static, [u8]> = if found {
        Cow::Owned(ui::html().into_bytes())
    } else {
        Cow::Borrowed(b"")
    };
    let mut response = Response::new(body);
    *response.status_mut() = if found {
        StatusCode::OK
    } else {
        StatusCode::NOT_FOUND
    };
    response.headers_mut().insert(
        CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    response
}

pub fn run() -> Result<(), Box<dyn Error>> {
    let paths = paths()?;
    std::fs::create_dir_all(&paths.profile)?;
    let lock = win::lock_profile(&paths.profile).map_err(|e| {
        format!("Профиль уже открыт или недоступен / profile is in use or unavailable: {e}")
    })?;
    let mut controller = Controller::load(&paths.profile)?;
    controller.set_protector(Box::new(win::Dpapi));
    // Request bodies left behind if the program closed during a request.
    for name in ["ai-request.json", "api-request.body", "ha-request.json"] {
        let _ = std::fs::remove_file(paths.profile.join(name));
    }

    // All views share one engine environment, so they must use identical arguments.
    // These replace the wry defaults.
    let blocklist = rustera_core::store::read_optional(&paths.profile.join("blocklist.txt"))?;
    let browser_args = rustera_core::engine_arguments(&controller.settings, &blocklist);

    let event_loop: EventLoop<AppEvent> = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_title("RUSTERA Browser")
        .with_inner_size(LogicalSize::new(1280.0, 800.0))
        .with_min_inner_size(LogicalSize::new(640.0, 420.0))
        .build(&event_loop)?;
    let mut context = WebContext::new(Some(paths.profile.join("engine")));
    let proxy = event_loop.create_proxy();

    let ui_proxy = proxy.clone();
    let size = window.inner_size();
    let ui = WebViewBuilder::new_with_web_context(&mut context)
        .with_custom_protocol("rustera".into(), |_, request| {
            ui_response(request.uri().path())
        })
        .with_url("rustera://localhost/")
        .with_bounds(Rect {
            position: PhysicalPosition::new(0i32, 0i32).into(),
            size: PhysicalSize::new(size.width, size.height).into(),
        })
        .with_devtools(false)
        .with_additional_browser_args(browser_args.clone())
        .with_browser_accelerator_keys(false)
        .with_default_context_menus(false)
        // The privileged view must never show web content.
        .with_navigation_handler(|url| {
            // WebView2 reports custom protocols through an http workaround.
            url.starts_with("rustera://localhost/") || url.starts_with("http://rustera.localhost/")
        })
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_ipc_handler(move |request: Request<String>| {
            let _ = ui_proxy.send_event(AppEvent::Ui(request.body().clone()));
        })
        .build_as_child(&window)?;

    let downloads = Arc::new(Mutex::new(download_dir(&controller.settings.download_dir)));
    let mut shell = Shell {
        views: HashMap::new(),
        ui,
        context,
        window,
        controller,
        proxy,
        browser_args,
        token: random_token(),
        downloads,
        serial: None,
    };

    let tick = Duration::from_millis(500);
    let mut next_tick = Instant::now() + tick;
    let mut ticks = 0u32;
    event_loop.run(move |event, _, control_flow| {
        let _keep_locked = &lock;
        match event {
            Event::UserEvent(event) => shell.handle(event),
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            } => shell.layout(),
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                shell.serial = None;
                shell.save();
                *control_flow = ControlFlow::Exit;
                return;
            }
            _ => {}
        }
        if Instant::now() >= next_tick {
            next_tick = Instant::now() + tick;
            ticks = ticks.wrapping_add(1);
            shell.poll_url();
            let effects = shell.controller.tick(now());
            shell.apply(effects);
            // Saving every few seconds lets tabs survive a crash.
            if ticks.is_multiple_of(6) {
                shell.save();
            }
        }
        *control_flow = ControlFlow::WaitUntil(next_tick);
    })
}
