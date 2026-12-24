"""Exercise real packaged NEXORA/VEXORA in isolated Windows hosted-runner fixtures.

Requires Windows, Node/playwright-core (npm --prefix ui ci), WebView2 and either
a SHA-pinned embedded-capable VEXORA build or --unbundled for missing-artifact QA.
Optional --standalone tests transfer of an existing synthetic RC4+ production fixture
(including durable appearance and onboarding preferences).
No user profile, game, real market operations, or external API credentials.
"""
from __future__ import annotations

import argparse
import hashlib
from contextlib import closing, contextmanager
import json
import os
import re
from pathlib import Path
import shutil
import socket
import sqlite3
import subprocess
import tempfile
import time
import urllib.request
import uuid

ROOT = Path(__file__).resolve().parent.parent
ARTIFACT_NAME = "VEXORA-0.1.0-Portable.exe"
STANDALONE_URL = "http://127.0.0.1:8765/"
FIXTURE_NAME = "Synthetic QA item: standalone handoff"
FIXTURE_TARGET = 7600
FIXTURE_PREFS = {"theme":"lagoon", "interface_mode":"advanced", "optical":"minimal",
                 "onboarding_completed":True, "ui_preferences_migrated":True}


def verified_standalone(source):
    path = source.resolve(strict=True)
    pin = json.loads((ROOT / "packaging/vexora-pin.json").read_text(encoding="utf-8"))
    assert path.name == ARTIFACT_NAME and path.is_file() and not source.is_symlink()
    assert path.stat().st_size == pin["size_bytes"], "Standalone artifact size differs from release pin"
    with path.open("rb") as stream:
        assert hashlib.file_digest(stream, "sha256").hexdigest() == pin["sha256"], "Standalone artifact SHA differs from release pin"
    return path


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *_args, **_kwargs):
        return None


LOCAL_OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect())


def standalone_request(path, method="GET", value=None):
    assert path.startswith("api/") and "://" not in path
    body = json.dumps(value).encode("utf-8") if value is not None else None
    request = urllib.request.Request(STANDALONE_URL + path, data=body, method=method,
                                     headers={"Content-Type":"application/json"})
    with LOCAL_OPENER.open(request, timeout=5) as response:
        data = response.read(2_000_001)
        assert len(data) <= 2_000_000
        return json.loads(data)


def assert_port_free():
    # Do not scan or send writes to an unrelated process. Standalone normally
    # binds 8765; if it is occupied in the disposable runner, fail safely.
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as listener:
        listener.setsockopt(socket.SOL_SOCKET, socket.SO_EXCLUSIVEADDRUSE, 1)
        try:
            listener.bind(("127.0.0.1", 8765))
        except OSError as exc:
            raise RuntimeError("QA standalone preferred port is occupied") from exc


def powershell_pids(script, environment=None):
    result = subprocess.run(
        ["pwsh", "-NoProfile", "-NonInteractive", "-Command", script],
        check=True, capture_output=True, text=True, timeout=20,
        env={**os.environ, **(environment or {})},
        creationflags=subprocess.CREATE_NO_WINDOW,
    )
    return [int(line) for line in result.stdout.splitlines() if line.strip().isdigit()]


def process_image(smoke, handle):
    query = smoke.bind(smoke.kernel, "QueryFullProcessImageNameW", smoke.w.BOOL,
                       smoke.w.HANDLE, smoke.w.DWORD, smoke.w.LPWSTR, smoke.c.POINTER(smoke.w.DWORD))
    image = smoke.c.create_unicode_buffer(32768)
    length = smoke.w.DWORD(len(image))
    if query(handle, 0, image, smoke.c.byref(length)):
        return Path(image.value).resolve()
    return None


def assert_standalone_listener(smoke, executable):
    pids = powershell_pids("""
        Get-NetTCPConnection -LocalAddress '127.0.0.1' -LocalPort 8765 -State Listen |
            ForEach-Object { $_.OwningProcess }
    """)
    assert len(pids) == 1, "Cannot identify isolated standalone listener"
    open_process = smoke.bind(smoke.kernel, "OpenProcess", smoke.w.HANDLE,
                              smoke.w.DWORD, smoke.w.BOOL, smoke.w.DWORD)
    handle = open_process(0x1000, False, pids[0])
    assert handle, "Cannot verify standalone listener owner"
    try:
        assert process_image(smoke, handle) == executable.resolve(), "Unrelated process on standalone QA port"
    finally:
        smoke.close_handle(handle)
    return pids[0]


def standalone_window(smoke, desktop, pid):
    found = []
    @smoke.enum_callback
    def collect(hwnd, _):
        owner = smoke.w.DWORD()
        smoke.pid_for_window(hwnd, smoke.c.byref(owner))
        if owner.value == pid and smoke.window_visible(hwnd):
            title = smoke.c.create_unicode_buffer(256)
            smoke.window_title(hwnd, title, len(title))
            if title.value == "VEXORA":
                found.append(hwnd)
        return True
    smoke.enumerate_windows(desktop.handle, collect, 0)
    return found[0] if len(found) == 1 else None


def standalone_pids(executable):
    # Filter to the exact disposable fixture executable, not other real apps.
    return powershell_pids("""
        Get-CimInstance Win32_Process -Filter "Name='VEXORA-0.1.0-Portable.exe'" |
          Where-Object { $_.ExecutablePath -and $_.ExecutablePath.Equals(
              $env:VEXORA_QA_TEST_EXE, [StringComparison]::OrdinalIgnoreCase) } |
          ForEach-Object { $_.ProcessId }
    """, {"VEXORA_QA_TEST_EXE": str(executable.resolve())})


def terminate_fixture_standalone(smoke, executable):
    open_process = smoke.bind(smoke.kernel, "OpenProcess", smoke.w.HANDLE,
                              smoke.w.DWORD, smoke.w.BOOL, smoke.w.DWORD)
    for pid in standalone_pids(executable):
        handle = open_process(0x00101001, False, pid)
        if handle:
            try:
                # Revalidate exact path on the same retained handle before
                # terminating a test process (defends against numeric PID reuse).
                if process_image(smoke, handle) == executable.resolve():
                    smoke.terminate(handle, 1)
                    smoke.wait_process(handle, 5000)
            finally:
                smoke.close_handle(handle)


def verify_fixture_api(fixture_id):
    items = standalone_request("api/catalog?server=Phoenix&q=" + fixture_id)
    watched = standalone_request("api/watchlist?server=Phoenix")
    preferences = standalone_request("api/settings")
    assert all(preferences.get(key) == value for key, value in FIXTURE_PREFS.items())
    assert any(row["item_id"] == fixture_id and row["name"] == FIXTURE_NAME and
               row["source"] == "manual" for row in items)
    assert any(row["item_id"] == fixture_id and row["enabled"] is True and
               row["target_price"] == FIXTURE_TARGET and row["strategy_id"] == "balanced" for row in watched)


def snapshot_database(database, fixture_id):
    # Read-only inspection of the original database created by the standalone
    # EXE; timestamped migrations and file identity must not be regenerated.
    with closing(sqlite3.connect(database.resolve(strict=True).as_uri() + "?mode=ro", uri=True, timeout=5)) as conn:
        assert conn.execute("PRAGMA integrity_check").fetchone() == ("ok",)
        assert conn.execute("SELECT value FROM meta WHERE key='mode'").fetchone() == ("production",)
        migrations = tuple(conn.execute("SELECT version,applied_at FROM schema_migrations ORDER BY version"))
        paper = tuple(conn.execute("SELECT version FROM paper_schema_version ORDER BY version"))
        item = conn.execute("SELECT server,item_id,name,category,variant,source FROM catalog "
                            "WHERE server='Phoenix' AND item_id=?", (fixture_id,)).fetchone()
        favorite = conn.execute("SELECT server,item_id,enabled,target_price,strategy_id,created_at FROM watchlist "
                                "WHERE server='Phoenix' AND item_id=?", (fixture_id,)).fetchone()
        assert item and item[2] == FIXTURE_NAME and item[-1] == "manual"
        assert favorite and favorite[2:5] == (1, FIXTURE_TARGET, "balanced")
        preferences = {key: json.loads(value) for key, value in conn.execute("SELECT key,value FROM settings")
                       if key in FIXTURE_PREFS}
        assert preferences == FIXTURE_PREFS
        assert migrations and paper
    stat = database.stat()
    return stat.st_dev, stat.st_ino, migrations, paper, item, favorite, preferences


def assert_instance_lock(database, held):
    import msvcrt
    with database.with_suffix(".desktop.lock").open("r+b") as stream:
        stream.seek(0)
        try:
            msvcrt.locking(stream.fileno(), msvcrt.LK_NBLCK, 1)
        except OSError:
            assert held, "VEXORA singleton lock was not released"
        else:
            msvcrt.locking(stream.fileno(), msvcrt.LK_UNLCK, 1)
            assert not held, "Active VEXORA singleton lock is not held"


def seed_standalone_fixture(fixture_id):
    status = standalone_request("api/status")
    assert status["mode"] == "production" and status["sources"]["live"] is False
    assert status["counts"]["catalog"] == 0, "Standalone profile was not isolated"
    result = standalone_request("api/import", "POST", {"kind":"catalog", "records":[{
        "server":"Phoenix", "item_id":fixture_id, "name":FIXTURE_NAME, "category":"QA", "variant":"test",
    }]})
    assert result["accepted"] == 1
    result = standalone_request("api/watchlist/" + fixture_id + "?server=Phoenix", "PUT",
                                {"enabled":True, "target_price":FIXTURE_TARGET, "strategy_id":"balanced"})
    assert result["item_id"] == fixture_id
    # RC4 stores user choices in production SQLite, not per-port browser storage.
    preferences = standalone_request("api/settings", "PATCH",
        {key:value for key,value in FIXTURE_PREFS.items() if key != "ui_preferences_migrated"})
    assert all(preferences.get(key) == value for key, value in FIXTURE_PREFS.items())
    verify_fixture_api(fixture_id)


def wait_for(predicate, timeout, message):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if predicate():
            return
        time.sleep(0.15)
    raise AssertionError(message)


def free_port() -> int:
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        return listener.getsockname()[1]


def closed_listener(url: str) -> bool:
    # URL is first validated by Node. Never connect to arbitrary network host.
    import urllib.parse
    target = urllib.parse.urlsplit(url)
    assert target.scheme == "http" and target.hostname == "127.0.0.1" and target.port
    try:
        with socket.create_connection(("127.0.0.1", target.port), timeout=0.5):
            return False
    except OSError:
        return True


def fresh_webview_profile(work, phase):
    """Browser process options belong to the WebView2 data folder.

    A recently closed application may leave its WebView2 browser alive. Never
    reuse a folder that could have been started without the new CDP arguments.
    Only the browser profile changes; NEXORA and VEXORA SQLite paths remain the
    same throughout all lifecycle and handoff assertions.
    """
    path = work / f"webview-{phase}-{uuid.uuid4().hex}"
    path.mkdir()
    return path


@contextmanager
def cdp_registry(port):
    """Use Microsoft WebView2's app-specific policy on the disposable runner.

    Elevated WebView2 150+ ignores environment and HKCU browser arguments
    (MicrosoftEdge/WebView2Feedback#5645). Use only this application's HKLM
    policy, keep debugging on loopback, and restore it even on test failure.
    """
    import winreg
    path = r"Software\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments"
    names = ("com.nexora.desktop", "Nexora.exe")
    access = winreg.KEY_READ | winreg.KEY_WRITE
    try:
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, path, 0, winreg.KEY_READ):
            existed = True
    except FileNotFoundError:
        existed = False
    try:
        with winreg.CreateKeyEx(winreg.HKEY_LOCAL_MACHINE, path, 0, access) as key:
            previous = {}
            changed = []
            try:
                for name in names:
                    try:
                        previous[name] = winreg.QueryValueEx(key, name)
                    except FileNotFoundError:
                        previous[name] = None
                    winreg.SetValueEx(key, name, 0, winreg.REG_SZ,
                        f"--remote-debugging-port={port} --remote-debugging-address=127.0.0.1")
                    changed.append(name)
                yield
            finally:
                for name in reversed(changed):
                    value = previous[name]
                    if value is None:
                        winreg.DeleteValue(key, name)
                    else:
                        winreg.SetValueEx(key, name, 0, value[1], value[0])
    finally:
        if not existed:
            try:
                winreg.DeleteKey(winreg.HKEY_LOCAL_MACHINE, path)
            except OSError:
                pass


def cdp_snapshot(smoke, process, profile, port):
    """Fixture-only diagnostic metadata; never emit the browser command line."""
    details = {"processAlive": smoke.wait_process(process.process, 0) == 258,
               "mainWindowPresent": "NEXORA" in process.windows(),
               "profilePopulated": any(profile.iterdir())}
    details["loopbackListener"] = not closed_listener(f"http://127.0.0.1:{port}/")
    script = """
        $profile = $env:VEXORA_QA_CDP_PROFILE
        $flag = '--remote-debugging-port=' + $env:VEXORA_QA_CDP_PORT
        $matched = @(Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" |
            Where-Object { $_.CommandLine -and $_.CommandLine.IndexOf(
                $profile, [StringComparison]::OrdinalIgnoreCase) -ge 0 })
        $portOwners = @(Get-NetTCPConnection -State Listen -LocalPort ([int]$env:VEXORA_QA_CDP_PORT) -ErrorAction SilentlyContinue |
            ForEach-Object { $_.OwningProcess })
        [ordered]@{
            fixtureWebviewProcesses = $matched.Count
            fixtureProcessesWithCdpFlag = @($matched | Where-Object {
                $_.CommandLine.IndexOf($flag, [StringComparison]::OrdinalIgnoreCase) -ge 0 }).Count
            fixtureOwnsListener = @($matched | Where-Object { $portOwners -contains $_.ProcessId }).Count -gt 0
        } | ConvertTo-Json -Compress
    """
    try:
        diagnostic = subprocess.run(
            ["pwsh", "-NoProfile", "-NonInteractive", "-Command", script],
            capture_output=True, encoding="utf-8", check=True, timeout=20,
            env={**os.environ, "VEXORA_QA_CDP_PROFILE": str(profile),
                 "VEXORA_QA_CDP_PORT": str(port)},
            creationflags=subprocess.CREATE_NO_WINDOW,
        )
        reported = json.loads(diagnostic.stdout)
        details.update({key: reported[key] for key in ("fixtureWebviewProcesses",
            "fixtureProcessesWithCdpFlag", "fixtureOwnsListener")})
    except (OSError, subprocess.SubprocessError, ValueError, KeyError):
        details["webviewProcessInspectionUnavailable"] = True
    return details


def inspect_sidecar_windows(smoke, desktop, temporary_root, *, allowed_standalone_pid=None):
    """Inspect only windows of the exact disposable sidecar executable."""
    query_image = smoke.bind(smoke.kernel, "QueryFullProcessImageNameW", smoke.w.BOOL,
                             smoke.w.HANDLE, smoke.w.DWORD, smoke.w.LPWSTR, smoke.c.POINTER(smoke.w.DWORD))
    open_process = smoke.bind(smoke.kernel, "OpenProcess", smoke.w.HANDLE, smoke.w.DWORD,
                              smoke.w.BOOL, smoke.w.DWORD)
    observed = []

    @smoke.enum_callback
    def collect(hwnd, _):
        if not smoke.window_visible(hwnd):
            return True
        pid = smoke.w.DWORD()
        smoke.pid_for_window(hwnd, smoke.c.byref(pid))
        if pid.value == allowed_standalone_pid:
            return True
        image = smoke.c.create_unicode_buffer(32768)
        length = smoke.w.DWORD(len(image))
        handle = open_process(0x1000, False, pid.value)
        path = None
        if handle:
            try:
                if query_image(handle, 0, image, smoke.c.byref(length)):
                    path = Path(image.value)
            finally:
                smoke.close_handle(handle)
        if (path and path.name.lower() == "vexora-0.1.0-portable.exe"
                and temporary_root.resolve() in path.resolve().parents):
            observed.append(pid.value)
        return True

    if not smoke.enumerate_windows(desktop.handle, collect, 0):
        raise RuntimeError("Fixture desktop inspection failed")
    return observed


def assert_ready_process_exits(smoke, probe):
    open_process = smoke.bind(smoke.kernel, "OpenProcess", smoke.w.HANDLE, smoke.w.DWORD,
                             smoke.w.BOOL, smoke.w.DWORD)
    handle = open_process(0x00100000, False, probe["pid"])  # SYNCHRONIZE
    if handle:
        try:
            assert smoke.wait_process(handle, 15_000) == 0, "Embedded VEXORA PID did not exit with NEXORA"
        finally:
            smoke.close_handle(handle)
    wait_for(lambda: closed_listener(probe["url"]), 10, "Embedded HTTP listener survived NEXORA exit")


def sidecar_processes(temporary_root):
    # Filter by the specific artifact name and our private fixture directory;
    # never enumerate or terminate unrelated installed VEXORA processes.
    script = """
    $prefix = $env:VEXORA_QA_SESSION_ROOT
    Get-CimInstance Win32_Process -Filter "Name='VEXORA-0.1.0-Portable.exe'" |
      Where-Object { $_.ExecutablePath -and $_.ExecutablePath.StartsWith($prefix,
                    [StringComparison]::OrdinalIgnoreCase) } |
      ForEach-Object { $_.ProcessId }
    """
    result = subprocess.run(
        ["pwsh", "-NoProfile", "-NonInteractive", "-Command", script],
        check=True, capture_output=True, text=True, timeout=15,
        env={**os.environ, "VEXORA_QA_SESSION_ROOT": str(temporary_root) + os.sep},
        creationflags=subprocess.CREATE_NO_WINDOW,
    )
    return [int(line) for line in result.stdout.splitlines() if line.strip().isdigit()]



def redact_diagnostics(raw, work):
    """Bound diagnostics and remove capabilities, secrets and ephemeral addresses."""
    text = raw[-12_288:].decode("utf-8", errors="replace")
    for key, value in os.environ.items():
        if len(value) >= 8 and re.search(r"TOKEN|SECRET|PASSWORD|SIGNING|PRIVATE.?KEY|AUTHORIZATION", key, re.I):
            text = text.replace(value, "[redacted]")
    text = re.sub(r"(?i)\b[0-9a-f]{64}\b", "[redacted-hex]", text)
    text = re.sub(r"(?i)Bearer[ \t]+[^\s,;]+", "Bearer [redacted]", text)
    text = re.sub(r"(?i)127\.0\.0\.1:\d+", "127.0.0.1:<port>", text)
    for path, label in ((work, "<QA>"), (ROOT, "<CHECKOUT>")):
        text = re.sub(re.escape(str(path)), label, text, flags=re.I)
    return text.strip()


def diagnostic_desktop(smoke, work, result, report_path, *, private):
    """Real Windows desktop + captured process stderr, with no external handles.

    A private Win32 desktop can lack Explorer's notification area. NEXORA
    creates a real tray icon as part of normal startup, so the default CI mode
    uses the disposable GitHub-hosted runner's interactive desktop. The old
    private desktop remains an explicit reproducible diagnostic mode.
    """
    import msvcrt
    c, w = smoke.c, smoke.w

    def name_of(handle):
        get_name = smoke.bind(smoke.user, "GetUserObjectInformationW", w.BOOL,
                              w.HANDLE, c.c_int, c.c_void_p, w.DWORD,
                              c.POINTER(w.DWORD))
        value = c.create_unicode_buffer(256)
        required = w.DWORD()
        smoke.check(get_name(handle, 2, value, c.sizeof(value), c.byref(required)))  # UOI_NAME
        return value.value

    class ExtendedStartup(c.Structure):
        _fields_ = [("startup", smoke.Startup), ("attributes", c.c_void_p)]

    class LoggedDesktop(smoke.Desktop):
        def __init__(self):
            self.phase = "desktop-setup"
            self.logs = []

        def __enter__(self):
            if private:
                super().__enter__()
                result["desktopMode"] = "private-debug"
            else:
                get_station = smoke.bind(smoke.user, "GetProcessWindowStation", w.HANDLE)
                get_desktop = smoke.bind(smoke.user, "GetThreadDesktop", w.HANDLE, w.DWORD)
                thread_id = smoke.bind(smoke.kernel, "GetCurrentThreadId", w.DWORD)
                self.handle = get_desktop(thread_id())
                smoke.check(self.handle)
                station, name = name_of(get_station()), name_of(self.handle)
                if station.casefold() != "winsta0" or name.casefold() != "default":
                    raise RuntimeError("Hosted runner is not on its interactive WinSta0/Default desktop")
                self.name = station + "\\" + name
                result["desktopMode"] = "hosted-interactive-default"
            # Merely report whether Explorer's own tray window exists. The
            # real app still performs normal tray initialization; no stubs.
            get_class = smoke.bind(smoke.user, "GetClassNameW", c.c_int, w.HWND, w.LPWSTR, c.c_int)
            shell_tray = False
            @smoke.enum_callback
            def check_tray(hwnd, _):
                nonlocal shell_tray
                name = c.create_unicode_buffer(256)
                if get_class(hwnd, name, len(name)) and name.value == "Shell_TrayWnd":
                    shell_tray = True
                return True
            smoke.enumerate_windows(self.handle, check_tray, 0)
            result["explorerTrayPresent"] = shell_tray
            report_path.write_text(json.dumps(result, indent=2), encoding="utf-8")
            return self

        def __exit__(self, exc_type, value, traceback):
            try:
                if exc_type:
                    result["failedPhase"] = self.phase
                    result["errorType"] = exc_type.__name__
                    diagnostics = []
                    for phase, executable, file in self.logs:
                        if file.exists():
                            with file.open("rb") as stream:
                                stream.seek(max(0, file.stat().st_size - 12_288))
                                detail = redact_diagnostics(stream.read(12_288), work)
                            if detail:
                                diagnostics.append({"phase": phase, "executable": executable,
                                                    "output": detail})
                                for line in detail.splitlines():
                                    print("native | " + line, flush=True)
                    result["nativeDiagnostics"] = diagnostics
                    result["failure"] = redact_diagnostics(str(value).encode("utf-8"), work)
                    report_path.write_text(json.dumps(result, indent=2), encoding="utf-8")
            finally:
                if private:
                    super().__exit__(exc_type, value, traceback)
                # GetThreadDesktop is borrowed in default mode; never close it.

        @contextmanager
        def start(self, exe, *args, environment=None):
            # This is the original Win32 process launch with narrowly inherited
            # stdin/stdout/stderr handles. GUI-subsystem Rust otherwise has no
            # stderr and a Tauri setup panic is reported only as exit code 101.
            env = {**os.environ, **(environment or {}), "RUST_BACKTRACE": "1"}
            # An absent variable lets the documented per-EXE policy supply arguments.
            env = {key: value for key, value in env.items() if value is not None}
            if exe.name.lower() == "nexora.exe":
                env["WEBVIEW2_USER_DATA_FOLDER"] = env.get("WEBVIEW2_USER_DATA_FOLDER", str(exe.parent / ".qa-webview"))
            log = work / f"native-{len(self.logs)}.log"
            self.logs.append((self.phase, exe.name, log))
            init = smoke.bind(smoke.kernel, "InitializeProcThreadAttributeList", w.BOOL,
                              c.c_void_p, w.DWORD, w.DWORD, c.POINTER(c.c_size_t))
            update = smoke.bind(smoke.kernel, "UpdateProcThreadAttribute", w.BOOL,
                                c.c_void_p, w.DWORD, c.c_size_t, c.c_void_p,
                                c.c_size_t, c.c_void_p, c.c_void_p)
            delete = smoke.bind(smoke.kernel, "DeleteProcThreadAttributeList", None, c.c_void_p)
            with log.open("wb", buffering=0) as output, open(os.devnull, "rb", buffering=0) as stdin:
                out_handle = msvcrt.get_osfhandle(output.fileno())
                in_handle = msvcrt.get_osfhandle(stdin.fileno())
                handles = (w.HANDLE * 2)(in_handle, out_handle)
                start = ExtendedStartup()
                start.startup.cb = c.sizeof(start)
                start.startup.desktop = self.name
                start.startup.flags = 0x100  # STARTF_USESTDHANDLES
                start.startup.stdin = in_handle
                start.startup.stdout = start.startup.stderr = out_handle
                length = c.c_size_t()
                init(None, 1, 0, c.byref(length))
                assert length.value
                attributes = c.create_string_buffer(length.value)
                smoke.check(init(attributes, 1, 0, c.byref(length)))
                start.attributes = c.cast(attributes, c.c_void_p)
                try:
                    os.set_handle_inheritable(in_handle, True)
                    os.set_handle_inheritable(out_handle, True)
                    smoke.check(update(attributes, 0, 0x00020002, handles, c.sizeof(handles), None, None))
                    command = c.create_unicode_buffer(subprocess.list2cmdline([str(exe), *args]))
                    block = c.create_unicode_buffer("\0".join(f"{key}={env[key]}"
                        for key in sorted(env, key=str.casefold)) + "\0\0")
                    process = smoke.ProcessInfo()
                    # EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT
                    smoke.check(smoke.create_process(str(exe), command, None, None, True,
                        0x00080400, block, str(exe.parent), c.byref(start.startup), c.byref(process)))
                finally:
                    os.set_handle_inheritable(in_handle, False)
                    os.set_handle_inheritable(out_handle, False)
                    delete(attributes)
                smoke.close_handle(process.thread)
                with smoke.Child(process, self.handle) as child:
                    yield child

    return LoggedDesktop()

def main():
    if (os.name != "nt" or os.environ.get("GITHUB_ACTIONS") != "true"
            or os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted"):
        raise RuntimeError("Run native VEXORA smoke only on a disposable hosted Windows runner")
    import smoke_windows as smoke

    parser = argparse.ArgumentParser()
    parser.add_argument("nexora_exe", type=Path)
    parser.add_argument("report", type=Path)
    parser.add_argument("--unbundled", action="store_true")
    parser.add_argument("--private-desktop", action="store_true", help="Diagnostic: reproduce startup on a private Win32 desktop")
    parser.add_argument("--standalone", type=Path, help="Exact SHA-pinned RC4+ portable VEXORA EXE")
    args = parser.parse_args()
    if args.unbundled and args.standalone:
        parser.error("--standalone requires a bundled NEXORA candidate")
    standalone_source = verified_standalone(args.standalone) if args.standalone else None
    candidate = args.nexora_exe.resolve(strict=True)
    report_path = args.report.resolve()
    report_path.parent.mkdir(parents=True, exist_ok=True)
    target = ROOT / "target"
    target.mkdir(exist_ok=True)
    result = {"bundled": not args.unbundled, "standaloneHandoffRequested": bool(standalone_source), "checks": {}}

    with tempfile.TemporaryDirectory(
        prefix="nexora-vexora-qa-", dir=target, ignore_cleanup_errors=True
    ) as folder, diagnostic_desktop(smoke, Path(folder), result, report_path,
                                     private=args.private_desktop) as desktop:
        work = Path(folder)
        app = work / "Nexora.exe"
        shutil.copy2(candidate, app)
        local = work / "local"
        temp = work / "temp"
        roaming = work / "roaming"
        for path in (local, temp, roaming):
            path.mkdir()
        environment = {
            "LOCALAPPDATA": str(local), "APPDATA": str(roaming),
            "TEMP": str(temp), "TMP": str(temp),
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS": "",
            "WEBVIEW2_PIPE_FOR_SCRIPT_DEBUGGER": "",
            "WEBVIEW2_WAIT_FOR_SCRIPT_DEBUGGER": "",
            "HTTP_PROXY": "http://127.0.0.1:1", "HTTPS_PROXY": "http://127.0.0.1:1",
            "ALL_PROXY": "http://127.0.0.1:1", "NO_PROXY": "localhost,127.0.0.1",
        }
        # First launch creates the real database schema. Seed only its private
        # copy, using NEXORA's existing test fixture and no cloud identity.
        desktop.phase = "fresh-nexora-startup"
        smoke.run_app(desktop, app, environment={**environment,
            "WEBVIEW2_USER_DATA_FOLDER": str(fresh_webview_profile(work, "initial"))}, measure=False)
        result["checks"]["fresh-nexora-startup"] = {"normalWindowAndExit": True}
        desktop.phase = "seed-nexora-fixture"
        database = work / "nexora-data" / "ledger.sqlite3"
        account, schema = smoke.seed_upgrade_state(database)
        with closing(sqlite3.connect(database)) as connection, connection:
            connection.executemany("INSERT OR REPLACE INTO local_settings(key,value) VALUES(?,?)", [
                ("ui_locale", "ru"), ("cloud_disabled", "1"), ("cloud_prompt_dismissed", "1"),
                ("updates_start", "0"), ("updates_background", "0"), ("close_to_tray", "0"),
                ("ui_advanced", "1"), ("game_hotkey", ""), ("game_processes", "nexora-qa-never-game.exe"),
            ])
        fixture_id = "qa-standalone-" + uuid.uuid4().hex if standalone_source else ""
        vexora_database = local / "VEXORA" / "vexora.sqlite3"
        baseline = None

        def direct_sidecar_diagnostic(verbatim):
            """Isolate the production EXE's path compatibility before testing NEXORA."""
            import secrets
            from urllib.parse import urlsplit
            session = work / ('direct-verbatim' if verbatim else 'direct-normal')
            session.mkdir()
            profile_local = session / 'local'
            profile_roaming = session / 'roaming'
            profile_local.mkdir()
            profile_roaming.mkdir()
            executable = session / ARTIFACT_NAME
            shutil.copy2(standalone_source, executable)
            verified_standalone(executable)
            ready, stop = session / 'ready.json', session / 'stop'
            token = secrets.token_hex(32)
            def native_path(path):
                value = str(path.absolute())
                if not verbatim or value.startswith('\\\\?\\'):
                    return value
                if value.startswith('\\\\'):
                    return '\\\\?\\UNC\\' + value[2:]
                return '\\\\?\\' + value
            keys = ('SystemRoot','WINDIR','LOCALAPPDATA','APPDATA','USERPROFILE','HOMEDRIVE',
                    'HOMEPATH','ProgramData','ProgramFiles','ProgramFiles(x86)','CommonProgramFiles',
                    'COMSPEC','PROCESSOR_ARCHITECTURE','NUMBER_OF_PROCESSORS','USERNAME')
            env = {k: os.environ[k] for k in keys if k in os.environ}
            env.update(LOCALAPPDATA=str(profile_local), APPDATA=str(profile_roaming),
                       PATH=str(Path(env['SystemRoot']) / 'System32'),
                       TEMP=native_path(session), TMP=native_path(session),
                       VEXORA_API_TOKEN=token, VEXORA_EMBED_PARENT_ORIGIN='http://tauri.localhost',
                       VEXORA_EMBED_PARENT_PID=str(os.getpid()))
            argv = [native_path(executable), '--embedded-core', '--ready-file', native_path(ready),
                    '--stop-file', native_path(stop)]
            command = ' '.join('"' + arg + '"' for arg in argv)
            info = {'verbatim':verbatim, 'ready':False, 'authorized':False, 'gracefulStop':False}
            child = None
            try:
                child = subprocess.Popen(command, executable=argv[0], cwd=native_path(session), env=env,
                                         creationflags=subprocess.CREATE_NO_WINDOW, close_fds=True,
                                         stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                deadline = time.monotonic() + 75
                while time.monotonic() < deadline:
                    if ready.is_file():
                        raw = ready.read_bytes()
                        meta = json.loads(raw)
                        url = urlsplit(meta['url'])
                        if (token.encode() in raw or meta.get('protocol') != 1 or
                            set(meta) != {'protocol','url','pid'} or url.scheme != 'http' or
                            url.hostname != '127.0.0.1' or not url.port or url.port <= 1023 or
                            url.path != '/' or url.query or url.fragment or url.username or url.password):
                            info['invalidReady'] = True
                            break
                        info['ready'] = True
                        from urllib.request import Request
                        with LOCAL_OPENER.open(Request(meta['url']+'api/status', headers={
                            'Authorization':'Bearer '+token}), timeout=5) as response:
                            status = json.load(response)
                            info['authorized'] = response.status == 200 and status['sources']['live'] is False
                        break
                    code = child.poll()
                    if code is not None:
                        info['exitCodeBeforeReady'] = code
                        break
                    time.sleep(0.1)
                else:
                    info['timeout'] = True
            except OSError as exc:
                info['errorType'] = type(exc).__name__
                info['winerror'] = getattr(exc, 'winerror', None)
                if hasattr(exc, 'code'):
                    info['httpCode'] = exc.code
            except (ValueError, KeyError, TypeError) as exc:
                info['errorType'] = type(exc).__name__
            finally:
                if child is not None:
                    if child.poll() is None:
                        stop.touch(exist_ok=True)
                        try:
                            info['exitCodeAfterStop'] = child.wait(20)
                            info['gracefulStop'] = info['exitCodeAfterStop'] == 0 and not ready.exists()
                        except subprocess.TimeoutExpired:
                            subprocess.run(['taskkill.exe','/PID',str(child.pid),'/T','/F'],
                                           stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,check=False)
                            child.wait(10)
                    if standalone_pids(executable):
                        terminate_fixture_standalone(smoke, executable)
                token = None
            return info

        if standalone_source:
            result['directSidecarDiagnostics'] = [direct_sidecar_diagnostic(v) for v in (False, True)]
            print('Direct sidecar diagnostics: ' + json.dumps(result['directSidecarDiagnostics']), flush=True)
            report_path.write_text(json.dumps(result, indent=2), encoding='utf-8')


        def run_stage(mode, standalone_pid=None):
            desktop.phase = mode
            port = free_port()
            profile = fresh_webview_profile(work, mode)
            env = {**environment, "WEBVIEW2_USER_DATA_FOLDER": str(profile),
                   "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS": None}
            with cdp_registry(port), desktop.start(app, environment=env) as process:
                def cdp_up():
                    if smoke.wait_process(process.process, 0) != 258:
                        process.wait(1)
                        raise RuntimeError("NEXORA exited before WebView2 CDP became available")
                    try:
                        with LOCAL_OPENER.open(f"http://127.0.0.1:{port}/json/version", timeout=1) as response:
                            raw = response.read(65_537)
                            if len(raw) > 65_536:
                                raise RuntimeError("Unexpected CDP response size")
                            version = json.loads(raw)
                    except (OSError, ValueError):
                        return False
                    from urllib.parse import urlsplit
                    websocket = urlsplit(version.get("webSocketDebuggerUrl", "") or "")
                    # Never let the automation client follow a remote debugger
                    # URL or attach to a non-CDP service.
                    if (websocket.scheme != "ws" or websocket.hostname not in ("127.0.0.1", "localhost")
                            or websocket.port != port or not websocket.path.startswith("/devtools/browser/")
                            or websocket.username or websocket.password or not version.get("Browser")):
                        raise RuntimeError("Expected a local WebView2 browser debugger endpoint")
                    return True
                try:
                    wait_for(cdp_up, 60, "WebView2 debugging port unavailable")
                except Exception:
                    details = cdp_snapshot(smoke, process, profile, port)
                    result.setdefault("cdpDiagnostics", {})[mode] = details
                    print("WebView2 CDP failure diagnostic: " + json.dumps(details), flush=True)
                    raise
                stage_report = work / f"{mode}.json"
                with subprocess.Popen(
                    ["node", str(Path(__file__).with_suffix(".mjs")), str(port), mode, str(temp), str(stage_report), fixture_id],
                    stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True, encoding="utf-8",
                    creationflags=subprocess.CREATE_NO_WINDOW,
                ) as check:
                    deadline = time.monotonic() + 300
                    try:
                        while check.poll() is None and time.monotonic() < deadline:
                            assert not inspect_sidecar_windows(smoke, desktop, temp, allowed_standalone_pid=standalone_pid), "VEXORA opened a separate native window"
                            time.sleep(0.25)
                        if check.poll() is None:
                            raise TimeoutError("VEXORA native UI test timeout")
                        assert check.returncode == 0, redact_diagnostics(check.stderr.read().encode("utf-8"), work)
                    finally:
                        if check.poll() is None:
                            check.kill()
                            check.wait(5)
                stage_data = json.loads(stage_report.read_text(encoding="utf-8"))
                stage_data["freshWebviewProfile"] = True
                probe = stage_data.pop("parentExitProbe", None)
                result["checks"][mode] = stage_data
                assert not inspect_sidecar_windows(smoke, desktop, temp, allowed_standalone_pid=standalone_pid), "VEXORA opened a separate native window"
                if baseline is not None and probe:
                    assert_instance_lock(vexora_database, True)
                    assert snapshot_database(vexora_database, fixture_id) == baseline
                if mode == "standalone-lock":
                    assert not sidecar_processes(temp), "Rejected embedded launch left a second worker"
                    assert not any(temp.glob("nexora-vexora-*/ready.json")), "Rejected embedded launch published readiness"
                hwnd = process.windows().get("NEXORA")
                assert hwnd, "NEXORA native window missing"
                if mode == "parent-loss":
                    # Only the process started above in a private test fixture.
                    # A force-close verifies JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE.
                    smoke.check(smoke.terminate(process.process, 1))
                    assert smoke.wait_process(process.process, 15_000) == 0
                else:
                    smoke.check(smoke.post_message(hwnd, 0x0010, 0, 0))  # WM_CLOSE
                    process.wait(20_000)
                if probe:
                    assert_ready_process_exits(smoke, probe)
                    wait_for(lambda: not sidecar_processes(temp), 20, "Sidecar wrapper or worker survived parent exit")
                    result["checks"][mode]["parentCleanup"] = True
                    if baseline is not None:
                        assert_instance_lock(vexora_database, False)
                        assert snapshot_database(vexora_database, fixture_id) == baseline
                        result["checks"][mode]["sameStandaloneDatabase"] = True
                        result["checks"][mode]["noMigrationOrReplacement"] = True
                result["checks"][mode]["noSeparateNativeWindow"] = True
            # Preserve the QA financial values and prove VEXORA didn't create
            # NEXORA ledger operations or cloud profile records.
            with closing(sqlite3.connect(database)) as connection:
                assert connection.execute("PRAGMA integrity_check").fetchone() == ("ok",)
                assert connection.execute("PRAGMA user_version").fetchone()[0] == schema
                assert connection.execute("SELECT balance FROM accounts WHERE id=?", (account,)).fetchone() == (500,)
                assert connection.execute("SELECT COUNT(*) FROM entries").fetchone() == (1,)
                assert connection.execute("SELECT COUNT(*) FROM cloud_identity").fetchone() == (0,)
            result["checks"][mode]["ledgerPreserved"] = True
            # Incrementally preserve only boolean QA results (no tokens,
            # actual dynamic ports or process arguments).
            report_path.write_text(json.dumps(result, indent=2), encoding="utf-8")

        if standalone_source:
            desktop.phase = "standalone-startup"
            assert_port_free()
            standalone_dir = work / "standalone"
            standalone_dir.mkdir()
            standalone_exe = standalone_dir / ARTIFACT_NAME
            shutil.copy2(standalone_source, standalone_exe)
            verified_standalone(standalone_exe)
            vexora_database.parent.mkdir(exist_ok=False)
            # Disposable fixture preferences only: close the GUI rather than
            # hiding in the tray. No standalone app settings on the real PC.
            (vexora_database.parent / "desktop.json").write_text(json.dumps({
                "minimize_to_tray":False, "windows_notifications":False,
            }), encoding="utf-8")
            standalone_env = {**environment, "WEBVIEW2_USER_DATA_FOLDER":str(fresh_webview_profile(work, "standalone")),
                              "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS":"", "VEXORA_DATA_DIR":"",
                              "VEXORA_DB_PATH":"", "VEXORA_DEMO":"0", "VEXORA_API_TOKEN":"",
                              "VEXORA_TELEGRAM_CONFIGURED":"0", "VEXORA_ALLOWED_HOSTS":""}
            try:
                with desktop.start(standalone_exe, environment=standalone_env) as running:
                    wait_for(lambda: not closed_listener(STANDALONE_URL), 90, "Standalone VEXORA did not listen")
                    pid = assert_standalone_listener(smoke, standalone_exe)
                    wait_for(lambda: bool(standalone_window(smoke, desktop, pid)), 45, "Standalone native window missing")
                    seed_standalone_fixture(fixture_id)
                    baseline = snapshot_database(vexora_database, fixture_id)
                    assert_instance_lock(vexora_database, True)
                    run_stage("standalone-lock", standalone_pid=pid)
                    desktop.phase = "standalone-close-and-handoff"
                    assert assert_standalone_listener(smoke, standalone_exe) == pid
                    verify_fixture_api(fixture_id)
                    assert snapshot_database(vexora_database, fixture_id) == baseline
                    assert_instance_lock(vexora_database, True)
                    hwnd = standalone_window(smoke, desktop, pid)
                    assert hwnd
                    smoke.check(smoke.post_message(hwnd, 0x0010, 0, 0))
                    running.wait(25_000)
                    wait_for(lambda: closed_listener(STANDALONE_URL), 15, "Standalone API did not exit")
                    wait_for(lambda: not standalone_pids(standalone_exe), 20, "Standalone process did not exit")
                    assert_instance_lock(vexora_database, False)
                    assert snapshot_database(vexora_database, fixture_id) == baseline
                    result["checks"]["standalone-lock"].update(standaloneRemainedHealthy=True,
                        existingProductionData=True, exclusiveLockReleased=True)
                    report_path.write_text(json.dumps(result, indent=2), encoding="utf-8")
            finally:
                if standalone_pids(standalone_exe):
                    terminate_fixture_standalone(smoke, standalone_exe)
            assert not standalone_pids(standalone_exe), "Standalone fixture process leak"

        for mode in (["unbundled"] if args.unbundled else ["lifecycle", "parent-loss"]):
            run_stage(mode)
        if baseline is not None:
            assert snapshot_database(vexora_database, fixture_id) == baseline
            assert result["checks"]["lifecycle"]["standaloneFixtureRead"]
            assert result["checks"]["parent-loss"]["standaloneFixtureRead"]
            assert result["checks"]["lifecycle"]["standalonePreferencesApplied"]
            assert result["checks"]["parent-loss"]["standalonePreferencesApplied"]
            result["standaloneHandoffVerified"] = True
            report_path.write_text(json.dumps(result, indent=2), encoding="utf-8")
    print("VEXORA native smoke passed: " + ", ".join(result["checks"]))


if __name__ == "__main__":
    main()
