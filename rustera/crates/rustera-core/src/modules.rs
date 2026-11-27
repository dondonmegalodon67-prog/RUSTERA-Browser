//! Honest registry of the 60 planned modules.
//!
//! `Implemented` is reserved for modules whose whole scope exists and has been
//! checked in a Windows build.

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Status {
    Implemented,
    Partial,
    Planned,
}

impl Status {
    pub fn name(self) -> &'static str {
        match self {
            Status::Implemented => "Implemented",
            Status::Partial => "Partial",
            Status::Planned => "Planned",
        }
    }
}

pub struct Module {
    pub name: &'static str,
    pub status: Status,
    pub note: &'static str,
}

const fn partial(name: &'static str, note: &'static str) -> Module {
    Module {
        name,
        status: Status::Partial,
        note,
    }
}
const fn planned(name: &'static str) -> Module {
    Module {
        name,
        status: Status::Planned,
        note: "",
    }
}

pub const MODULES: [Module; 60] = [
    partial(
        "Browser Core",
        "Окно, вкладки, навигация, сохранение данных",
    ),
    partial("Chromium Engine", "WebView2 (Chromium) через wry"),
    partial(
        "Tab Manager",
        "Закрепление, перетаскивание, восстановление; без групп и окон",
    ),
    partial(
        "Profiles",
        "Запуск с --profile; без переключателя в интерфейсе",
    ),
    partial("Bookmarks", "Папки, панель, импорт и экспорт HTML"),
    partial("History", "Поиск, удаление, очистка за период"),
    partial(
        "Download Manager",
        "Список и папка; пауза через окно WebView2",
    ),
    partial(
        "AdBlock",
        "Блокировка доменов; без списков EasyList и косметических правил",
    ),
    partial(
        "Privacy Center",
        "Приватные вкладки, очистка данных, без телеметрии",
    ),
    partial(
        "Security Center",
        "Индикатор HTTPS; проверка TLS и SmartScreen движка",
    ),
    partial(
        "Password Manager",
        "DPAPI и мастер-пароль, импорт и экспорт CSV, заполнение по кнопке",
    ),
    partial("Browser Data Migration", "Только закладки в HTML"),
    partial(
        "VPN Center",
        "Запуск официальных WireGuard и OpenVPN, статус, прокси браузера",
    ),
    partial(
        "AI Assistant",
        "Свой OpenAI-совместимый сервис, вложения; без потокового ответа",
    ),
    planned("AI Plugin Manager"),
    partial(
        "Code Studio",
        "Дерево, редактор с подсветкой, поиск; без LSP и отладчика",
    ),
    partial(
        "Project Manager",
        "Список папок проектов, открытие в Code Studio",
    ),
    planned("Code Intelligence / LSP"),
    planned("Debugger / DAP"),
    partial(
        "Git Manager",
        "Статус, diff, журнал, ветки, add, commit, switch",
    ),
    partial(
        "Terminal",
        "Отдельные команды PowerShell и WSL; без интерактивной консоли",
    ),
    partial(
        "File Manager",
        "Просмотр, новая папка, переименование; без удаления и копирования",
    ),
    partial("USB Manager", "Список устройств"),
    partial(
        "Serial / COM Monitor",
        "Список портов, приём и отправка текста",
    ),
    partial("Developer Tools", "Chromium DevTools по F12"),
    planned("Web Development Preview"),
    partial(
        "Network Toolbox",
        "Ping, traceroute, DNS, ipconfig, внешний IP",
    ),
    partial(
        "API Studio",
        "HTTP-запросы, переменные, сохранение; без WebSocket",
    ),
    partial(
        "SSH Server Manager",
        "Список серверов, запуск OpenSSH в консоли",
    ),
    partial(
        "Docker Manager",
        "Контейнеры, образы, Compose, логи, запуск и остановка",
    ),
    partial(
        "Smart Home / Home Assistant",
        "Список устройств и переключение; без MQTT",
    ),
    partial(
        "System Monitor",
        "Сведения о системе и процессах по запросу",
    ),
    partial("Disk Toolbox", "Только чтение: тома и физические диски"),
    partial(
        "Database Studio",
        "SQLite через sqlite3.exe, по умолчанию только чтение",
    ),
    partial("Image Viewer", "Встроенный просмотр движка"),
    partial("Video Player", "Встроенное воспроизведение движка"),
    planned("Audio Tools"),
    partial("PDF Center", "Встроенный просмотрщик PDF движка"),
    planned("Document Center"),
    partial(
        "Archive Manager",
        "Список, распаковка в новую папку, создание ZIP",
    ),
    planned("3D Viewer"),
    planned("Automation Center"),
    partial("Notes & Tasks", "Локальные заметки и задачи"),
    planned("Clipboard Manager"),
    partial("Color & Design Tools", "Палитра, форматы цвета, контраст"),
    partial(
        "System Utilities",
        "Запуск стандартных инструментов Windows",
    ),
    partial(
        "Start Page",
        "Приветствие, поиск, часы, свои кнопки сайтов, 10 фонов и своя картинка",
    ),
    partial("Notification Center", "Журнал сообщений текущего запуска"),
    planned("Extension Center"),
    planned("Plugin SDK"),
    partial("Workspace Manager", "Сохранение и открытие наборов вкладок"),
    partial("Theme Studio", "Тема, акцент, фон, компактный режим"),
    partial("Performance Center", "Память процессов браузера по запросу"),
    partial(
        "Backup & Sync",
        "Локальная копия и восстановление; без синхронизации",
    ),
    partial(
        "Privacy Diagnostics",
        "Сводка настроек и данных; без сетевых тестов утечек",
    ),
    planned("Update Center"),
    partial("Portable Mode", "Файл portable.flag рядом с программой"),
    partial("Crash Recovery", "Восстановление вкладок после сбоя"),
    partial("Command Palette", "Ctrl+Shift+P: команды и все инструменты"),
    partial("Settings Center", "Основные настройки"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sixty_unique_modules_with_notes() {
        let names: std::collections::HashSet<_> = MODULES.iter().map(|m| m.name).collect();
        assert_eq!(names.len(), 60);
        assert!(MODULES
            .iter()
            .all(|m| (m.status == Status::Planned) == m.note.is_empty()));
    }
}
