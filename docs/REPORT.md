# NEXORA 0.3.0 — передача проекта

**Tauri 2 · Svelte 5 · TypeScript · CSS · Lucide · Rust · SQLite 19**

[Рабочая ветка](https://github.com/Sh1kami/NEXORA_2/tree/main) · [Резервная версия egui 0.2.0](https://github.com/Sh1kami/NEXORA_2/tree/backup/pre-tauri-v0.2.0)

| Материал | Ссылки |
| --- | --- |
| Запуск из распакованного архива | [Nexora.exe](../dist/Nexora.exe) · [Nexora-Setup.exe](../dist/Nexora-Setup.exe) · [SHA-256](../dist/SHA256SUMS.txt) |
| Первый запуск | [Нативный снимок Windows](../TAURI_REVIEW/windows/01-onboarding.png) · [Восстановление профиля](../TAURI_REVIEW/windows/02-recover-profile.png) |
| Сравнение и экраны | [Нативные кадры Tauri](../TAURI_REVIEW/README.md) · [Кадры Figma V5](../DESIGN_REVIEW/README.md) · [Дизайн-система](DESIGN.md) |
| Исходники | [Svelte](../ui/src) · [Rust-команды Tauri](../src/desktop) · [Финансовое ядро](../src/lib.rs) · [Конфигурация Tauri](../tauri.conf.json) |
| Облачная часть | [Apps Script](../cloud/Code.gs) · [Манифест](../cloud/appsscript.json) · [Подключение владельцем](GOOGLE_SETUP.md) |
| Запуск и сборка | [Инструкция](USER_GUIDE.md) · [Сборка Windows](BUILD.md) · [Тесты](../TESTING.md) · [Прогресс](../PROGRESS.md) |

## Что выполнено

- Первый запуск отделён от настроек. Пользователь выбирает сервер, вводит ник, начинает локальную работу или восстанавливает профиль из защищённого файла. Для настроенной облачной сборки ключ создаётся в Rust и сохраняется через DPAPI. [Интерфейс](../ui/src/Onboarding.svelte) · [Профиль](../src/cloud_profile.rs)
- Финансовые страницы и окна работают с прежним журналом. Большие суммы передаются в веб-интерфейс без потери разрядов. [Команды](../src/desktop/actions.rs) · [Форматирование сумм](../ui/src/api.ts)
- Обновлённый установщик использует прежний AppId и расположение SQLite. При необходимости устанавливается WebView2 через подписанный загрузчик Microsoft. [Установщик](../packaging/nexora.iss) · [Сценарий обновления](../packaging/smoke_windows.py)
- Нативные проверки открывают первый запуск, существующую базу, финансовые формы, виджет и быстрое меню на изолированном рабочем столе. [Результаты](../TESTING.md) · [Кадры](../TAURI_REVIEW/README.md)

Живое облако требует адреса развёртывания владельца. В предоставленной сборке новый профиль начинает в локальном режиме. Проверка физического нажатия Alt+N, запуска поверх GTA и переключения между мониторами с разным DPI остаётся отдельной частью приёмки. [План проверок](../PROGRESS.md)
