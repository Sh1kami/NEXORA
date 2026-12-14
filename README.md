<div align="center">
  <img src="packaging/nexora.ico" width="64" height="64" alt="">
  <h1>NEXORA</h1>
  <p><strong>Every step counts.</strong></p>
  <p>Финансовый помощник для Majestic RP · Windows x64</p>
  <p><a href="https://github.com/Sh1kami/NEXORA/releases/latest">Скачать</a> · <a href="docs/USER_GUIDE.md">Руководство</a> · <a href="CHANGELOG.md">Что нового</a></p>
</div>

![Расширенный режим NEXORA](WINDOWS_REVIEW/25-mode-advanced.png)

NEXORA помогает сверять баланс, копить на цели, вести партии перекупа и понимать, сколько зарабатывает игровая сессия. Простой режим оставляет под рукой баланс и быстрые операции. Расширенный режим показывает счета, графики, склад и историю.

## Скачать и запустить

| Вариант | Для чего |
| --- | --- |
| [Nexora-Setup.exe](https://github.com/Sh1kami/NEXORA/releases/latest/download/Nexora-Setup.exe) | Установка для текущего пользователя, ярлык в «Пуске» и автоматические обновления |
| [Nexora.exe](https://github.com/Sh1kami/NEXORA/releases/latest/download/Nexora.exe) | Портативный запуск из папки с правом записи. Для автообновлений положите рядом `update.exe` и `update-recovery.exe` из того же выпуска |

Выберите сервер Majestic RP, укажите никнейм и внесите начальный баланс. Данные можно хранить локально или синхронизировать через профиль NEXORA. Установленная версия использует `%LOCALAPPDATA%\Nexora`, портативная — папку `nexora-data` рядом с программой. [Локальный режим и резервные копии](docs/USER_GUIDE.md) · [Настройка Apps Script](docs/GOOGLE_SETUP.md)

## Что изменилось в 0.5.3

- Поиск Windows, ярлык в «Пуске» и предложение закрепить приложение после установки.
- Четыре палитры, однотонный или градиентный фон и настройка прозрачности в разделе «Внешний вид».
- Сворачивание в трей, восстановление через Alt+N вне игры и синхронный флажок закрытого виджета.
- Смена никнейма в настройках и явный выбор сервера при первом запуске. Смена облачного ника требует обновления Apps Script.

[Настройки с палитрой «Полночный океан» и непрозрачным фоном](WINDOWS_REVIEW/settings-ocean-opaque.png)

## Разработка

Клиент использует Rust, Tauri 2, Svelte 5, TypeScript и SQLite. Windows-клиенту требуется Microsoft Edge WebView2 Runtime. [Сборка](docs/BUILD.md) · [Архитектура](docs/ARCHITECTURE.md) · [Безопасность](docs/SECURITY.md) · [Тестирование](TESTING.md) · [Ход разработки](PROGRESS.md) · [Подписанные обновления](UPDATER.md)

В ветке разработки добавлена копия доступа к профилю на личном Google Диске. Для включения нужен настольный OAuth-клиент. [Настройка Google](docs/GOOGLE_SETUP.md#копия-доступа-к-профилю-в-личном-google-drive)
