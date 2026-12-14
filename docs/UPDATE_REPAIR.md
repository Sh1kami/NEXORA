# NEXORA Update Repair для Windows x64

## Когда нужен комплект

В публичных NEXORA 0.5.0 и 0.5.1-rc.1 обновлятор обращается к старому адресу `api.github.com/repos/Sh1kami/NEXORA_2/releases?per_page=30`. После переименования GitHub отвечает HTTP 301 и направляет клиента на `api.github.com/repositories/1493284579/releases`. Старый обновлятор останавливается на этом ответе. Установленная версия может применить локальный подписанный пакет через штатный `update-recovery.exe`. [Релиз 0.5.3](https://github.com/Sh1kami/NEXORA/releases/tag/v0.5.3) · [Перенаправления GitHub API](https://docs.github.com/en/rest/using-the-rest-api/best-practices-for-using-the-rest-api#follow-redirects)

## Однократное восстановление

1. Завершите NEXORA через меню значка в трее. Если ярлык сворачивает приложение, используйте команду выхода в трее.
2. Скачайте и распакуйте комплект в отдельную папку. В ней находятся `Update-Repair.ps1` и папка `signed-0.5.3`. Пакет использует исходные файлы опубликованной 0.5.3. [NEXORA Update Repair для Windows x64](https://github.com/Sh1kami/NEXORA/releases/tag/update-repair-0.5.3)
3. Откройте PowerShell в распакованной папке. Для стандартной установленной версии выполните:

   ```powershell
   .\Update-Repair.ps1
   ```

   Для Portable или нестандартной установки передайте папку с установленным `Nexora.exe`:

   ```powershell
   .\Update-Repair.ps1 -AppDirectory 'D:\Apps\NEXORA'
   ```

   Параметр `-NoRestart` оставляет приложение закрытым. Обёртка вызывает **установленный** компонент восстановления, который сначала проверяет Ed25519 и SHA-256, затем применяет обновление штатным способом и ведёт журнал отката. Подпись релиза охватывает пакет EXE и его манифест. Скрипт служит обёрткой запуска.

Если локальная политика PowerShell ограничивает запуск скриптов, выполните эти две команды из папки установленной NEXORA. Подставьте полный путь к папке подписанного пакета:

```powershell
.\update-recovery.exe --verify-package --package 'D:\Downloads\NEXORA-Update-Repair\signed-0.5.3' | Out-Host
.\update-recovery.exe --apply --package 'D:\Downloads\NEXORA-Update-Repair\signed-0.5.3' | Out-Host
```

Выполняйте вторую команду после результата `verified` с версией `0.5.3`. Для ремонта уже установленной 0.5.3 допишите `--repair` во второй команде. При результате с ошибкой сохраните установку в текущем виде и проверьте `.nexora-update\updater.log`.

После перехода откройте **Настройки → Обновления → Проверить обновления**. NEXORA 0.5.3 использует актуальный адрес `Sh1kami/NEXORA`. Сценарий обновляет только управляемые EXE. SQLite, профиль, настройки, фотографии и ключи остаются в папке данных. [Архитектура подписанных обновлений](../UPDATER.md) · [Протокол проверок](../TESTING.md)
