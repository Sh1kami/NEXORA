# Сборка NEXORA для Windows

Нужны Node.js 22, Rust stable x64, Windows SDK или настроенный GNU toolchain, Inno Setup 6 и Microsoft Edge WebView2 Runtime для запуска. Cargo использует Tauri 2 и встраивает сборку Svelte в Nexora.exe. Сгенерированные файлы интерфейса и зависимости Node.js в репозиторий не входят. [Tauri](https://v2.tauri.app/start/prerequisites/)

```powershell
./packaging/build.ps1
Get-Content dist/SHA256SUMS.txt
python packaging/smoke_windows.py
python packaging/tauri_native_test.py
```

Варианты сборки

- По умолчанию используется x86_64-pc-windows-msvc. Для подготовленного GNU toolchain укажите -Target x86_64-pc-windows-gnu. Путь до Inno Setup можно передать через -Iscc.
- Локальная сборка по умолчанию встраивает рабочий URL из [cloud/endpoint.txt](../cloud/endpoint.txt). Для другого развёртывания передайте `-CloudEndpoint` или задайте `NEXORA_CLOUD_ENDPOINT` перед сборкой. [Развёртывание Apps Script](GOOGLE_SETUP.md)
- Установщик сохраняет прежний AppId и маркер установленного приложения. При отсутствии WebView2 он запускает подписанный загрузчик Microsoft. Портативной версии нужен готовый WebView2 Runtime. [Руководство Microsoft](https://learn.microsoft.com/microsoft-edge/webview2/concepts/distribution)
- Для проверки обновления передайте --previous с директорией, в которой лежат оба EXE предыдущей версии. Нативный тест создаёт отдельный рабочий стол Win32 и временные данные. [Проверка Windows](../packaging/smoke_windows.py) · [Проверка WebView2](../packaging/tauri_native_test.py)

[Windows x64 в GitHub Actions](../.github/workflows/windows.yml) читает переменную репозитория `NEXORA_CLOUD_ENDPOINT` и собирает артефакт `nexora-windows-x64`. Переменная находится в Settings → Secrets and variables → Actions → Variables.

## Переводы интерфейса

Ресурсы в [ui/src/i18n.ts](../ui/src/i18n.ts) идут в порядке `ru`, `uk`, `en`, `kk`. При добавлении строки укажите четыре значения и используйте `tr(locale, key)` из компонента. Проверка `npm --prefix ui run check` обнаруживает неполный набор переводов. Оставшиеся встроенные строки учтены в [PROGRESS.md](../PROGRESS.md).
