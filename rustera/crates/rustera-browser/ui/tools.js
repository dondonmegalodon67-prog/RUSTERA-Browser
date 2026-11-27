"use strict";
(() => {
const { send, el, button, twice, sheet, toast, lang, log } = window.kit;
const L = (ru, en) => (lang() === "en" ? en : ru);

// Values typed into tool pages survive switching tabs. Secrets are never kept here.
const mem = { outputs: {}, serial: "", ai: { attachments: [] }, studio: { open: {}, current: null } };
let handlers = {};
const on = (kind, fn) => { handlers[kind] = fn; };

function input(key, placeholder, props = {}) {
  const node = el(props.rows ? "textarea" : "input", { placeholder, spellcheck: false, autocomplete: "off", ...props });
  if (!props.rows && !props.type) node.type = "text";
  if (key) {
    if (mem[key] !== undefined) node.value = mem[key];
    node.addEventListener("input", () => { mem[key] = node.value; });
  }
  return node;
}
const secret = (placeholder) => el("input", { type: "password", placeholder, autocomplete: "off" });
function choose(key, options) {
  const node = el("select", {}, ...options.map((o) => el("option", { value: o[0], textContent: o[1] })));
  if (mem[key] !== undefined) node.value = mem[key];
  node.onchange = () => { mem[key] = node.value; };
  return node;
}
const actions = (...nodes) => el("div", { className: "actions" }, ...nodes);
const note = (text) => el("p", { className: "muted", textContent: text });
const heading = (text) => el("h2", { textContent: text });
const line = (title, sub, ...buttons) => el("div", { className: "row" },
  el("div", { className: "grow" }, el("div", { textContent: title }), el("div", {}, el("small", { textContent: sub }))), ...buttons);
const list = () => el("div", { className: "list" });
const fill = (box, items) => box.replaceChildren(...(items.length ? items : [note(L("Пока пусто", "Nothing here yet"))]));
const enter = (node, action) => { node.addEventListener("keydown", (e) => { if (e.key === "Enter") action(); }); return node; };

// ---- output of external tools
const outputs = [];
function console_(panel) {
  const box = el("pre", { className: "output", textContent: mem.outputs[panel] || "" });
  box.hidden = !mem.outputs[panel];
  outputs.push([panel, box]);
  return box;
}
function tool(kind, ...args) {
  const panel = kind.split(".")[0];
  setOutput(panel, L("Выполняется…", "Running…"));
  send("tool", kind, ...args);
}
function setOutput(panel, text) {
  mem.outputs[panel] = text;
  for (const [name, box] of outputs) if (name === panel) { box.textContent = text; box.hidden = false; box.scrollTop = 0; }
}
const run = (label, kind, ...values) => button(label, () => tool(kind, ...values.map((v) => (typeof v === "function" ? v() : v))));
const danger = (label, kind, ...values) => twice(label, () => tool(kind, ...values.map((v) => (typeof v === "function" ? v() : v))));
const val = (node) => () => node.value;
const open = (command) => button(L("Открыть", "Open"), () => send("system_tool", command));

// ---- pages
const pages = {};
const page = (name, ru, en, load, build) => { pages[name] = { title: () => L(ru, en), load, build }; };

page("tools", "Инструменты", "Tools", null, () => sheet(pages.tools.title(),
  el("div", { className: "grid" }, ...Object.keys(pages).filter((n) => n !== "tools").map((n) =>
    button(pages[n].title(), () => send("page", n), { className: "card" })))));

function generate() {
  const set = "ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%^&*-_=+?";
  const out = [], buffer = new Uint32Array(1), limit = Math.floor(4294967296 / set.length) * set.length;
  while (out.length < 20) {
    crypto.getRandomValues(buffer);
    if (buffer[0] < limit) out.push(set[buffer[0] % set.length]);
  }
  return out.join("");
}

page("passwords", "Пароли", "Passwords", "vault_open", () => {
  const body = el("div");
  on("vault", (v) => {
    if (!v.exists || !v.unlocked) {
      const master = secret(L("Мастер-пароль (от 8 символов)", "Master password (8+ characters)"));
      const again = secret(L("Повторите мастер-пароль", "Repeat the master password"));
      const go = () => {
        if (!v.exists && master.value !== again.value) return toast(L("Пароли не совпадают", "Passwords differ"));
        send(v.exists ? "vault_unlock" : "vault_create", master.value);
      };
      body.replaceChildren(actions(enter(master, go), v.exists ? null : enter(again, go),
        button(v.exists ? L("Разблокировать", "Unlock") : L("Создать хранилище", "Create vault"), go, { className: "primary" })),
        note(L("Пароли шифруются Windows (DPAPI) вместе с мастер-паролем и открываются только под этой учётной записью. Забытый мастер-пароль восстановить нельзя.",
          "Passwords are encrypted by Windows (DPAPI) with your master password and open only in this account. A forgotten master password cannot be recovered.")));
      master.focus();
      return;
    }
    const url = input(null, L("Сайт, например example.com", "Site, e.g. example.com"));
    const user = input(null, L("Логин", "Username"));
    const password = secret(L("Пароль", "Password"));
    const file = el("input", { type: "file", accept: ".csv", hidden: true });
    file.onchange = async () => { const f = file.files[0]; if (f && f.size < 5e6) send("vault_import", await f.text()); file.value = ""; };
    const master = secret(L("Мастер-пароль для экспорта", "Master password to export"));
    const items = list();
    fill(items, v.entries.map((e, i) => {
      const shown = el("code", { className: "secret", id: "secret" + i });
      return line(e.url, e.user, shown,
        button(L("Показать", "Show"), () => send("vault_reveal", i)),
        button(L("Копировать", "Copy"), () => { mem.copy = i; send("vault_reveal", i); }),
        twice("×", () => send("vault_remove", i)));
    }));
    body.replaceChildren(
      actions(button(L("Заблокировать", "Lock"), () => send("vault_lock")), button(L("Импорт CSV", "Import CSV"), () => file.click()), file),
      actions(url, user, password,
        button(L("Сгенерировать", "Generate"), () => { password.value = generate(); password.type = "text"; }),
        button(L("Сохранить", "Save"), () => send("vault_add", url.value.trim(), user.value, password.value), { className: "primary" })),
      items,
      heading(L("Экспорт", "Export")),
      note(L("Файл CSV содержит пароли открытым текстом. Удалите его после переноса.", "The CSV file holds passwords in plain text. Delete it after moving them.")),
      actions(master, twice(L("Экспортировать", "Export"), () => { send("vault_export", master.value); master.value = ""; })),
      note(L("Заполнить форму на открытом сайте: Ctrl+Shift+L или кнопка 🔑. Блокировка через 5 минут без действий.",
        "Fill the form on the open site: Ctrl+Shift+L or the 🔑 button. Locks after 5 idle minutes.")));
  });
  on("secret", (s) => {
    if (mem.copy === s.index) { mem.copy = undefined; navigator.clipboard.writeText(s.password).then(() => toast(L("Скопировано", "Copied"))); return; }
    const box = document.getElementById("secret" + s.index);
    if (box) { box.textContent = s.password; setTimeout(() => { box.textContent = ""; }, 15000); }
  });
  on("imported", (n) => toast(L("Импортировано паролей: ", "Passwords imported: ") + n));
  return sheet(pages.passwords.title(), body);
});

page("vpn", "VPN и прокси", "VPN and proxy", null, () => {
  const conf = input("wgConf", "C:\\VPN\\home.conf"), name = input("wgName", L("Имя туннеля (имя файла без .conf)", "Tunnel name (file name without .conf)"));
  const ovpn = input("ovpn", L("Профиль OpenVPN, например work.ovpn", "OpenVPN profile, e.g. work.ovpn"));
  const proxy = input(null, "socks5://127.0.0.1:1080", { value: window.kit.settings().proxy });
  return sheet(pages.vpn.title(),
    note(L("Туннель поднимают только официальные клиенты WireGuard или OpenVPN, установленные в системе. Браузер сам VPN не создаёт.",
      "Tunnels are created only by the official WireGuard or OpenVPN clients installed on the system.")),
    heading("WireGuard"), actions(conf, danger(L("Подключить", "Connect"), "vpn.wg_up", val(conf))),
    actions(name, run(L("Статус", "Status"), "vpn.wg_status", val(name)), danger(L("Отключить", "Disconnect"), "vpn.wg_down", val(name))),
    heading("OpenVPN"), actions(ovpn, danger(L("Подключить", "Connect"), "vpn.ovpn_up", val(ovpn)), danger(L("Отключить", "Disconnect"), "vpn.ovpn_down", val(ovpn))),
    heading(L("Состояние сети", "Network state")), actions(run("IP / DNS", "vpn.network"), run(L("Внешний IP (запрос к api.ipify.org)", "Public IP (asks api.ipify.org)"), "net.publicip")),
    console_("vpn"), console_("net"),
    heading(L("Прокси браузера", "Browser proxy")),
    actions(proxy, button(L("Сохранить", "Save"), () => { send("setting", "proxy", proxy.value.trim()); toast(L("Перезапустите браузер", "Restart the browser")); }, { className: "primary" })),
    note(L("Прокси действует только на браузер и не является VPN. Пустое поле: прямое соединение.", "A proxy affects only this browser and is not a VPN. Empty means direct.")));
});

page("network", "Сеть", "Network", null, () => {
  const host = input("host", "example.com");
  enter(host, () => tool("net.ping", host.value));
  return sheet(pages.network.title(), actions(host, run("Ping", "net.ping", val(host)), run("Traceroute", "net.trace", val(host)), run("DNS", "net.dns", val(host))),
    actions(run("ipconfig", "net.ip"), run(L("Внешний IP (api.ipify.org)", "Public IP (api.ipify.org)"), "net.publicip"), open("network")), console_("net"));
});

page("system", "Система и диски", "System and disks", null, () => sheet(pages.system.title(),
  actions(run(L("О системе", "System info"), "sys.info"), run(L("Процессы", "Processes"), "sys.processes"), run(L("Память браузера", "Browser memory"), "sys.browser")),
  console_("sys"), heading(L("Диски (только чтение)", "Disks (read only)")),
  actions(run(L("Тома", "Volumes"), "disk.volumes"), run(L("Физические диски", "Physical disks"), "disk.physical")), console_("disk"),
  heading(L("Инструменты Windows", "Windows tools")),
  actions(...[["taskmgr", L("Диспетчер задач", "Task Manager")], ["devices", L("Диспетчер устройств", "Device Manager")], ["disks", L("Управление дисками", "Disk Management")],
    ["services", L("Службы", "Services")], ["apps", L("Программы", "Programs")], ["calculator", L("Калькулятор", "Calculator")], ["snip", L("Ножницы", "Snipping Tool")]]
    .map(([id, text]) => button(text, () => send("system_tool", id))))));

page("devices", "USB и COM", "USB and COM", null, () => {
  const port = input("port", "COM3"), baud = choose("baud", ["115200", "9600", "19200", "38400", "57600", "74880", "230400", "460800", "921600", "4800", "2400", "1200"].map((b) => [b, b]));
  const monitor = el("pre", { className: "output", textContent: mem.serial });
  const message = input(null, L("Текст для отправки", "Text to send"));
  const transmit = () => { send("serial_send", message.value); message.value = ""; };
  on("serial", () => { monitor.textContent = mem.serial; monitor.scrollTop = monitor.scrollHeight; });
  const preset = (label, speed) => button(label, () => { baud.value = mem.baud = speed; });
  return sheet(pages.devices.title(),
    actions(run(L("Показать USB", "List USB"), "dev.usb"), run(L("Показать COM", "List COM"), "dev.com")), console_("dev"),
    heading("Serial Monitor"),
    actions(port, baud, preset("ESP32", "115200"), preset("Arduino", "9600"),
      button(L("Подключить", "Open"), () => { mem.serial = ""; monitor.textContent = ""; send("serial_open", port.value.trim().toUpperCase(), baud.value); }, { className: "primary" }),
      button(L("Отключить", "Close"), () => send("serial_close")), button(L("Очистить", "Clear"), () => { mem.serial = ""; monitor.textContent = ""; })),
    monitor, actions(enter(message, transmit), button(L("Отправить", "Send"), transmit)),
    note(L("Порт открывается только по кнопке. Прошивка плат не выполняется.", "The port opens only on request. No flashing is performed.")));
});

page("docker", "Docker", "Docker", null, () => {
  const name = input("container", L("Имя или ID контейнера", "Container name or ID"));
  return sheet(pages.docker.title(), actions(run(L("Контейнеры", "Containers"), "docker.ps"), run(L("Образы", "Images"), "docker.images"), run("Compose", "docker.compose")),
    actions(name, run(L("Логи", "Logs"), "docker.logs", val(name)), danger(L("Запустить", "Start"), "docker.start", val(name)),
      danger(L("Остановить", "Stop"), "docker.stop", val(name)), danger(L("Перезапустить", "Restart"), "docker.restart", val(name))),
    console_("docker"), note(L("Нужен установленный и запущенный Docker.", "Requires an installed and running Docker.")));
});

page("archive", "Архивы", "Archives", null, () => {
  const file = input("archive", "C:\\Files\\data.zip"), folder = input("zipFolder", "C:\\Files\\folder");
  return sheet(pages.archive.title(), actions(file, run(L("Содержимое", "List"), "arc.list", val(file)), danger(L("Распаковать в новую папку", "Extract to new folder"), "arc.extract", val(file))),
    actions(folder, danger(L("Сжать в ZIP", "Create ZIP"), "arc.create", val(folder))), console_("arc"));
});

page("database", "Базы данных", "Database", null, () => {
  const file = input("dbFile", "C:\\Data\\app.sqlite"), sql = input("sql", "SELECT name FROM sqlite_master;", { rows: 5 });
  const write = choose("dbWrite", [["0", L("Только чтение", "Read only")], ["1", L("Разрешить изменения", "Allow changes")]]);
  return sheet(pages.database.title(), actions(file, write), sql, actions(danger(L("Выполнить", "Run"), "db.query", val(file), val(sql), val(write))), console_("db"),
    note(L("Нужна программа sqlite3.exe в PATH. Другие СУБД пока не поддерживаются.", "Requires sqlite3.exe in PATH. Other databases are not supported yet.")));
});

page("ssh", "SSH", "SSH", "ssh_list", () => {
  const title = input("sshTitle", L("Название", "Title")), host = input("sshHost", L("Сервер", "Host")), user = input("sshUser", L("Пользователь", "User")), port = input("sshPort", "22");
  const items = list();
  on("ssh", (rows) => fill(items, rows.map((r, i) => line(r[0], `${r[2]}@${r[1]}:${r[3]}`,
    button("SSH", () => send("ssh_connect", i, "ssh")), button("SFTP", () => send("ssh_connect", i, "sftp")), twice("×", () => send("ssh_delete", i))))));
  return sheet(pages.ssh.title(), actions(title, host, user, port, button(L("Сохранить", "Save"), () => send("ssh_save", title.value, host.value, user.value, port.value || "22"), { className: "primary" })),
    items, note(L("Соединение открывается в отдельной консоли через OpenSSH. Пароли и ключи браузер не хранит.", "Connections open in a console using OpenSSH. The browser stores no passwords or keys.")));
});

page("api", "API Studio", "API Studio", "api_open", () => {
  const method = choose("apiMethod", ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"].map((m) => [m, m]));
  const url = input("apiUrl", "https://api.example.com/{{path}}"), headers = input("apiHeaders", "Accept: application/json", { rows: 3 });
  const body = input("apiBody", L("Тело запроса", "Request body"), { rows: 6 }), vars = input(null, "path=v1/items", { rows: 3 });
  const name = input("apiName", L("Название запроса", "Request name"));
  const items = list();
  const go = () => { setOutput("api", L("Выполняется…", "Running…")); send("api_send", method.value, url.value, headers.value, body.value); };
  on("api", (d) => {
    vars.value = d.vars;
    fill(items, d.saved.map((r, i) => line(r[0], `${r[1]} ${r[2]}`, button(L("Загрузить", "Load"), () => {
      [name.value, method.value, url.value, headers.value, body.value] = r;
      Object.assign(mem, { apiName: r[0], apiMethod: r[1], apiUrl: r[2], apiHeaders: r[3], apiBody: r[4] });
    }), twice("×", () => send("api_delete", i)))));
  });
  return sheet(pages.api.title(), actions(method, enter(url, go), button(L("Отправить", "Send"), go, { className: "primary" })), headers, body, console_("api"),
    heading(L("Переменные (имя=значение)", "Variables (name=value)")), vars, actions(button(L("Сохранить переменные", "Save variables"), () => send("api_vars", vars.value))),
    heading(L("Сохранённые запросы", "Saved requests")), actions(name, button(L("Сохранить запрос", "Save request"), () => send("api_save", name.value, method.value, url.value, headers.value, body.value))), items,
    note(L("Запросы и переменные хранятся без шифрования: не сохраняйте в них секреты. WebSocket пока нет.", "Requests and variables are stored unencrypted. No WebSocket yet.")));
});

page("home", "Умный дом", "Smart home", "ha_open", () => {
  const url = input(null, "http://homeassistant.local:8123"), token = secret(L("Долгосрочный токен Home Assistant", "Home Assistant long-lived token"));
  const filter = input("haFilter", L("Фильтр", "Filter")), items = list();
  let entities = [];
  const draw = () => fill(items, entities.filter((e) => (e.id + " " + e.name).toLowerCase().includes(filter.value.toLowerCase())).slice(0, 200).map((e) =>
    line(e.name, `${e.id} · ${e.state}`, ...["turn_on", "turn_off", "toggle"].map((s, i) =>
      twice([L("Вкл", "On"), L("Выкл", "Off"), "⇄"][i], () => send("ha_call", e.id, s))))));
  filter.addEventListener("input", draw);
  on("home", (d) => { url.value = d.url; token.placeholder = d.hasToken ? L("Токен сохранён", "Token saved") : token.placeholder; });
  on("entities", (d) => { entities = d; draw(); });
  return sheet(pages.home.title(), actions(url, token, button(L("Сохранить", "Save"), () => { send("ha_config", url.value, token.value); token.value = ""; }, { className: "primary" })),
    actions(button(L("Обновить устройства", "Load devices"), () => send("ha_states")), filter), console_("home"), items, note(L("MQTT пока не поддерживается.", "MQTT is not supported yet.")));
});

page("notes", "Заметки и задачи", "Notes and tasks", null, () => {
  const title = input("noteTitle", L("Заголовок", "Title")), text = input("noteText", L("Текст заметки", "Note text"), { rows: 6 });
  const task = input(null, L("Новая задача", "New task")), notes = list(), tasks = list();
  const clear = () => { mem.noteIndex = ""; mem.noteTitle = mem.noteText = title.value = text.value = ""; };
  const add = () => { if (task.value.trim()) send("task_add", task.value); task.value = ""; };
  on("notes", (rows) => fill(notes, rows.map((r, i) => line(r[0] || L("Без названия", "Untitled"), r[1].slice(0, 120),
    button("✎", () => { mem.noteIndex = i; title.value = mem.noteTitle = r[0]; text.value = mem.noteText = r[1]; }),
    twice("×", () => { clear(); send("note_delete", i); })))));
  on("tasks", (rows) => fill(tasks, rows.map((r, i) => line((r[0] === "1" ? "✔ " : "○ ") + r[1], "",
    button(r[0] === "1" ? L("Вернуть", "Undo") : L("Готово", "Done"), () => send("task_toggle", i)), twice("×", () => send("task_delete", i))))));
  send("task_open");
  send("note_open");
  return sheet(pages.notes.title(), heading(L("Задачи", "Tasks")), actions(enter(task, add), button(L("Добавить", "Add"), add)), tasks,
    heading(L("Заметки", "Notes")), title, text, actions(button(L("Сохранить", "Save"), () => { send("note_save", mem.noteIndex ?? "", title.value, text.value); clear(); }, { className: "primary" }),
      button(L("Новая", "New"), clear)), notes);
});

page("workspaces", "Рабочие пространства", "Workspaces", "ws_list", () => {
  const name = input(null, L("Название", "Name")), items = list();
  on("workspaces", (rows) => fill(items, rows.map((r, i) => line(r[0], r.slice(1).join("  "),
    button(L("Открыть", "Open"), () => send("ws_open", i)), twice("×", () => send("ws_delete", i))))));
  return sheet(pages.workspaces.title(), actions(name, button(L("Сохранить открытые вкладки", "Save open tabs"), () => send("ws_save", name.value), { className: "primary" })), items);
});

page("backup", "Резервные копии", "Backup", null, () => {
  const folder = input("backupFolder", L("Папка для копий (полный путь)", "Folder for backups (full path)"));
  const source = input("restoreFolder", L("Папка rustera-backup-…", "A rustera-backup-… folder"));
  on("backup", (path) => { source.value = mem.restoreFolder = path; toast(L("Копия создана: ", "Backup created: ") + path); });
  on("restored", () => toast(L("Данные восстановлены. Перезапустите браузер.", "Restored. Restart the browser.")));
  return sheet(pages.backup.title(), actions(folder, button(L("Создать копию", "Create backup"), () => send("backup_create", folder.value), { className: "primary" })),
    actions(source, twice(L("Восстановить (заменит данные)", "Restore (replaces data)"), () => send("backup_restore", source.value))),
    note(L("Пароли и API-ключи в копии зашифрованы Windows и откроются только под той же учётной записью.", "Passwords and API keys in a backup open only in the same Windows account.")));
});

page("files", "Файлы", "Files", null, () => {
  const path = input("fsPath", L("Полный путь", "Full path")), items = list(), drives = actions();
  const folder = input(null, L("Имя новой папки", "New folder name"));
  const go = (p) => send("fs_list", p);
  let parent = "";
  enter(path, () => go(path.value));
  on("files", (d) => {
    path.value = mem.fsPath = d.path;
    parent = d.parent;
    drives.replaceChildren(...d.drives.map((x) => button(x, () => go(x))));
    fill(items, d.entries.map((e) => {
      const rename = input(null, "", { value: e.name, hidden: true });
      enter(rename, () => send("fs_rename", e.path, rename.value));
      return line((e.dir ? "📁 " : "📄 ") + e.name, e.dir ? "" : `${(e.size / 1024).toFixed(1)} KB`, rename,
        e.dir ? button(L("Открыть", "Open"), () => go(e.path)) : button(L("В браузере", "In browser"), () => send("fs_open", e.path)),
        button("✎", () => { rename.hidden = !rename.hidden; rename.focus(); }), button(L("В проводнике", "Reveal"), () => send("fs_reveal", e.path)));
    }));
  });
  go(mem.fsPath || "");
  return sheet(pages.files.title(), actions(button("↑", () => parent && go(parent)), path, button(L("Перейти", "Go"), () => go(path.value))), drives,
    actions(folder, button(L("Создать папку", "Create folder"), () => send("fs_mkdir", path.value, folder.value))), items,
    note(L("Изображения, видео, аудио и PDF открываются средствами движка. Удаления файлов здесь нет.", "Images, video, audio and PDF open in the engine. Files cannot be deleted here.")));
});

// ---- Code Studio
const WORDS = "as async await break case catch class const continue crate def default do elif else enum except export extends false finally fn for from func function if impl import in interface let loop match mod move mut new nil none null package pub return self static struct super switch this throw trait true try type use var void where while with yield True False None".split(" ");
function highlight(text, path) {
  const hash = /\.(py|sh|toml|ya?ml|ps1|rb|conf|ini)$/i.test(path);
  const comment = hash ? "#.*" : "\\/\\/.*|\\/\\*[\\s\\S]*?\\*\\/";
  const quote = /\.rs$/i.test(path) ? "\"(?:\\\\.|[^\"\\\\])*\"" : "\"(?:\\\\.|[^\"\\\\\\n])*\"|'(?:\\\\.|[^'\\\\\\n])*'|`(?:\\\\.|[^`\\\\])*`";
  const pattern = new RegExp(`(${comment})|(${quote})|\\b(\\d[\\d_.xa-fA-F]*)\\b|\\b(${WORDS.join("|")})\\b`, "g");
  const out = [];
  let at = 0, match;
  if (text.length > 200000) return [text];
  while ((match = pattern.exec(text))) {
    out.push(text.slice(at, match.index), el("span", { className: ["", "c", "s", "n", "k"][[1, 2, 3, 4].find((i) => match[i] !== undefined)], textContent: match[0] }));
    at = pattern.lastIndex;
  }
  out.push(text.slice(at) + "\n");
  return out;
}

let saveCurrent = null;
page("studio", "Code Studio", "Code Studio", "studio_tree", () => {
  const studio = mem.studio;
  const root = input("studioRoot", L("Папка проекта (полный путь)", "Project folder (full path)"));
  const tree = el("div", { className: "tree" }), tabs = el("div", { className: "filetabs" });
  const colors = el("pre", { "ariaHidden": "true" }), area = el("textarea", { spellcheck: false, wrap: "off" });
  const editor = el("div", { className: "editor" }, colors, area), status = el("small", { className: "muted" });
  const fileFilter = input("fileFilter", L("Найти файл", "Find file")), query = input("codeQuery", L("Поиск в файлах", "Search in files")), hits = el("div");
  const created = input(null, L("Новый файл, например src/new.rs", "New file, e.g. src/new.rs"));
  const command = input("command", L("Команда", "Command")), message = input("commit", L("Сообщение коммита", "Commit message")), branch = input("branch", L("Ветка", "Branch"));
  let files = [], jump = 0;
  const current = () => studio.open[studio.current];
  const draw = () => {
    const file = current();
    editor.hidden = !file;
    tabs.replaceChildren(...Object.keys(studio.open).map((p) => el("span", { className: "filetab" + (p === studio.current ? " active" : "") },
      button((studio.open[p].dirty ? "● " : "") + p, () => { studio.current = p; draw(); }),
      (studio.open[p].dirty ? twice : button)("×", () => { delete studio.open[p]; if (studio.current === p) studio.current = Object.keys(studio.open)[0] || null; draw(); }))));
    if (!file) return;
    area.value = file.text;
    colors.replaceChildren(...highlight(file.text, studio.current));
  };
  const cursor = () => {
    const before = area.value.slice(0, area.selectionStart).split("\n");
    status.textContent = `${L("Строка", "Line")} ${before.length}, ${L("столбец", "column")} ${before.at(-1).length + 1}`;
  };
  area.oninput = () => {
    const file = current();
    file.text = area.value;
    const was = file.dirty;
    file.dirty = true;
    if (!was) draw(); else colors.replaceChildren(...highlight(file.text, studio.current));
    cursor();
  };
  area.onkeyup = area.onclick = cursor;
  area.onscroll = () => { colors.scrollTop = area.scrollTop; colors.scrollLeft = area.scrollLeft; };
  area.onkeydown = (e) => { if (e.key === "Tab" && !e.ctrlKey) { e.preventDefault(); area.setRangeText("    ", area.selectionStart, area.selectionEnd, "end"); area.oninput(); } };
  saveCurrent = () => { const f = current(); if (f) { f.sent = f.text; send("studio_save", studio.current, f.text, f.version, f.crlf ? "1" : "0"); } };
  const drawTree = () => {
    const match = fileFilter.value.toLowerCase();
    tree.replaceChildren(...files.filter((f) => f.toLowerCase().includes(match)).slice(0, 500).map((f) => button(f, () => openFile(f), { title: f })));
  };
  const openFile = (path, lineNumber = 0) => {
    jump = lineNumber;
    if (studio.open[path]) { studio.current = path; draw(); goTo(); } else send("studio_read", path);
  };
  const goTo = () => {
    if (!jump) return;
    const start = area.value.split("\n").slice(0, jump - 1).join("\n").length + (jump > 1 ? 1 : 0);
    area.focus();
    area.setSelectionRange(start, start);
    area.scrollTop = Math.max(0, (jump - 5) * 19);
    jump = 0;
    cursor();
  };
  fileFilter.addEventListener("input", drawTree);
  on("tree", (d) => {
    if (d.root !== studio.root && studio.root !== undefined) { studio.open = {}; studio.current = null; }
    studio.root = d.root;
    if (d.root) root.value = mem.studioRoot = d.root;
    files = d.files;
    drawTree();
    draw();
    if (d.truncated) toast(L("Показана только часть файлов", "Only part of the files is listed"));
  });
  on("file", (f) => { studio.open[f.path] = { text: f.text, version: f.version, crlf: f.crlf, dirty: false }; studio.current = f.path; draw(); goTo(); });
  on("saved", (s) => { const f = studio.open[s.path]; if (f) { f.version = s.version; f.dirty = f.text !== f.sent; draw(); toast(L("Сохранено: ", "Saved: ") + s.path); } });
  on("search", (list_) => fill(hits, list_.map((h) => button(`${h.path}:${h.line}  ${h.text}`, () => openFile(h.path, h.line), { className: "hit" }))));
  const where = () => studio.root || "";
  const search = () => send("studio_search", query.value);
  return el("div", { className: "studio" },
    actions(root, button(L("Открыть папку", "Open folder"), () => send("studio_folder", root.value), { className: "primary" }), button(L("Обновить", "Refresh"), () => send("studio_tree")), button(L("★ В проекты", "★ Save project"), () => { if (studio.root) { send("project_add", "", studio.root); toast(L("Добавлено в проекты", "Saved to projects")); } })),
    el("div", { className: "split" },
      el("aside", {}, fileFilter, tree, actions(created, button("+", () => send("studio_new", created.value.trim()))), actions(enter(query, search), button("⌕", search)), hits),
      el("section", {}, tabs, editor, actions(button(L("Сохранить (Ctrl+S)", "Save (Ctrl+S)"), () => saveCurrent()), status),
        heading("Git"), actions(run("Status", "git.status", where), run("Diff", "git.diff", where), run("Staged", "git.staged", where), run("Log", "git.log", where), run("Branches", "git.branches", where)),
        actions(danger("git add -A", "git.add", where), message, danger("Commit", "git.commit", where, val(message)), branch, danger("Switch", "git.switch", where, val(branch))), console_("git"),
        heading(L("Терминал и задачи", "Terminal and tasks")),
        actions(command, danger("PowerShell", "term.ps", where, val(command)), danger("WSL", "term.wsl", where, val(command)),
          button("cargo build", () => { command.value = mem.command = "cargo build"; }), button("npm test", () => { command.value = mem.command = "npm test"; })),
        console_("term"), note(L("Команды выполняются с вашими правами после подтверждения, без интерактивного ввода, не дольше 5 минут. Запускайте только в доверенных проектах. LSP и отладчика пока нет.",
          "Commands run with your rights after confirmation, without interactive input, up to 5 minutes. Use only trusted projects. No LSP or debugger yet.")))));
});

// ---- AI assistant
page("ai", "ИИ-помощник", "AI assistant", "ai_open", () => {
  const ai = mem.ai;
  const endpoint = input(null, "https://api.openai.com/v1"), model = input(null, L("Название модели", "Model name")), system = input(null, L("Системная инструкция", "System instruction"), { rows: 3 });
  const temperature = input(null, L("Температура 0–2", "Temperature 0–2")), key = secret(L("API-ключ", "API key"));
  const settings = el("details", {}, el("summary", { textContent: L("Подключение", "Connection") }), endpoint, model, system, temperature, key,
    actions(button(L("Сохранить", "Save"), () => { send("ai_config", endpoint.value, model.value, system.value, temperature.value, key.value); key.value = ""; }, { className: "primary" }),
      twice(L("Удалить ключ", "Forget key"), () => send("ai_forget_key"))),
    note(L("Подходит любой OpenAI-совместимый сервис, включая локальный. Ключ шифруется Windows. Сообщения и вложения отправляются на указанный адрес.",
      "Any OpenAI compatible service works, also a local one. The key is encrypted by Windows. Messages and attachments go to that address.")));
  const messages = el("div", { className: "chat" }), status = el("small", { className: "muted" });
  const text = input("aiText", L("Сообщение (Ctrl+Enter — отправить)", "Message (Ctrl+Enter sends)"), { rows: 4 });
  const chips = actions(), picker = el("input", { type: "file", multiple: true, hidden: true });
  const drawChips = () => chips.replaceChildren(...ai.attachments.map((a, i) => button(a.name + " ×", () => { ai.attachments.splice(i, 1); drawChips(); })));
  const attach = async (files) => {
    for (const f of files) {
      if (ai.attachments.length >= 5) break;
      if (/^image\/(png|jpeg|webp|gif)$/.test(f.type) && f.size < 3.5e6) {
        const data = await new Promise((done) => { const r = new FileReader(); r.onload = () => done(r.result); r.readAsDataURL(f); });
        ai.attachments.push({ kind: "image", name: f.name, data });
      } else if (f.size < 200000) {
        const data = await f.text();
        if (data.includes("\u0000")) toast(L("Поддерживаются текстовые файлы и изображения", "Text files and images only"));
        else ai.attachments.push({ kind: "text", name: f.name, data });
      } else toast(L("Файл слишком большой", "File is too large"));
    }
    drawChips();
  };
  picker.onchange = () => { attach([...picker.files]); picker.value = ""; };
  let busy = false;
  const submit = () => {
    if (busy || (!text.value.trim() && !ai.attachments.length)) return;
    ai.sent = text.value;
    ai.waiting = true;
    send("ai_send", text.value, ...ai.attachments.flatMap((a) => [a.kind, a.name, a.data]));
    text.value = mem.aiText = "";
  };
  text.addEventListener("keydown", (e) => { if (e.key === "Enter" && e.ctrlKey) submit(); });
  const root = sheet(pages.ai.title(), settings, messages, status, chips, text,
    actions(button(L("Отправить", "Send"), submit, { className: "primary" }), button(L("Прикрепить", "Attach"), () => picker.click()), picker,
      twice(L("Новый чат (удалить историю)", "New chat (deletes history)"), () => send("ai_clear"))));
  root.addEventListener("drop", (e) => { e.preventDefault(); attach([...e.dataTransfer.files]); });
  on("ai", (d) => {
    busy = d.busy;
    endpoint.value = d.endpoint; model.value = d.model; system.value = d.system; temperature.value = d.temperature;
    key.placeholder = d.hasKey ? L("Ключ сохранён (введите новый для замены)", "Key saved (type to replace)") : L("API-ключ", "API key");
    if (!d.model) settings.open = true;
    messages.replaceChildren(...d.messages.map((m) => el("div", { className: "message " + m.role },
      el("div", { textContent: m.text }), button(L("копировать", "copy"), () => navigator.clipboard.writeText(m.text)))));
    messages.scrollTop = messages.scrollHeight;
    status.textContent = d.busy ? L("Ожидаю ответ…", "Waiting for the reply…") : d.tokens ? L("Токенов за запрос: ", "Tokens used: ") + d.tokens : "";
    if (d.draft && !text.value) text.value = mem.aiText = ai.sent ?? d.draft;
    else if (ai.waiting && !d.busy && d.messages.at(-1)?.role === "assistant") { ai.attachments = []; ai.waiting = false; }
    drawChips();
  });
  on("saved", () => toast(L("Сохранено", "Saved")));
  return root;
});

page("colors", "Цвета", "Colors", null, () => {
  const pick = input("color", "", { type: "color" }), result = el("div");
  const draw = () => {
    const [r, g, b] = [1, 3, 5].map((i) => parseInt(pick.value.slice(i, i + 2), 16));
    const max = Math.max(r, g, b) / 255, min = Math.min(r, g, b) / 255, d = max - min, l = (max + min) / 2;
    const h = !d ? 0 : max === r / 255 ? ((g - b) / 255 / d + 6) % 6 : max === g / 255 ? (b - r) / 255 / d + 2 : (r - g) / 255 / d + 4;
    const lum = [r, g, b].map((v) => v / 255).map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)).reduce((s, v, i) => s + v * [0.2126, 0.7152, 0.0722][i], 0);
    const values = [pick.value.toUpperCase(), `rgb(${r}, ${g}, ${b})`, `hsl(${Math.round(h * 60)}, ${d ? Math.round(d / (1 - Math.abs(2 * l - 1)) * 100) : 0}%, ${Math.round(l * 100)}%)`];
    const shades = [-0.6, -0.3, 0, 0.3, 0.6].map((k) => "#" + [r, g, b].map((v) => Math.round(k < 0 ? v * (1 + k) : v + (255 - v) * k).toString(16).padStart(2, "0")).join(""));
    result.replaceChildren(...[...values, ...shades].map((v) => line(v, "", el("span", { className: "swatch", style: `background:${v}` }), button(L("Копировать", "Copy"), () => navigator.clipboard.writeText(v)))),
      note(`${L("Контраст с белым", "Contrast with white")}: ${(1.05 / (lum + 0.05)).toFixed(2)} · ${L("с чёрным", "with black")}: ${((lum + 0.05) / 0.05).toFixed(2)}`));
  };
  if (!mem.color) pick.value = "#ff7a45";
  pick.addEventListener("input", draw);
  draw();
  return sheet(pages.colors.title(), actions(pick), result);
});

page("projects", "Проекты", "Projects", "project_list", () => {
  const name = input(null, L("Название (необязательно)", "Name (optional)")), path = input(null, L("Папка проекта (полный путь)", "Project folder (full path)"));
  const items = list();
  const add = () => send("project_add", name.value, path.value.trim());
  // Opening another folder closes editor tabs, so unsaved text must be kept.
  const unsaved = () => Object.values(mem.studio.open).some((f) => f.dirty);
  on("projects", (rows) => fill(items, rows.map((r, i) => line(r[0], r[1],
    button(L("Открыть в Code Studio", "Open in Code Studio"), () => (unsaved()
      ? toast(L("Сначала сохраните изменения в Code Studio", "Save your changes in Code Studio first"))
      : send("project_open", i))), twice("×", () => send("project_delete", i))))));
  return sheet(pages.projects.title(), actions(name, enter(path, add), button(L("Добавить", "Add"), add, { className: "primary" })), items,
    note(L("Удаление из списка не трогает файлы на диске.", "Removing from the list keeps the files on disk.")));
});

page("privacy", "Диагностика приватности", "Privacy diagnostics", "privacy_open", () => {
  const items = list();
  const change = (...command) => () => { send(...command); send("privacy_open"); };
  on("privacy", (d) => {
    const mark = (good) => (good ? "✔ " : "⚠ ");
    fill(items, [
      line(mark(d.adblock) + L("Блокировка рекламы и слежки", "Ad and tracker blocking"), d.adblock ? L("Включена (по списку доменов)", "On (domain list)") : L("Выключена", "Off"),
        button(d.adblock ? L("Выключить", "Turn off") : L("Включить", "Turn on"), change("setting", "adblock", d.adblock ? "0" : "1"))),
      line(mark(!d.history) + L("История посещений", "Browsing history"), L("Записей: ", "Entries: ") + d.history, twice(L("Очистить", "Clear"), change("history_clear", "all"))),
      line(L("Cookies, кэш и данные сайтов", "Cookies, cache and site data"), L("Хранятся локально движком", "Stored locally by the engine"), twice(L("Удалить", "Delete"), () => send("clear_browsing_data"))),
      line(L("Список загрузок", "Download list"), L("Записей: ", "Entries: ") + d.downloads, twice(L("Очистить", "Clear"), change("download_clear"))),
      line(L("Восстановление вкладок", "Tab restore"), d.restore ? L("Адреса вкладок сохраняются на диске", "Tab addresses are saved on disk") : L("Выключено", "Off"),
        button(d.restore ? L("Выключить", "Turn off") : L("Включить", "Turn on"), change("setting", "restore_session", d.restore ? "0" : "1"))),
      line(L("Поисковые запросы получает", "Search words go to"), d.search),
      line(L("Прокси", "Proxy"), d.proxy || L("Не задан: сайты видят ваш IP", "Not set: sites see your IP")),
      line(L("ИИ-помощник", "AI assistant"), d.ai ? L("Сообщения отправляются на ", "Messages are sent to ") + d.ai : L("Не настроен", "Not configured")),
      line("✔ " + L("Телеметрия RUSTERA", "RUSTERA telemetry"), L("Отсутствует. Движок WebView2 имеет собственные настройки Microsoft.", "None. The WebView2 engine has its own Microsoft settings.")),
    ]);
    if (d.restart) items.append(note(L("Перезапустите браузер, чтобы изменить блокировку.", "Restart the browser to apply blocking.")));
  });
  return sheet(pages.privacy.title(), items,
    note(L("Это сводка настроек браузера, а не проверка утечек в сети.", "This summarises browser settings; it does not test for network leaks.")));
});

page("notifications", "Уведомления", "Notifications", null, () => sheet(pages.notifications.title(),
  ...(log().length ? [...log()].reverse().map((n) => line(n.text, n.time)) : [note(L("Пока пусто", "Nothing here yet"))])));

const ERRORS = {
  limit: ["Не больше 24 кнопок", "No more than 24 buttons"],
  wrong: ["Неверный мастер-пароль", "Wrong master password"], short: ["Мастер-пароль короче 8 символов", "Master password is too short"],
  locked: ["Сначала разблокируйте хранилище паролей", "Unlock the password vault first"], nomatch: ["Для этой страницы нет сохранённого пароля (нужен HTTPS)", "No saved login for this page (HTTPS required)"],
  login: ["Проверьте адрес сайта и пароль", "Check the site and password"], https: ["Нужен HTTPS (HTTP разрешён только в локальной сети)", "HTTPS required (HTTP only on the local network)"],
  model: ["Укажите модель в настройках подключения", "Set a model in connection settings"], busy: ["Дождитесь ответа", "Wait for the reply"], empty: ["Заполните поле", "Fill in the field"],
  folder: ["Укажите полный путь к существующей папке", "Enter the full path of an existing folder"], file: ["Укажите полный путь к существующему файлу", "Enter the full path of an existing file"],
  host: ["Неверный адрес сервера", "Invalid host"], name: ["Недопустимое имя", "Invalid name"], port: ["Неверный порт", "Invalid port"], path: ["Недопустимый путь", "Invalid path"],
  changed: ["Файл изменён на диске. Закройте вкладку и откройте заново.", "The file changed on disk. Close and reopen it."], large: ["Файл больше 1 МБ", "File is larger than 1 MB"], binary: ["Это не текстовый файл UTF-8", "Not a UTF-8 text file"],
  exists: ["Уже существует", "Already exists"], sql: ["Введите SQL-запрос (команды с точкой запрещены)", "Enter SQL (dot commands are not allowed)"], token: ["Сохраните адрес и токен", "Save the address and token"],
  url: ["Неверный URL", "Invalid URL"], header: ["Заголовки: «Имя: значение»", "Headers must be 'Name: value'"], setting: ["Недопустимое значение настройки", "Invalid setting value"], backup: ["Это не папка резервной копии", "Not a backup folder"],
  command: ["Введите команду", "Enter a command"], message: ["Введите сообщение коммита", "Enter a commit message"], closed: ["Порт не открыт", "The port is not open"],
};

window.tools = {
  pages,
  errorText: (code) => (ERRORS[code] ? L(...ERRORS[code]) : null),
  build(name) { handlers = {}; outputs.length = 0; return pages[name].build(); },
  load(name) { if (pages[name].load) send(pages[name].load); },
  active() { handlers = {}; outputs.length = 0; },
  save() { if (saveCurrent) saveCurrent(); },
  data(kind, value) {
    // Results are kept even while another page is shown.
    if (kind === "output") return setOutput(value.panel, (value.ok ? "" : "⚠ ") + (window.tools.errorText(value.text) || value.text || L("Готово", "Done")));
    if (kind === "serial") mem.serial = (mem.serial + value).slice(-100000);
    if (handlers[kind]) handlers[kind](value);
  },
};
})();
