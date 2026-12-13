"""Run the packaged executables on a private Win32 desktop without switching input."""
import ctypes as c
from ctypes import wintypes as w
from contextlib import closing
import hashlib
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import tempfile
import time
import uuid
import winreg

kernel = c.WinDLL("kernel32", use_last_error=True)
user = c.WinDLL("user32", use_last_error=True)
psapi = c.WinDLL("psapi", use_last_error=True)
enum_callback = c.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)


class Startup(c.Structure):
    _fields_ = [
        ("cb", w.DWORD), ("reserved", w.LPWSTR), ("desktop", w.LPWSTR),
        ("title", w.LPWSTR),
        *[(name, w.DWORD) for name in ("x", "y", "width", "height", "cols", "rows", "fill", "flags")],
        ("show", w.WORD), ("length", w.WORD), ("data", c.c_void_p),
        ("stdin", w.HANDLE), ("stdout", w.HANDLE), ("stderr", w.HANDLE),
    ]


class ProcessInfo(c.Structure):
    _fields_ = [("process", w.HANDLE), ("thread", w.HANDLE), ("pid", w.DWORD), ("tid", w.DWORD)]


class Memory(c.Structure):
    _fields_ = [("cb", w.DWORD), ("faults", w.DWORD),
                *[(name, c.c_size_t) for name in ("peak", "working", "peak_pool", "pool",
                                                  "peak_npp", "npp", "page", "peak_page")]]


def bind(dll, name, result, *args):
    function = getattr(dll, name)
    function.restype, function.argtypes = result, args
    return function


create_desktop = bind(user, "CreateDesktopW", w.HANDLE, w.LPCWSTR, w.LPCWSTR, c.c_void_p,
                      w.DWORD, w.DWORD, c.c_void_p)
close_desktop = bind(user, "CloseDesktop", w.BOOL, w.HANDLE)
enumerate_windows = bind(user, "EnumDesktopWindows", w.BOOL, w.HANDLE, enum_callback, w.LPARAM)
pid_for_window = bind(user, "GetWindowThreadProcessId", w.DWORD, w.HWND, c.POINTER(w.DWORD))
window_title = bind(user, "GetWindowTextW", c.c_int, w.HWND, w.LPWSTR, c.c_int)
window_visible = bind(user, "IsWindowVisible", w.BOOL, w.HWND)
window_style = bind(user, "GetWindowLongPtrW", c.c_ssize_t, w.HWND, c.c_int)
post_message = bind(user, "PostMessageW", w.BOOL, w.HWND, w.UINT, w.WPARAM, w.LPARAM)
create_process = bind(kernel, "CreateProcessW", w.BOOL, w.LPCWSTR, w.LPWSTR, c.c_void_p,
                      c.c_void_p, w.BOOL, w.DWORD, c.c_void_p, w.LPCWSTR,
                      c.POINTER(Startup), c.POINTER(ProcessInfo))
wait_process = bind(kernel, "WaitForSingleObject", w.DWORD, w.HANDLE, w.DWORD)
close_handle = bind(kernel, "CloseHandle", w.BOOL, w.HANDLE)
terminate = bind(kernel, "TerminateProcess", w.BOOL, w.HANDLE, w.UINT)
exit_code = bind(kernel, "GetExitCodeProcess", w.BOOL, w.HANDLE, c.POINTER(w.DWORD))
memory = bind(psapi, "GetProcessMemoryInfo", w.BOOL, w.HANDLE, c.POINTER(Memory), w.DWORD)
process_times = bind(kernel, "GetProcessTimes", w.BOOL, w.HANDLE,
                     *[c.POINTER(w.FILETIME)] * 4)


def check(result):
    if not result:
        raise c.WinError(c.get_last_error())


class Desktop:
    def __enter__(self):
        self.name = f"NexoraSmoke-{uuid.uuid4().hex}"
        self.handle = create_desktop(self.name, None, None, 0, 0x01FF, None)
        check(self.handle)
        return self

    def __exit__(self, *_):
        close_desktop(self.handle)

    def start(self, exe, *args, environment=None):
        start = Startup()
        start.cb, start.desktop = c.sizeof(start), self.name
        command = c.create_unicode_buffer(subprocess.list2cmdline([str(exe), *args]))
        child = ProcessInfo()
        block = None
        flags = 0
        if environment:
            values = {**os.environ, **environment}
            block = c.create_unicode_buffer("\0".join(
                f"{key}={values[key]}" for key in sorted(values, key=str.casefold)
            ) + "\0\0")
            flags = 0x0400  # CREATE_UNICODE_ENVIRONMENT
        check(create_process(str(exe), command, None, None, False, flags, block, str(exe.parent),
                             c.byref(start), c.byref(child)))
        close_handle(child.thread)
        return Child(child, self.handle)


class Child:
    def __init__(self, child, desktop):
        self.process, self.pid, self.desktop = child.process, child.pid, desktop

    def __enter__(self):
        return self

    def __exit__(self, *_):
        if wait_process(self.process, 0) == 258:
            terminate(self.process, 1)
            wait_process(self.process, 5000)
        close_handle(self.process)

    def wait(self, timeout_ms):
        if wait_process(self.process, timeout_ms) != 0:
            raise TimeoutError(f"Application PID {self.pid} did not exit")
        result = w.DWORD()
        check(exit_code(self.process, c.byref(result)))
        if result.value:
            raise RuntimeError(f"Application PID {self.pid} exited with code {result.value}")

    def windows(self):
        windows = {}

        @enum_callback
        def collect(hwnd, _):
            pid = w.DWORD()
            pid_for_window(hwnd, c.byref(pid))
            if pid.value == self.pid and window_visible(hwnd):
                name = c.create_unicode_buffer(256)
                window_title(hwnd, name, len(name))
                windows[name.value] = hwnd
            return True

        enumerate_windows(self.desktop, collect, 0)
        return windows

    def sample(self):
        state = Memory()
        state.cb = c.sizeof(state)
        check(memory(self.process, c.byref(state), state.cb))
        created, ended, kernel_time, user_time = [w.FILETIME() for _ in range(4)]
        check(process_times(self.process, c.byref(created), c.byref(ended),
                            c.byref(kernel_time), c.byref(user_time)))
        return state.working / 2**20, sum(
            stamp.dwLowDateTime | stamp.dwHighDateTime << 32
            for stamp in (kernel_time, user_time)
        ) / 10_000_000


def run_app(desktop, exe, widget_titles=(), click_through=None, environment=None, measure=True):
    started = time.perf_counter()
    with desktop.start(exe, environment=environment) as child:
        expected = {"NEXORA", *widget_titles}
        deadline = started + 15
        while True:
            windows = child.windows()
            if expected.issubset(windows):
                break
            if time.perf_counter() >= deadline or wait_process(child.process, 0) != 258:
                raise RuntimeError(f"Expected {expected}, observed windows {list(windows)}")
            time.sleep(0.03)
        first_window = time.perf_counter() - started
        if click_through:
            extended = window_style(windows[click_through], -20)
            assert extended & 0x0020  # WS_EX_TRANSPARENT
            assert extended & 0x0008  # WS_EX_TOPMOST
        if measure:
            time.sleep(2)
            sample_started = time.perf_counter()
            _, cpu_before = child.sample()
            time.sleep(5)
            working_set, cpu_after = child.sample()
            elapsed = time.perf_counter() - sample_started
        else:
            working_set, _ = child.sample()
            cpu_before, cpu_after, elapsed = 0, 0, 1
        check(post_message(windows["NEXORA"], 0x0010, 0, 0))  # WM_CLOSE, private desktop only
        child.wait(5000)
    cpu_core_percent = (cpu_after - cpu_before) / elapsed * 100
    return {
        "first_windows_ms": round(first_window * 1000),
        "working_set_mib": round(working_set, 2),
        "idle_cpu_one_core_percent": round(cpu_core_percent, 3),
        "idle_cpu_total_percent": round(cpu_core_percent / (os.cpu_count() or 1), 3),
        "windows": sorted(expected),
    }


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def verify_installer(desktop, dist, temp, previous=None):
    key = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\NEXORA.Desktop_is1"
    for root in (winreg.HKEY_CURRENT_USER, winreg.HKEY_LOCAL_MACHINE):
        for view in (winreg.KEY_WOW64_32KEY, winreg.KEY_WOW64_64KEY):
            try:
                with winreg.OpenKey(root, key, access=winreg.KEY_READ | view):
                    raise RuntimeError("Existing installation detected. Installer verification skipped.")
            except FileNotFoundError:
                pass
    installed = temp / "installed"
    silent = ("/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART")
    def install(setup):
        with desktop.start(setup, *silent, "/SP-", "/NOICONS", f"/DIR={installed}") as child:
            child.wait(45000)

    profile = temp / "installed-localappdata"
    database = profile / "Nexora" / "ledger.sqlite3"
    environment = {"LOCALAPPDATA": str(profile)}
    install((previous or dist) / "Nexora-Setup.exe")
    try:
        if previous:
            assert sha256(installed / "Nexora.exe") == sha256(previous / "Nexora.exe")
            run_app(desktop, installed / "Nexora.exe", environment=environment, measure=False)
            baseline = seed_upgrade_state(database)
            install(dist / "Nexora-Setup.exe")
        assert (installed / "nexora-installed").exists()
        assert sha256(installed / "Nexora.exe") == sha256(dist / "Nexora.exe")
        run_app(desktop, installed / "Nexora.exe", environment=environment, measure=False)
        if previous:
            verify_upgrade_state(database, baseline)
        digest = sha256(database)
    finally:
        with desktop.start(installed / "unins000.exe", *silent) as child:
            child.wait(45000)
    assert sha256(database) == digest
    assert not (installed / "Nexora.exe").exists()
    assert not (installed / "nexora-installed").exists()


def seed_upgrade_state(database):
    account = str(uuid.uuid4())
    with closing(sqlite3.connect(database)) as db, db:
        version = db.execute("PRAGMA user_version").fetchone()[0]
        db.executemany("INSERT OR REPLACE INTO local_settings(key,value) VALUES(?,?)", [
            ("active_server", "QA upgrade"), ("profile_nickname", "Upgrade profile"),
            ("ui_advanced", "1"), ("game_hotkey", ""),
        ])
        db.execute("INSERT INTO accounts(id,server,name,available,balance) VALUES(?, ?, ?, 1, 500)",
                   (account, "QA upgrade", "Bank"))
        db.execute("INSERT INTO entries(id,server,kind,amount,credit,date,category,comment) "
                   "VALUES(?, ?, 1, 500, ?, 0, '', '')", (str(uuid.uuid4()), "QA upgrade", account))
    return account, version


def verify_upgrade_state(database, baseline):
    account, previous_schema = baseline
    with closing(sqlite3.connect(database)) as db:
        assert db.execute("PRAGMA integrity_check").fetchone()[0] == "ok"
        schema = db.execute("PRAGMA user_version").fetchone()[0]
        assert schema >= previous_schema
        assert db.execute("SELECT balance FROM accounts WHERE id=?", (account,)).fetchone() == (500,)
        assert db.execute("SELECT COUNT(*) FROM entries").fetchone() == (1,)
        assert db.execute("SELECT value FROM local_settings WHERE key='profile_nickname'").fetchone() == ("Upgrade profile",)
        assert db.execute("SELECT value FROM local_settings WHERE key='ui_advanced'").fetchone() == ("1",)
    if schema == previous_schema:
        return
    backup, = database.parent.glob(f"backups/before-v{previous_schema}-*.sqlite3")
    with closing(sqlite3.connect(backup)) as db:
        assert db.execute("PRAGMA user_version").fetchone() == (previous_schema,)
        assert db.execute("SELECT balance FROM accounts WHERE id=?", (account,)).fetchone() == (500,)


def verify_portable_upgrade(desktop, previous, dist, temp):
    directory = temp / "portable-upgrade"
    directory.mkdir()
    exe = Path(shutil.copy2(previous / "Nexora.exe", directory))
    run_app(desktop, exe, measure=False)
    database = directory / "nexora-data" / "ledger.sqlite3"
    baseline = seed_upgrade_state(database)
    shutil.copy2(dist / "Nexora.exe", exe)
    run_app(desktop, exe, measure=False)
    verify_upgrade_state(database, baseline)


def verify_corrupt_startup(desktop, dist, temp):
    directory = temp / "corrupt"
    storage = directory / "nexora-data"
    storage.mkdir(parents=True)
    database = storage / "ledger.sqlite3"
    original = b"Damaged SQLite smoke-test fixture"
    database.write_bytes(original)
    app = Path(shutil.copy2(dist / "Nexora.exe", directory))
    with desktop.start(app, "--tray") as child:
        deadline = time.monotonic() + 15
        while time.monotonic() < deadline:
            windows = child.windows()
            if "NEXORA" in windows:
                break
            time.sleep(0.05)
        else:
            raise RuntimeError("The recovery dialog did not open")
        assert database.read_bytes() == original
        check(post_message(windows["NEXORA"], 0x0010, 0, 0))
        child.wait(5000)
    assert database.read_bytes() == original


def verify_migration(desktop, dist, temp, schema):
    prior = temp / "legacy"
    storage = prior / "nexora-data"
    storage.mkdir(parents=True)
    database = storage / "ledger.sqlite3"
    sql = dist.parent / "src"
    account = str(uuid.uuid4())
    with closing(sqlite3.connect(database)) as db, db:
        scripts = ["schema.sql", *(f"schema_v{version}.sql" for version in range(2, 14))]
        for name in scripts:
            db.executescript((sql / name).read_text(encoding="utf-8"))
        db.execute("INSERT INTO accounts(id,server,name,available,balance) VALUES(?, 'QA', 'Bank', 1, 500)",
                   (account,))
        db.execute("INSERT INTO entries(id,server,kind,amount,credit,date,category,comment) "
                   "VALUES(?, 'QA', 1, 500, ?, 0, '', '')", (str(uuid.uuid4()), account))
    exe = Path(shutil.copy2(dist / "Nexora.exe", prior))
    run_app(desktop, exe, measure=False)
    backup, = storage.rglob("before-v13-*.sqlite3")
    for file, expected_version in ((database, schema), (backup, 13)):
        with closing(sqlite3.connect(file)) as db:
            assert db.execute("PRAGMA integrity_check").fetchone()[0] == "ok"
            assert db.execute("PRAGMA user_version").fetchone()[0] == expected_version
            assert db.execute("SELECT balance FROM accounts WHERE id=?", (account,)).fetchone()[0] == 500
            assert db.execute("SELECT COUNT(*) FROM entries").fetchone()[0] == 1


def verify_game_mode(desktop, exe, database):
    probe = exe.parent / f"nexora-game-probe-{uuid.uuid4().hex[:8]}.exe"
    shutil.copy2(Path(os.environ["SystemRoot"]) / "System32" / "ping.exe", probe)
    with closing(sqlite3.connect(database)) as db, db:
        db.executemany("INSERT OR REPLACE INTO local_settings(key,value) VALUES(?,?)", [
            ("game_processes", probe.name), ("game_widgets", "1"), ("game_hotkey", ""),
        ])
    with desktop.start(exe, "--tray") as app:
        time.sleep(2)
        assert "NEXORA" not in app.windows(), "main window is visible at tray startup"
        before = time.perf_counter()
        _, cpu_before = app.sample()
        time.sleep(5)
        working, cpu_after = app.sample()
        elapsed = time.perf_counter() - before
        background = {
            "working_set_mib": round(working, 2),
            "idle_cpu_total_percent": round((cpu_after - cpu_before) * 100 / elapsed / (os.cpu_count() or 1), 3),
        }
        with desktop.start(probe, "-n", "20", "127.0.0.1"):
            deadline = time.monotonic() + 12
            while time.monotonic() < deadline:
                windows = app.windows()
                if {"NEXORA · Игровой помощник", "NEXORA · Баланс"}.issubset(windows):
                    assert "NEXORA" not in windows, "game launch opened the main window"
                    break
                time.sleep(0.1)
            else:
                raise RuntimeError(f"Game start did not show its notice and widget: {list(windows)}")
        deadline = time.monotonic() + 8
        while time.monotonic() < deadline:
            windows = app.windows()
            if "NEXORA · Баланс" not in windows and "NEXORA" not in windows:
                return background
            time.sleep(0.1)
        raise RuntimeError(f"Game exit did not restore widget visibility: {list(windows)}")


def main():
    import argparse
    parser = argparse.ArgumentParser()
    parser.add_argument("--previous", type=Path, help="Directory with the preceding Nexora.exe and Nexora-Setup.exe")
    arguments = parser.parse_args()
    previous = arguments.previous.resolve() if arguments.previous else None
    dist = Path(__file__).resolve().parent.parent / "dist"
    with Desktop() as desktop, tempfile.TemporaryDirectory(prefix="nexora-smoke-") as folder:
        temp = Path(folder)
        exe = Path(shutil.copy2(dist / "Nexora.exe", temp))
        main_window = run_app(desktop, exe)
        database, = (temp / "nexora-data").rglob("*.sqlite3")
        with closing(sqlite3.connect(database)) as db, db:
            assert db.execute("PRAGMA integrity_check").fetchone()[0] == "ok"
            schema = db.execute("PRAGMA user_version").fetchone()[0]
            db.execute("INSERT INTO local_settings(key,value) VALUES('active_server','QA')")
            config = dict(enabled=True, pinned=True, passthrough=False, framed=True,
                          opacity=245, zoom=1.0, size=[400, 220], position=None)
            layout = [dict(config, passthrough=True), config]
            db.execute("INSERT OR REPLACE INTO local_settings(key,value) VALUES('widgets_layout',?)",
                       (json.dumps(layout),))
        widgets = run_app(desktop, exe, ("NEXORA · Баланс", "NEXORA · Цели"),
                          click_through="NEXORA · Баланс")
        background = verify_game_mode(desktop, exe, database)
        repeat = run_app(desktop, exe, ("NEXORA · Баланс", "NEXORA · Цели"))
        verify_installer(desktop, dist, temp, previous)
        if previous:
            verify_portable_upgrade(desktop, previous, dist, temp)
        verify_corrupt_startup(desktop, dist, temp)
        verify_migration(desktop, dist, temp, schema)
        print(json.dumps({
            "single_window": main_window, "tray_background": background, "with_widgets": widgets, "repeat_with_widgets": repeat,
            "portable_upgrade": "passed" if previous else "not requested",
            "installed_upgrade": "passed" if previous else "not requested",
            "corrupt_database_unmodified_on_startup": "passed",
            "sqlite_schema": schema, "isolated_install_uninstall": "passed",
            "tray_game_start_exit": "passed",
            "legacy_migration_and_backup": "passed",
        }, ensure_ascii=True, indent=2))


if __name__ == "__main__":
    main()
