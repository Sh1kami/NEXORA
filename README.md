# NEXORA

**Every step counts.**

Финансовый менеджер для ручного учёта игровых средств на серверах Majestic RP. Русский интерфейс, Windows x64, локальная база SQLite и опциональная синхронизация через Google Apps Script.

Откройте `Nexora.exe` из доступной для записи папки или запустите `Nexora-Setup.exe`, чтобы установить приложение для текущего пользователя. Введите сервер и внесите начальные остатки на счета. Порядок работы описан в [краткой инструкции](USER_GUIDE.md).

## Первый запуск

Выберите сервер Majestic RP и укажите игровой никнейм. [Список серверов Majestic RP](https://wiki.majestic-rp.ru/ru/posts/servery-gta-5-rp)

Сборка с настроенным Apps Script создаёт ключ при первом подключении и сохраняет его через Windows DPAPI. «Продолжить без облака» оставляет данные локально. Если адрес при сборке отсутствует, «Начать пользоваться» также открывает локальный профиль. Восстановление использует защищённый файл профиля и отдельный код.

Адрес API, очередь, конфликты и диагностика доступны в «Настройки» → «Данные и резервные копии» → «Расширенные технические настройки». [Развёртывание Apps Script](GOOGLE_SETUP.md)

## Сборка

Клиент использует Tauri 2, Svelte 5, TypeScript, CSS и Lucide. На Windows требуется Microsoft Edge WebView2 Runtime. Установщик проверяет его и запускает загрузчик Microsoft при необходимости. Для портативной программы Runtime должен быть установлен до запуска. [Требования Tauri](https://v2.tauri.app/start/prerequisites/) · [Документация Microsoft](https://learn.microsoft.com/microsoft-edge/webview2/concepts/distribution)

Установите Node.js 22, Rust stable, Visual Studio Build Tools и Inno Setup 6. Без параметра CloudEndpoint и переменной NEXORA_CLOUD_ENDPOINT новая сборка работает локально.

```powershell
npm --prefix ui ci
npm --prefix ui run check
npm --prefix ui run build
cargo test --locked --all-targets
node --test cloud/test/api.test.cjs
./packaging/build.ps1
```

Облачный URL передаётся сборке через -CloudEndpoint или NEXORA_CLOUD_ENDPOINT. Существующий профиль продолжает использовать сохранённый адрес. Каталоги данных и схема SQLite 19 сохранены. Портативная программа использует папку nexora-data рядом с EXE. Установленная версия открывает %LOCALAPPDATA%\Nexora.

## Локальный учёт

Данные каждого сервера хранятся отдельно. Счета, цели, перекуп, фарм, сверка, аналитика, достижения и виджеты доступны в локальном режиме. Для облачной регистрации, восстановления, публичных профилей и рейтингов подключите [развёртывание Google](GOOGLE_SETUP.md).

[Отчёт по V5](REPORT.md) · [Визуальная приёмка Tauri](TAURI_REVIEW/README.md) · [Техническое задание](NEXORA.md) · [Статус реализации](PROGRESS.md) · [Тесты и измерения](TESTING.md) · [Сборка](BUILD.md) · [Архитектура](ARCHITECTURE.md) · [Безопасность](SECURITY.md)
