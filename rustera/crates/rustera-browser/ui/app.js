"use strict";
(() => {
const SEP = "\u001f";
// The separator is removed from values so they cannot add arguments.
const send = (...parts) => window.ipc.postMessage(parts.map((p) => String(p).replaceAll(SEP, "")).join(SEP));
const journal = [];
const $ = (id) => document.getElementById(id);

const TEXT = {
  ru: {
    closeOthers: "Закрыть остальные вкладки", addSite: "Добавить", editSite: "Изменить кнопку", siteAddress: "Адрес, например youtube.com", cancel: "Отмена",
    upload: "Загрузить свою", removeImage: "Удалить свою картинку", badImage: "Не удалось открыть картинку (подходят JPEG, PNG, WebP, GIF, BMP до 40 МБ)", copied: "Результат скопирован",
    hints: "yt котики — поиск на YouTube (ещё g, ya, ddg, gh, w, crate, map) · 2+2*3 в адресной строке — калькулятор · Ctrl+1…9 — вкладки",
    newTab: "Новая вкладка", privateTab: "Приватная вкладка", history: "История", bookmarks: "Закладки",
    downloads: "Загрузки", settings: "Настройки", tools: "Инструменты", passwords: "Пароли", ai: "ИИ-помощник", fillPassword: "Заполнить пароль", proxy: "Прокси (нужен перезапуск)", modules: "Модули", back: "Назад", forward: "Вперёд",
    reload: "Обновить", stop: "Остановить", home: "Домой", bookmark: "Закладка (Ctrl+D)", menu: "Меню",
    address: "Введите адрес или запрос", secure: "HTTPS", insecure: "Не защищено", close: "Закрыть вкладку",
    reopen: "Вернуть закрытую вкладку", pin: "Закрепить или открепить", duplicate: "Дублировать",
    zoomIn: "Увеличить", zoomOut: "Уменьшить", zoomReset: "Масштаб 100%", print: "Печать",
    devtools: "Инструменты разработчика (F12)", fullscreen: "Во весь экран", command: "Введите команду",
    search: "Поиск", empty: "Пока пусто", remove: "Удалить", save: "Сохранить", folder: "Папка",
    name: "Название", import: "Импорт из HTML", export: "Экспорт в HTML", imported: "Добавлено закладок: ",
    clearHour: "Очистить за час", clearDay: "За сутки", clearWeek: "За неделю", clearAll: "Всю историю",
    confirm: "Нажмите ещё раз для подтверждения", showFile: "Показать в папке", openFolder: "Открыть папку загрузок",
    clearList: "Очистить список", running: "Загружается…", done: "Готово", failed: "Не завершено",
    started: "Загрузка: ", theme: "Тема", dark: "Тёмная", light: "Светлая", system: "Как в системе",
    language: "Язык", accent: "Акцентный цвет", background: "Фон главного экрана", image: "Своя картинка",
    engine: "Поисковая система", compact: "Компактный режим",
    bar: "Панель закладок", restore: "Восстанавливать вкладки", adblock: "Блокировать рекламные и следящие домены",
    restart: "Перезапустите браузер, чтобы изменить блокировку.", downloadDir: "Папка загрузок (полный путь)",
    clearData: "Удалить cookies, кэш и данные сайтов", cleared: "Данные сайтов удалены",
    telemetry: "RUSTERA не собирает телеметрию.", privateNote: "Приватная вкладка: история не сохраняется. Это не делает вас анонимным в сети.",
    failedAction: "Ошибка: ", tooBig: "Картинка не подошла",
  },
  en: {
    closeOthers: "Close other tabs", addSite: "Add", editSite: "Edit button", siteAddress: "Address, e.g. youtube.com", cancel: "Cancel",
    upload: "Upload your own", removeImage: "Remove own picture", badImage: "Cannot open the picture (JPEG, PNG, WebP, GIF, BMP up to 40 MB)", copied: "Result copied",
    hints: "yt cats searches YouTube (also g, ya, ddg, gh, w, crate, map) · 2+2*3 in the address bar calculates · Ctrl+1…9 switches tabs",
    newTab: "New tab", privateTab: "Private tab", history: "History", bookmarks: "Bookmarks",
    downloads: "Downloads", settings: "Settings", tools: "Tools", passwords: "Passwords", ai: "AI assistant", fillPassword: "Fill password", proxy: "Proxy (restart required)", modules: "Modules", back: "Back", forward: "Forward",
    reload: "Reload", stop: "Stop", home: "Home", bookmark: "Bookmark (Ctrl+D)", menu: "Menu",
    address: "Enter an address or search", secure: "HTTPS", insecure: "Not secure", close: "Close tab",
    reopen: "Reopen closed tab", pin: "Pin or unpin", duplicate: "Duplicate",
    zoomIn: "Zoom in", zoomOut: "Zoom out", zoomReset: "Zoom 100%", print: "Print",
    devtools: "Developer tools (F12)", fullscreen: "Full screen", command: "Type a command",
    search: "Search", empty: "Nothing here yet", remove: "Remove", save: "Save", folder: "Folder",
    name: "Title", import: "Import HTML", export: "Export HTML", imported: "Bookmarks added: ",
    clearHour: "Clear last hour", clearDay: "Last day", clearWeek: "Last week", clearAll: "All history",
    confirm: "Click again to confirm", showFile: "Show in folder", openFolder: "Open downloads folder",
    clearList: "Clear list", running: "Downloading…", done: "Done", failed: "Not completed",
    started: "Downloading: ", theme: "Theme", dark: "Dark", light: "Light", system: "System",
    language: "Language", accent: "Accent color", background: "Start page background", image: "Own image",
    engine: "Search engine", compact: "Compact mode",
    bar: "Bookmarks bar", restore: "Restore tabs", adblock: "Block advertising and tracking domains",
    restart: "Restart the browser to change blocking.", downloadDir: "Download folder (full path)",
    clearData: "Delete cookies, cache and site data", cleared: "Site data deleted",
    telemetry: "RUSTERA collects no telemetry.", privateNote: "Private tab: history is not saved. This does not make you anonymous online.",
    failedAction: "Error: ", tooBig: "The picture was not accepted",
  },
};

let state = null, wallpaper = "", shownActive = null, pageKey = "", chromeKey = "";
let quickForm = null, overlay = false, suggestItems = [], suggestAt = -1, paletteAt = 0, editing = null, filter = "";
const t = (key) => TEXT[state ? state.settings.language : "ru"][key] || key;
const activeTab = () => state.tabs.find((x) => x.id === state.active);
const pageName = (url) => url.startsWith("rustera://") ? url.slice(10) : null;
const tabTitle = (tab) => {
  const page = pageName(tab.url);
  if (page === "newtab") return t(tab.private ? "privateTab" : "newTab");
  if (page && window.tools?.pages[page]) return window.tools.pages[page].title();
  return page ? t(page) : tab.title || tab.url;
};

// Data from web pages only ever reaches the document through text nodes.
function el(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  Object.assign(node, props);
  node.append(...children.filter((c) => c !== null && c !== undefined));
  return node;
}
const letter = (title) => el("span", { className: "letter", textContent: (Array.from(title.replace(/^https?:\/\/(www\.)?/, ""))[0] || "•").toUpperCase() });
const button = (text, onclick, props = {}) => el("button", { textContent: text, onclick, ...props });

function toast(text) {
  journal.push({ text, time: new Date().toLocaleTimeString() });
  if (journal.length > 100) journal.shift();
  const box = $("toast");
  box.textContent = text;
  box.hidden = false;
  clearTimeout(toast.timer);
  toast.timer = setTimeout(() => { box.hidden = true; }, 4000);
}

// Anything drawn over the web page requires hiding the engine view.
function setOverlay() {
  const next = !$("menu").hidden || !$("palette").hidden || !$("suggestions").hidden;
  if (next !== overlay) { overlay = next; send("overlay", next ? "1" : "0"); }
}
function closePopups() {
  $("menu").hidden = $("palette").hidden = $("suggestions").hidden = true;
  suggestAt = -1;
  setOverlay();
}

function renderTabs() {
  const strip = $("tabs");
  strip.replaceChildren(...state.tabs.map((tab, index) => {
    const title = tabTitle(tab);
    const node = el("div", {
      className: "tab" + (tab.id === state.active ? " active" : "") + (tab.pinned ? " pinned" : "") + (tab.private ? " private" : ""),
      title, draggable: true, tabIndex: 0, role: "tab",
    },
      tab.loading ? el("span", { className: "spin" }) : letter(title),
      tab.pinned ? null : el("span", { className: "label", textContent: title }),
      tab.pinned ? null : button("×", (e) => { e.stopPropagation(); send("close", tab.id); }, { title: t("close") }));
    // Activate on release so that dragging is not interrupted by a redraw.
    node.onclick = () => { closePopups(); send("activate", tab.id); };
    node.onkeydown = (e) => { if (e.key === "Enter") node.onclick(); };
    node.onauxclick = (e) => { if (e.button === 1) send("close", tab.id); };
    node.oncontextmenu = (e) => {
      e.preventDefault();
      showMenu([["pin", () => send("pin", tab.id)], ["duplicate", () => send("duplicate", tab.id)], ["close", () => send("close", tab.id)], ["closeOthers", () => send("close_others", tab.id)]]);
    };
    node.ondragstart = (e) => e.dataTransfer.setData("text/x-tab", String(tab.id));
    node.ondragover = (e) => e.preventDefault();
    node.ondrop = (e) => {
      e.preventDefault();
      const id = e.dataTransfer.getData("text/x-tab");
      if (id) send("move", id, index);
    };
    return node;
  }), button("+", () => send("newtab"), { id: "newTab", title: t("newTab") + " (Ctrl+T)" }));
}

function renderToolbar() {
  const tab = activeTab(), address = $("address"), internal = pageName(tab.url) !== null;
  // Never overwrite what the user is typing unless they switched tabs.
  if (shownActive !== tab.id || document.activeElement !== address) address.value = tab.url === "rustera://newtab" ? "" : tab.url;
  shownActive = tab.id;
  address.placeholder = t("address");
  const security = $("security");
  security.className = tab.url.startsWith("http://") ? "insecure" : "";
  security.textContent = tab.url.startsWith("https://") ? "🔒 " + t("secure") : tab.url.startsWith("http://") ? "⚠ " + t("insecure") : "⌕";
  $("zoom").textContent = tab.zoom !== 100 ? tab.zoom + "%" : "";
  $("star").textContent = state.bookmarked ? "★" : "☆";
  $("star").className = state.bookmarked ? "on" : "";
  $("star").hidden = internal;
  $("reload").textContent = tab.loading ? "✕" : "⟳";
  $("reload").title = t(tab.loading ? "stop" : "reload");
  for (const node of document.querySelectorAll("[data-title]")) if (node.id !== "reload") node.title = t(node.dataset.title);
  const bar = $("bar");
  bar.hidden = state.settings.bookmarks_bar !== "1" || state.bookmarks.length === 0;
  bar.replaceChildren(...state.bookmarks.slice(0, 30).map((b) =>
    el("button", { title: (b.folder ? b.folder + " / " : "") + b.url, onclick: () => send("navigate", b.url) }, letter(b.title), el("span", { textContent: b.title }))));
}

function reportHeight() {
  const height = Math.ceil($("chrome").getBoundingClientRect().height);
  if (String(height) !== chromeKey) { chromeKey = String(height); send("chrome_height", height); }
}

const row = (title, sub, onOpen, ...actions) => el("div", { className: "row" },
  letter(title),
  el("div", { className: "grow" + (onOpen ? " link" : ""), onclick: onOpen },
    el("div", { textContent: title }), el("div", {}, el("small", { textContent: sub }))),
  ...actions);

function sheet(title, ...children) {
  return el("div", { className: "sheet" }, el("h1", { textContent: title }), ...children);
}

function twice(label, action) {
  let armed = false;
  return button(label, (e) => {
    if (armed) return action();
    armed = true;
    e.target.textContent = t("confirm");
    setTimeout(() => { armed = false; e.target.textContent = label; }, 3000);
  });
}

function startPage(tab) {
  const root = el("div", { className: "start" });
  if (tab.private) root.classList.add("private");
  else window.home.paint(root, state.settings.background, wallpaper);
  const hello = el("div", { className: "hello", id: "hello" });
  const clock = el("div", { className: "clock", id: "clock" });
  const search = el("input", { type: "search", placeholder: t("address") });
  search.onkeydown = (e) => { if (e.key === "Enter" && search.value.trim()) send("navigate", search.value); };
  root.append(clock, hello, search, quickTiles());
  // Native append would print "null", so optional parts are added only when needed.
  if (quickForm) root.append(quickEditor());
  if (tab.private) root.append(el("p", { textContent: t("privateNote") }));
  else root.append(el("p", { className: "hints", textContent: t("hints") }));
  return root;
}

function editQuick(index) {
  const item = state.quick[index];
  quickForm = { index: item ? index : "", title: item?.title || "", url: item?.url || "" };
  renderPage(true);
  $("quickUrl")?.focus();
}
const closeQuick = () => { quickForm = null; renderPage(true); };

// A stable colour for every site, without requesting its icon.
const hue = (text) => Array.from(text).reduce((sum, c) => (sum * 31 + c.codePointAt(0)) % 360, 7);

function quickTiles() {
  const tiles = state.quick.map((q, i) => {
    const icon = letter(q.title);
    icon.style.background = `hsl(${hue(q.url)} 60% 45%)`;
    const open = el("button", { className: "tile", title: q.url, onclick: () => send("navigate", q.url) }, icon, el("span", { textContent: q.title }));
    open.onauxclick = (e) => { if (e.button === 1) send("open", q.url); };
    const box = el("div", { className: "quick", draggable: true }, open,
      button("✎", () => editQuick(i), { className: "pen", title: t("editSite") }));
    box.oncontextmenu = (e) => { e.preventDefault(); editQuick(i); };
    box.ondragstart = (e) => e.dataTransfer.setData("text/x-quick", String(i));
    box.ondragover = (e) => e.preventDefault();
    box.ondrop = (e) => {
      e.preventDefault();
      const from = e.dataTransfer.getData("text/x-quick");
      if (from) send("quick_move", from, i);
    };
    return box;
  });
  if (state.quick.length < 24) {
    tiles.push(el("button", { className: "tile add", id: "addSite", onclick: () => editQuick(-1) },
      el("span", { className: "plus", textContent: "+" }), el("span", { textContent: t("addSite") })));
  }
  return el("div", { className: "tiles" }, ...tiles);
}

function quickEditor() {
  const form = quickForm;
  const field = (key, id, placeholder) => {
    const node = el("input", { type: "text", id, placeholder, value: form[key], spellcheck: false });
    node.oninput = () => { form[key] = node.value; };
    node.onkeydown = (e) => {
      if (e.key === "Enter") save();
      if (e.key === "Escape") closeQuick();
    };
    return node;
  };
  const save = () => send("quick_save", form.index, form.title, form.url);
  return el("div", { className: "quickform" },
    field("url", "quickUrl", t("siteAddress")), field("title", "quickTitle", t("name")),
    el("div", { className: "actions" }, button(t("save"), save, { className: "primary" }), button(t("cancel"), closeQuick),
      form.index === "" ? null : button(t("remove"), () => send("quick_remove", form.index))));
}

function backgroundGallery() {
  const s = state.settings;
  const card = (label, swatch, onclick, chosen) => el("button", { className: chosen ? "chosen" : "", onclick, type: "button" },
    swatch, el("small", { textContent: label }));
  const cards = window.home.ids.filter((id) => id !== "image" || wallpaper).map((id) => {
    const swatch = el("span", { className: "thumb" });
    if (id === "daily") swatch.textContent = "↻";
    else window.home.paint(swatch, id, wallpaper);
    return card(window.home.name(id, s.language), swatch, () => send("setting", "background", id), s.background === id);
  });
  const picture = el("input", { type: "file", id: "ownPicture", accept: "image/*", hidden: true });
  picture.onchange = async () => {
    const file = picture.files[0];
    picture.value = "";
    if (!file) return;
    try { send("wallpaper", await window.home.prepare(file)); } catch { toast(t("badImage")); }
  };
  cards.push(card("＋ " + t("upload"), el("span", { className: "thumb", textContent: "🖼" }), () => picture.click(), false));
  return el("section", {}, el("h2", { textContent: t("background") }), el("div", { className: "swatches" }, ...cards), picture,
    wallpaper ? el("div", { className: "actions" }, twice(t("removeImage"), () => send("wallpaper_remove"))) : null);
}

function tick() {
  const clock = $("clock");
  if (!clock) return;
  const now = new Date(), lang = state.settings.language;
  clock.textContent = now.toLocaleTimeString(lang, { hour: "2-digit", minute: "2-digit" });
  $("hello").textContent = window.home.greeting(lang, now.getHours()) + " · " + now.toLocaleDateString(lang, { weekday: "long", day: "numeric", month: "long" });
}

function historyPage() {
  const list = el("div");
  const draw = () => {
    const words = filter.toLowerCase().split(/\s+/).filter(Boolean);
    const found = state.history.filter((h) => words.every((w) => (h.title + " " + h.url).toLowerCase().includes(w)));
    list.replaceChildren(...found.slice(0, 300).map((h) => row(h.title || h.url,
      new Date(h.time * 1000).toLocaleString(state.settings.language) + " · " + h.url,
      () => send("navigate", h.url), button("×", () => send("history_remove", h.id), { title: t("remove") }))));
    if (!found.length) list.append(el("p", { className: "muted", textContent: t("empty") }));
  };
  const search = el("input", { type: "search", id: "filter", placeholder: t("search"), value: filter });
  search.oninput = () => { filter = search.value; draw(); };
  draw();
  return sheet(t("history"), el("div", { className: "actions" }, search,
    twice(t("clearHour"), () => send("history_clear", "hour")), twice(t("clearDay"), () => send("history_clear", "day")),
    twice(t("clearWeek"), () => send("history_clear", "week")), twice(t("clearAll"), () => send("history_clear", "all"))), list);
}

function bookmarksPage() {
  const file = el("input", { type: "file", accept: ".html,.htm", hidden: true });
  file.onchange = async () => {
    const chosen = file.files[0];
    if (chosen && chosen.size < 8e6) send("bookmark_import", await chosen.text());
  };
  const items = [...state.bookmarks].sort((a, b) => a.folder.localeCompare(b.folder)).map((b) => {
    if (editing !== b.id) {
      return row(b.title, (b.folder ? b.folder + " · " : "") + b.url, () => send("navigate", b.url),
        button("✎", () => { editing = b.id; renderPage(true); }),
        button("×", () => send("bookmark_remove", b.id), { title: t("remove") }));
    }
    const folder = el("input", { type: "text", value: b.folder, placeholder: t("folder") });
    const name = el("input", { type: "text", value: b.title, placeholder: t("name") });
    const url = el("input", { type: "text", value: b.url });
    return el("div", { className: "edit" }, folder, name, url, button(t("save"), () => {
      editing = null;
      send("bookmark_update", b.id, folder.value, name.value, url.value);
    }, { className: "primary" }));
  });
  return sheet(t("bookmarks"), el("div", { className: "actions" },
    button(t("import"), () => file.click()), button(t("export"), () => send("bookmark_export")), file),
    ...(items.length ? items : [el("p", { className: "muted", textContent: t("empty") })]));
}

function downloadsPage() {
  const items = state.downloads.map((d) => {
    const name = d.path.split(/[\\/]/).pop();
    return row(name, t(d.state) + " · " + d.url, null, button(t("showFile"), () => send("download_show", d.id)));
  });
  return sheet(t("downloads"), el("div", { className: "actions" },
    button(t("openFolder"), () => send("download_folder")), button(t("clearList"), () => send("download_clear"))),
    ...(items.length ? items : [el("p", { className: "muted", textContent: t("empty") })]));
}

function settingsPage() {
  const s = state.settings;
  const line = (label, control) => el("label", { className: "row" }, el("span", { className: "grow", textContent: label }), control);
  const select = (key, options) => {
    const node = el("select", {}, ...options.map(([value, text]) => el("option", { value, textContent: text })));
    node.value = s[key];
    node.onchange = () => send("setting", key, node.value);
    return node;
  };
  const check = (key) => {
    const node = el("input", { type: "checkbox", checked: s[key] === "1" });
    node.onchange = () => send("setting", key, node.checked ? "1" : "0");
    return node;
  };
  const accent = el("input", { type: "color", value: s.accent });
  accent.onchange = () => send("setting", "accent", accent.value);
  const proxy = el("input", { type: "text", value: s.proxy, size: 36, placeholder: "socks5://127.0.0.1:1080" });
  proxy.onchange = () => send("setting", "proxy", proxy.value.trim());
  const dir = el("input", { type: "text", value: s.download_dir, size: 36 });
  dir.onchange = () => send("setting", "download_dir", dir.value.trim());
  return sheet(t("settings"),
    line(t("language"), select("language", [["ru", "Русский"], ["en", "English"]])),
    line(t("theme"), select("theme", ["dark", "light", "system"].map((v) => [v, t(v)]))),
    line(t("accent"), accent),
    backgroundGallery(),
    line(t("compact"), check("compact")),
    line(t("bar"), check("bookmarks_bar")),
    line(t("engine"), select("search_engine", [["duckduckgo", "DuckDuckGo"], ["google", "Google"], ["bing", "Bing"], ["yandex", "Яндекс"], ["brave", "Brave"]])),
    line(t("restore"), check("restore_session")),
    line(t("adblock"), check("adblock")),
    state.restartNeeded ? el("p", { textContent: t("restart") }) : null,
    line(t("downloadDir"), dir),
    line(t("proxy"), proxy),
    el("div", { className: "actions", style: "margin-top:20px" }, twice(t("clearData"), () => send("clear_browsing_data")),
      button(t("modules"), () => send("page", "modules"))),
    el("p", { className: "muted", textContent: t("telemetry") + " RUSTERA " + state.version }));
}

function modulesPage() {
  return sheet(t("modules"), ...state.modules.map((m, i) => el("div", { className: "row" },
    el("small", { textContent: String(i + 1).padStart(2, "0") }),
    el("div", { className: "grow" }, el("div", { textContent: m.name }), el("div", {}, el("small", { textContent: m.note }))),
    el("span", { className: "badge " + m.status, textContent: m.status }))));
}

// Redraws only when the shown data changed, so typing is not interrupted.
function renderPage(force = false) {
  const tab = activeTab(), page = pageName(tab.url);
  const data = {
    newtab: [state.quick, state.settings, tab.private, wallpaper.length],
    history: state.history, bookmarks: state.bookmarks, downloads: state.downloads,
    settings: [state.settings, state.restartNeeded, wallpaper.length], modules: state.modules,
  }[page];
  const toolPage = window.tools.pages[page];
  const key = JSON.stringify([page, tab.id, state.settings.language, data ?? null]);
  if (!force && key === pageKey) return;
  pageKey = key;
  const build = { newtab: () => startPage(tab), history: historyPage, bookmarks: bookmarksPage, downloads: downloadsPage, settings: settingsPage, modules: modulesPage }[page];
  const focused = document.activeElement && document.activeElement.id === "filter";
  const scroll = $("page").scrollTop;
  window.tools.active();
  $("page").replaceChildren(...(toolPage ? [window.tools.build(page)] : build ? [build()] : []));
  if (toolPage) window.tools.load(page);
  $("page").scrollTop = scroll;
  if (focused && $("filter")) $("filter").focus();
  tick();
}

function showMenu(entries) {
  closePopups();
  $("menu").replaceChildren(...entries.map(([key, action, hint]) => el("button", {
    onclick: () => { closePopups(); action(); },
  }, el("span", { textContent: t(key) }), el("small", { className: "muted", textContent: hint || "" }))));
  $("menu").style.top = "76px";
  $("menu").hidden = false;
  setOverlay();
}

const commands = () => [
  ["newTab", () => send("newtab"), "Ctrl+T"], ["privateTab", () => send("newprivate"), "Ctrl+Shift+N"],
  ["reopen", () => send("reopen"), "Ctrl+Shift+T"], ["history", () => send("page", "history"), "Ctrl+H"],
  ["bookmarks", () => send("page", "bookmarks")], ["downloads", () => send("page", "downloads"), "Ctrl+J"],
  ["pin", () => send("pin", state.active)], ["duplicate", () => send("duplicate", state.active)],
  ["zoomIn", () => send("zoom_in"), "Ctrl +"], ["zoomOut", () => send("zoom_out"), "Ctrl −"], ["zoomReset", () => send("zoom_reset"), "Ctrl+0"],
  ["print", () => send("print")], ["fullscreen", () => send("fullscreen"), "F11"], ["devtools", () => send("devtools")],
  ["tools", () => send("page", "tools")], ["fillPassword", () => send("vault_fill"), "Ctrl+Shift+L"],
  ["settings", () => send("page", "settings")], ["modules", () => send("page", "modules")],
];
// The palette also lists every tool page.
const allCommands = () => [...commands().map(([key, action, hint]) => [t(key), action, hint]),
  ...Object.entries(window.tools.pages).filter(([name]) => name !== "tools").map(([name, p]) => [p.title(), () => send("page", name)])];

function paletteMatches() {
  const query = $("paletteInput").value.toLowerCase();
  return allCommands().filter(([label]) => label.toLowerCase().includes(query));
}
function drawPalette() {
  const found = paletteMatches();
  paletteAt = Math.max(0, Math.min(paletteAt, found.length - 1));
  $("paletteList").replaceChildren(...found.map(([label, action, hint], i) => el("div", {
    className: "option" + (i === paletteAt ? " selected" : ""),
    onclick: () => { closePopups(); action(); },
  }, el("span", { className: "grow", textContent: label }), el("small", { className: "muted", textContent: hint || "" }))));
  const selected = $("paletteList").children[paletteAt];
  if (selected) selected.scrollIntoView({ block: "nearest" });
}

function drawSuggestions() {
  const box = $("suggestions"), anchor = $("omnibox").getBoundingClientRect();
  box.style.left = anchor.left + "px";
  box.style.top = anchor.bottom + 4 + "px";
  box.style.width = anchor.width + "px";
  box.replaceChildren(...suggestItems.map((s, i) => el("div", {
    className: "option" + (i === suggestAt ? " selected" : ""),
    onmousedown: (e) => { e.preventDefault(); choose(s); },
  }, el("span", { textContent: s.kind === "calc" ? "🧮" : s.kind === "bookmark" ? "★" : "↺" }),
    el("span", { className: "grow", textContent: s.title || s.url }), el("small", { className: "muted", textContent: s.kind === "calc" ? "" : s.url }))));
  box.hidden = !suggestItems.length;
  setOverlay();
}

// A calculator result goes to the clipboard instead of opening a page.
function choose(item) {
  if (item.kind !== "calc") return go(item.url);
  address.value = item.url;
  address.select();
  document.execCommand("copy");
  closePopups();
  toast(t("copied"));
}

function go(value) {
  closePopups();
  $("address").blur();
  if (value.trim()) send("navigate", value);
}

const address = $("address");
address.onfocus = () => setTimeout(() => address.select());
address.oninput = () => { suggestAt = -1; send("suggest", address.value); };
address.onblur = () => { $("suggestions").hidden = true; setOverlay(); };
address.onkeydown = (e) => {
  if (e.key === "Enter") {
    if (suggestAt >= 0 && !$("suggestions").hidden) choose(suggestItems[suggestAt]);
    else go(address.value);
  }
  else if ((e.key === "ArrowDown" || e.key === "ArrowUp") && !$("suggestions").hidden) {
    e.preventDefault();
    const n = suggestItems.length;
    suggestAt = (suggestAt + (e.key === "ArrowDown" ? 1 : n) + (suggestAt < 0 && e.key === "ArrowUp" ? 1 : 0)) % n;
    drawSuggestions();
  } else if (e.key === "Escape") {
    closePopups();
    shownActive = null;
    address.blur();
    renderToolbar();
  }
};

$("paletteInput").oninput = () => { paletteAt = 0; drawPalette(); };
$("paletteInput").onkeydown = (e) => {
  if (e.key === "ArrowDown" || e.key === "ArrowUp") { e.preventDefault(); paletteAt += e.key === "ArrowDown" ? 1 : -1; drawPalette(); }
  if (e.key === "Enter") { const hit = paletteMatches()[paletteAt]; closePopups(); if (hit) hit[1](); }
};
$("palette").onmousedown = (e) => { if (e.target === $("palette")) closePopups(); };
$("reload").onclick = () => send(activeTab().loading ? "stop" : "reload");
$("menuButton").onclick = () => ($("menu").hidden ? showMenu(commands()) : closePopups());
for (const node of document.querySelectorAll("[data-cmd]")) node.onclick = () => send(node.dataset.cmd);
for (const node of document.querySelectorAll("[data-page]")) node.onclick = () => send("page", node.dataset.page);
document.addEventListener("mousedown", (e) => {
  if (!$("menu").hidden && !$("menu").contains(e.target) && e.target.id !== "menuButton") closePopups();
});
document.addEventListener("contextmenu", (e) => { if (!e.target.closest("input, textarea, pre")) e.preventDefault(); });
// A dropped file or link must never replace the interface.
for (const type of ["dragover", "drop"]) window.addEventListener(type, (e) => e.preventDefault());

document.addEventListener("keydown", (e) => {
  if (!state) return;
  const ctrl = e.ctrlKey && !e.altKey, code = e.code;
  let cmd = null;
  if (e.key === "Escape") return closePopups();
  if (ctrl && !e.shiftKey && code === "KeyS") { e.preventDefault(); return window.tools.save(); }
  if (ctrl && e.shiftKey) cmd = { KeyL: "vault_fill", KeyP: "palette", KeyN: "newprivate", KeyT: "reopen", Tab: "prev_tab" }[code];
  else if (ctrl) cmd = { KeyT: "newtab", KeyW: "close", KeyL: "focus_address", KeyD: "bookmark_toggle", KeyH: "open_history", KeyJ: "open_downloads", Tab: "next_tab", Equal: "zoom_in", NumpadAdd: "zoom_in", Minus: "zoom_out", NumpadSubtract: "zoom_out", Digit0: "zoom_reset", KeyR: "reload" }[code] || (/^Digit[1-9]$/.test(code) ? "tab_" + code.slice(5) : null);
  else if (code === "F11") cmd = "fullscreen";
  else if (code === "F5") cmd = "reload";
  else if (code === "F12") cmd = "devtools";
  if (typeof cmd === "string") { e.preventDefault(); closePopups(); send(cmd); }
});

window.rustera = {
  render(next) {
    state = next;
    const root = document.documentElement, s = state.settings;
    const dark = matchMedia("(prefers-color-scheme: dark)").matches;
    root.dataset.theme = s.theme === "system" ? (dark ? "dark" : "light") : s.theme;
    root.lang = s.language;
    root.style.setProperty("--accent", s.accent);
    document.body.classList.toggle("compact", s.compact === "1");
    $("paletteInput").placeholder = t("command");
    renderTabs();
    renderToolbar();
    renderPage();
    reportHeight();
  },
  wallpaper(data) { wallpaper = data; if (state) renderPage(true); },
  suggestions(result) {
    if (document.activeElement !== address || address.value !== result.query) return;
    suggestItems = result.items;
    suggestAt = -1;
    drawSuggestions();
  },
  focusAddress() { closePopups(); address.focus(); address.select(); },
  palette() {
    closePopups();
    $("palette").hidden = false;
    $("paletteInput").value = "";
    paletteAt = 0;
    drawPalette();
    setOverlay();
    $("paletteInput").focus();
  },
  quickSaved() { closeQuick(); },
  imported(count) { toast(t("imported") + count); },
  cleared() { toast(t("cleared")); },
  downloadStarted(path) { toast(t("started") + path.split(/[\\/]/).pop()); },
  error(code) { toast(t("failedAction") + (code === "wallpaper" ? t("tooBig") : window.tools.errorText(code) || code)); },
  data(kind, value) { window.tools.data(kind, value); },
};

window.kit = {
  send, el, button, twice, sheet, toast,
  lang: () => (state ? state.settings.language : "ru"),
  settings: () => state.settings,
  log: () => journal,
};
setInterval(() => { if (state) tick(); }, 1000);
// Sent after every script has loaded.
setTimeout(() => send("ready"));
})();
