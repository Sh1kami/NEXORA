# Сборка Windows

Нужны Rust stable x64, C-компилятор и компилятор Windows-ресурсов для выбранной цели, Inno Setup 6. Скрипт `packaging/build.ps1` собирает оптимизированный клиент с зафиксированными зависимостями, извлекает версию из EXE и вызывает ISCC. По умолчанию используется `x86_64-pc-windows-msvc` с Windows SDK. Для настроенного GNU toolchain передайте `-Target x86_64-pc-windows-gnu` и при необходимости путь к ISCC через `-Iscc`.

Результаты в dist. Nexora.exe создаёт портативные данные рядом с собой. Установщик создаёт маркер установленного режима, который направляет данные в LOCALAPPDATA\Nexora. Удаление через установщик сохраняет эту папку. Проверяйте оба исполняемых файла по SHA256SUMS.txt.

Локальная сборка проверена с Rust 1.100.1 GNU, rust-lld, LLVM-MinGW (MSVCRT) и Inno Setup 6.7.4. Для GNU компилятор C и `x86_64-w64-mingw32-windres.exe` берутся из LLVM-MinGW. Иконка и версия компилируются в PE из `packaging/nexora.rc`.

```powershell
./packaging/build.ps1
Get-Content dist/SHA256SUMS.txt
python packaging/smoke_windows.py
```

GitHub Actions в [Windows x64](.github/workflows/windows.yml) собирает артефакт `nexora-windows-x64`. Скрипт нативной проверки запускает временные экземпляры на отдельном рабочем столе Win32 без переключения активного рабочего стола.

При сборке GNU с rust-lld можно указать полный путь до zig.exe в переменной NEXORA_ZIG_RC. Ресурс PE будет скомпилирован Zig перед линковкой.
