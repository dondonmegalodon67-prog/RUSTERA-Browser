# Статус 60 модулей

Implemented: 0, Partial: 48, Planned: 12.

Implemented присваивается только после проверки полного объёма модуля в сборке Windows.

| № | Модуль | Статус | Что есть |
|---|---|---|---|
| 01 | Browser Core | Partial | Окно, вкладки, навигация, сохранение данных |
| 02 | Chromium Engine | Partial | WebView2 (Chromium) через wry |
| 03 | Tab Manager | Partial | Закрепление, перетаскивание, восстановление; без групп и окон |
| 04 | Profiles | Partial | Запуск с --profile; без переключателя в интерфейсе |
| 05 | Bookmarks | Partial | Папки, панель, импорт и экспорт HTML |
| 06 | History | Partial | Поиск, удаление, очистка за период |
| 07 | Download Manager | Partial | Список и папка; пауза через окно WebView2 |
| 08 | AdBlock | Partial | Блокировка доменов; без списков EasyList и косметических правил |
| 09 | Privacy Center | Partial | Приватные вкладки, очистка данных, без телеметрии |
| 10 | Security Center | Partial | Индикатор HTTPS; проверка TLS и SmartScreen движка |
| 11 | Password Manager | Partial | DPAPI и мастер-пароль, импорт и экспорт CSV, заполнение по кнопке |
| 12 | Browser Data Migration | Partial | Только закладки в HTML |
| 13 | VPN Center | Partial | Запуск официальных WireGuard и OpenVPN, статус, прокси браузера |
| 14 | AI Assistant | Partial | Свой OpenAI-совместимый сервис, вложения; без потокового ответа |
| 15 | AI Plugin Manager | Planned |  |
| 16 | Code Studio | Partial | Дерево, редактор с подсветкой, поиск; без LSP и отладчика |
| 17 | Project Manager | Partial | Список папок проектов, открытие в Code Studio |
| 18 | Code Intelligence / LSP | Planned |  |
| 19 | Debugger / DAP | Planned |  |
| 20 | Git Manager | Partial | Статус, diff, журнал, ветки, add, commit, switch |
| 21 | Terminal | Partial | Отдельные команды PowerShell и WSL; без интерактивной консоли |
| 22 | File Manager | Partial | Просмотр, новая папка, переименование; без удаления и копирования |
| 23 | USB Manager | Partial | Список устройств |
| 24 | Serial / COM Monitor | Partial | Список портов, приём и отправка текста |
| 25 | Developer Tools | Partial | Chromium DevTools по F12 |
| 26 | Web Development Preview | Planned |  |
| 27 | Network Toolbox | Partial | Ping, traceroute, DNS, ipconfig, внешний IP |
| 28 | API Studio | Partial | HTTP-запросы, переменные, сохранение; без WebSocket |
| 29 | SSH Server Manager | Partial | Список серверов, запуск OpenSSH в консоли |
| 30 | Docker Manager | Partial | Контейнеры, образы, Compose, логи, запуск и остановка |
| 31 | Smart Home / Home Assistant | Partial | Список устройств и переключение; без MQTT |
| 32 | System Monitor | Partial | Сведения о системе и процессах по запросу |
| 33 | Disk Toolbox | Partial | Только чтение: тома и физические диски |
| 34 | Database Studio | Partial | SQLite через sqlite3.exe, по умолчанию только чтение |
| 35 | Image Viewer | Partial | Встроенный просмотр движка |
| 36 | Video Player | Partial | Встроенное воспроизведение движка |
| 37 | Audio Tools | Planned |  |
| 38 | PDF Center | Partial | Встроенный просмотрщик PDF движка |
| 39 | Document Center | Planned |  |
| 40 | Archive Manager | Partial | Список, распаковка в новую папку, создание ZIP |
| 41 | 3D Viewer | Planned |  |
| 42 | Automation Center | Planned |  |
| 43 | Notes & Tasks | Partial | Локальные заметки и задачи |
| 44 | Clipboard Manager | Planned |  |
| 45 | Color & Design Tools | Partial | Палитра, форматы цвета, контраст |
| 46 | System Utilities | Partial | Запуск стандартных инструментов Windows |
| 47 | Start Page | Partial | Приветствие, поиск, часы, свои кнопки сайтов, 10 фонов и своя картинка |
| 48 | Notification Center | Partial | Журнал сообщений текущего запуска |
| 49 | Extension Center | Planned |  |
| 50 | Plugin SDK | Planned |  |
| 51 | Workspace Manager | Partial | Сохранение и открытие наборов вкладок |
| 52 | Theme Studio | Partial | Тема, акцент, фон, компактный режим |
| 53 | Performance Center | Partial | Память процессов браузера по запросу |
| 54 | Backup & Sync | Partial | Локальная копия и восстановление; без синхронизации |
| 55 | Privacy Diagnostics | Partial | Сводка настроек и данных; без сетевых тестов утечек |
| 56 | Update Center | Planned |  |
| 57 | Portable Mode | Partial | Файл portable.flag рядом с программой |
| 58 | Crash Recovery | Partial | Восстановление вкладок после сбоя |
| 59 | Command Palette | Partial | Ctrl+Shift+P: команды и все инструменты |
| 60 | Settings Center | Partial | Основные настройки |
