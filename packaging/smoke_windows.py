"""Run the packaged executables on a private Win32 desktop without switching input."""
import ctypes as c
from ctypes import wintypes as w
from contextlib import closing
import hashlib
from concurrent.futures import ThreadPoolExecutor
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

# Same synthetic, local-only fixture accepted by the RC5 native gate.
FIXTURE_PREFS = {
    "ui_locale": "ru", "active_server": "Phoenix", "profile_nickname": "Installer QA",
    "cloud_disabled": "1", "cloud_prompt_dismissed": "1",
    "updates_start": "0", "updates_background": "0", "close_to_tray": "0",
    "game_hotkey": "", "game_processes": "nexora-qa-never-game.exe", "ui_fx_enabled": "0",
}

kernel = c.WinDLL("kernel32", use_last_error=True)
user = c.WinDLL("user32", use_last_error=True)
psapi = c.WinDLL("psapi", use_last_error=True)
gdi = c.WinDLL("gdi32", use_last_error=True)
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
get_rect = bind(user, "GetWindowRect", w.BOOL, w.HWND, c.POINTER(w.RECT))
get_region = bind(user, "GetWindowRgn", c.c_int, w.HWND, w.HANDLE)
set_position = bind(user, "SetWindowPos", w.BOOL, w.HWND, w.HWND, c.c_int, c.c_int,
                    c.c_int, c.c_int, w.UINT)
create_region = bind(gdi, "CreateRectRgn", w.HANDLE, c.c_int, c.c_int, c.c_int, c.c_int)
region_contains = bind(gdi, "PtInRegion", w.BOOL, w.HANDLE, c.c_int, c.c_int)
delete_gdi = bind(gdi, "DeleteObject", w.BOOL, w.HANDLE)
set_thread_desktop = bind(user, "SetThreadDesktop", w.BOOL, w.HANDLE)
set_thread_dpi = bind(user, "SetThreadDpiAwarenessContext", w.HANDLE, w.HANDLE)
window_at = bind(user, "WindowFromPoint", w.HWND, w.POINT)
get_ancestor = bind(user, "GetAncestor", w.HWND, w.HWND, w.UINT)
create_window = bind(user, "CreateWindowExW", w.HWND, w.DWORD, w.LPCWSTR, w.LPCWSTR,
                     w.DWORD, c.c_int, c.c_int, c.c_int, c.c_int, w.HWND, w.HANDLE, w.HANDLE, c.c_void_p)
destroy_window = bind(user, "DestroyWindow", w.BOOL, w.HWND)
window_dc = bind(user, "GetDC", w.HANDLE, w.HWND)
release_dc = bind(user, "ReleaseDC", c.c_int, w.HWND, w.HANDLE)
fill_rect = bind(user, "FillRect", c.c_int, w.HANDLE, c.POINTER(w.RECT), w.HANDLE)
solid_brush = bind(gdi, "CreateSolidBrush", w.HANDLE, w.DWORD)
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
        if exe.name.lower() in {"nexora.exe", "update.exe", "update-recovery.exe"}:
            environment = {"WEBVIEW2_USER_DATA_FOLDER": str(exe.parent / ".qa-webview"), **(environment or {})}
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


def assert_auxiliary(hwnd):
    style = window_style(hwnd, -16)
    assert not style & (0x00C00000 | 0x00080000 | 0x00030000), hex(style)
    bounds = w.RECT()
    check(get_rect(hwnd, c.byref(bounds)))
    width, height = bounds.right - bounds.left, bounds.bottom - bounds.top
    assert width >= 200 and height >= 120, (width, height)
    region = create_region(0, 0, 0, 0)
    check(region)
    try:
        assert get_region(hwnd, region) > 1, "Missing native DWM/Win32 window clip"
        assert region_contains(region, width // 2, height // 2), "Center outside native clip"
        for x, y in ((1, 1), (width - 2, 1), (1, height - 2), (width - 2, height - 2)):
            assert not region_contains(region, x, y), (width, height, x, y)
    finally:
        delete_gdi(region)
    return width, height


MAIN_NATIVE_CAPTION = 0x00C00000 # WS_CAPTION (WS_BORDER | WS_DLGFRAME)
MAIN_NATIVE_THICKFRAME = 0x00040000
MAIN_DERIVED_WINDOWEDGE = 0x00000100
MAIN_NATIVE_EDGE_EX = 0x00000400 | 0x00000200 | 0x00020000 | 0x00000001
# WS_EX_CONTEXTHELP, WS_EX_CLIENTEDGE, WS_EX_STATICEDGE, WS_EX_DLGMODALFRAME.
# USER32 derives WINDOWEDGE from THICKFRAME (unless STATICEDGE is set);
# the metadata bit does not prove native paint. Keep the resizable flag and
# prove the actual window/client/DWM/visual frame instead of removing it.


def assert_main_no_native_caption(hwnd):
    style, exstyle = window_style(hwnd, -16), window_style(hwnd, -20)
    assert not style & MAIN_NATIVE_CAPTION, ("Second native caption style", hex(style))
    assert style & MAIN_NATIVE_THICKFRAME, ("Native resize frame style was removed", hex(style))
    assert not exstyle & MAIN_NATIVE_EDGE_EX, ("Unexpected native help/client/static/dialog edge", hex(style), hex(exstyle))


def assert_main_nc_rendering_disabled(hwnd):
    # DWMWA_NCRENDERING_ENABLED. Verify actual policy, not just the Win32
    # metadata bit or successful application of a DWM setter.
    dwm_get = bind(c.WinDLL("dwmapi"), "DwmGetWindowAttribute", c.c_long,
                   w.HWND, w.DWORD, c.c_void_p, w.DWORD)
    enabled = w.BOOL()
    hr = dwm_get(hwnd, 1, c.byref(enabled), c.sizeof(enabled))
    assert hr >= 0 and not bool(enabled.value), ("Native non-client rendering enabled/unverified", hr, enabled.value)


def assert_main_caption_rejection(hwnd):
    """Provoke caption/help/edge reinsertion on the disposable candidate only."""
    assert_main_no_native_caption(hwnd)
    set_style = bind(user, "SetWindowLongPtrW", c.c_ssize_t, w.HWND, c.c_int, c.c_ssize_t)
    # The app owns the target HWND. Keep all resize, system menu and min/max
    # capabilities in the original flags; request only the unwanted paint bits.
    for index, mask in ((-16, MAIN_NATIVE_CAPTION), (-20, MAIN_NATIVE_EDGE_EX | MAIN_DERIVED_WINDOWEDGE)):
        original = window_style(hwnd, index)
        c.set_last_error(0)
        previous = set_style(hwnd, index, original | mask)
        assert previous or not c.get_last_error(), (index, c.get_last_error())
        actual = window_style(hwnd, index)
        # Only USER32's derived resizable-edge metadata may differ. Every
        # other original capability (including all regular style bits) must
        # survive the attempted intervention exactly.
        allowed_delta = MAIN_DERIVED_WINDOWEDGE if index == -20 else 0
        assert (actual & ~allowed_delta) == (original & ~allowed_delta), (
            "Native chrome reinsertion was not rejected", index, hex(original), hex(actual))
    # Recalculate the actual frame and prove no inset/fake caption remains.
    check(set_position(hwnd,None,0,0,0,0,0x0020|0x0001|0x0002|0x0010|0x0004))
    assert_main_no_native_caption(hwnd)
    zoomed = bind(user, "IsZoomed", w.BOOL, w.HWND)
    if not zoomed(hwnd):
        # The intervention must not create real frame insets, clipped resize
        # edges or ghost native hit targets when restored.
        assert_main_rounded(hwnd)


def assert_main_caption_max_restore(hwnd):
    """Native maximize/restore retains controls and rejects decorated styles."""
    show = bind(user, "ShowWindowAsync", w.BOOL, w.HWND, c.c_int)
    zoomed = bind(user, "IsZoomed", w.BOOL, w.HWND)
    def wait_zoom(expected):
        for _ in range(100):
            if bool(zoomed(hwnd)) == expected: return
            time.sleep(.05)
        raise AssertionError(("Native maximize/restore did not converge",expected))
    try:
        check(show(hwnd,3)) # SW_MAXIMIZE
        wait_zoom(True)
        assert_main_caption_rejection(hwnd)
        assert bool(zoomed(hwnd)), "Caption rejection disturbed maximized state"
    finally:
        check(show(hwnd,9)) # SW_RESTORE
        wait_zoom(False)
    assert_main_caption_rejection(hwnd)


def assert_main_rounded(hwnd):
    # Do not reuse assert_auxiliary's style restrictions: the resizable main
    # window deliberately retains its native resize/snap behavior.
    previous = set_thread_dpi(c.c_void_p(-4))
    try:
        bounds = w.RECT()
        check(get_rect(hwnd, c.byref(bounds)))
        width, height = bounds.right-bounds.left, bounds.bottom-bounds.top
        client_rect = bind(user, "GetClientRect", w.BOOL, w.HWND, c.POINTER(w.RECT))
        client_to_screen = bind(user, "ClientToScreen", w.BOOL, w.HWND, c.POINTER(w.POINT))
        client, origin = w.RECT(), w.POINT(0,0)
        check(client_rect(hwnd,c.byref(client)))
        check(client_to_screen(hwnd,c.byref(origin)))
        assert (origin.x,origin.y,client.right-client.left,client.bottom-client.top)==(
            bounds.left,bounds.top,width,height), "Visible non-client shadow/resize strip remains"
        # Wry owns a direct WRY_WEBVIEW container. Its actual screen extent
        # must match the main client at the current native DPI too; a stale
        # inset child can reveal a second frame even with zero nonclient area.
        parent_for=bind(user,"GetParent",w.HWND,w.HWND)
        class_name=bind(user,"GetClassNameW",c.c_int,w.HWND,w.LPWSTR,c.c_int)
        enum_children=bind(user,"EnumChildWindows",w.BOOL,w.HWND,enum_callback,w.LPARAM)
        webviews=[]
        @enum_callback
        def collect_child(child,_):
            name=c.create_unicode_buffer(128)
            if parent_for(child)==hwnd and class_name(child,name,len(name)) and name.value=="WRY_WEBVIEW":
                webviews.append(child)
            return True
        enum_children(hwnd,collect_child,0)
        assert len(webviews)==1, ("Missing exact Wry child",len(webviews))
        child_box=w.RECT()
        check(get_rect(webviews[0],c.byref(child_box)))
        assert (child_box.left,child_box.top,child_box.right,child_box.bottom)==(
            bounds.left,bounds.top,bounds.right,bounds.bottom), "WebView child does not fill native client"
        assert_main_no_native_caption(hwnd)
        assert_main_nc_rendering_disabled(hwnd)
        hit_test = bind(user,"SendMessageTimeoutW",w.LPARAM,w.HWND,w.UINT,w.WPARAM,w.LPARAM,
                        w.UINT,w.UINT,c.POINTER(c.c_size_t))
        # Shadow-free Tao still exposes all four native resize edges.
        # WM_NCHITTEST queries only; never inject mouse input.
        for dx,dy,expected in ((1,height//2,10),(width-2,height//2,11),
                               (width//2,1,12),(width//2,height-2,15)):
            point=((bounds.top+dy)&0xffff)<<16|((bounds.left+dx)&0xffff)
            result=c.c_size_t()
            check(hit_test(hwnd,0x0084,0,point,0x0002,1000,c.byref(result)))
            assert result.value==expected, ("Broken resize hit test",expected,result.value)
        dpi_for_window = bind(user, "GetDpiForWindow", w.UINT, w.HWND)
        scale = (dpi_for_window(hwnd) or 96) / 96
        radius = 26 * scale
        # The visible custom title controls are WebView elements. A ghost
        # native close/help/min/max/system-menu target must not remain behind
        # them. Query interior points beyond the native resize margin.
        for dx in (round(38*scale), width-round(38*scale), width-round(80*scale), width-round(122*scale)):
            dy = round(22*scale)
            point=((bounds.top+dy)&0xffff)<<16|((bounds.left+dx)&0xffff)
            result=c.c_size_t()
            check(hit_test(hwnd,0x0084,0,point,0x0002,1000,c.byref(result)))
            assert result.value in (1,2), ("Ghost native title/control hit target", dx, dy, result.value)
        region = create_region(0,0,0,0)
        check(region)
        try:
            assert get_region(hwnd,region)>1, "Main window missing native rounded region"
            assert region_contains(region,width//2,height//2), "Center outside main region"
            assert region_contains(region,width//2,1), "Top straight resize edge clipped"
            assert region_contains(region,1,height//2), "Side straight resize edge clipped"
            # A circular 26 DIP quarter-arc crosses the diagonal near r*(1-1/sqrt(2)).
            diagonal = radius*(1-2**-.5)
            outside=max(1,int(diagonal)-2);inside=int(diagonal)+3
            for x,y in ((outside,outside),(width-1-outside,outside),
                        (outside,height-1-outside),(width-1-outside,height-1-outside)):
                assert not region_contains(region,x,y),(width,height,radius,x,y)
            for x,y in ((inside,inside),(width-1-inside,inside),
                        (inside,height-1-inside),(width-1-inside,height-1-inside)):
                assert region_contains(region,x,y),(width,height,radius,x,y)
        finally:
            delete_gdi(region)
    finally:
        if previous:set_thread_dpi(previous)


def verify_backdrops(desktop, hwnd):
    def test():
        check(set_thread_desktop(desktop.handle))
        set_thread_dpi(c.c_void_p(-4))
        bounds = w.RECT()
        check(get_rect(hwnd, c.byref(bounds)))
        width, height = bounds.right - bounds.left, bounds.bottom - bounds.top
        backdrop = create_window(0x08000080, "BUTTON", "", 0x90000000,
                                 bounds.left, bounds.top, width, height, None, None, None, None)
        check(backdrop)
        try:
            check(set_position(backdrop, hwnd, 0, 0, 0, 0, 0x0013))
            dc = window_dc(backdrop)
            check(dc)
            try:
                for colors in [(0xffffff,) * 4, (0,) * 4, (0x0055ff, 0x22bb55, 0xff6699, 0xf0bb33)]:
                    middle_x, middle_y = width // 2, height // 2
                    tiles = ((0, 0, middle_x, middle_y), (middle_x, 0, width, middle_y),
                             (0, middle_y, middle_x, height), (middle_x, middle_y, width, height))
                    for tile, color in zip(tiles, colors):
                        brush = solid_brush(color)
                        check(brush)
                        try:
                            check(fill_rect(dc, c.byref(w.RECT(*tile)), brush))
                        finally:
                            delete_gdi(brush)
                    for x, y in ((1, 1), (width - 2, 1), (1, height - 2), (width - 2, height - 2)):
                        target = window_at(w.POINT(bounds.left + x, bounds.top + y))
                        assert target == backdrop, (colors, x, y, target, backdrop)
                    center = window_at(w.POINT(bounds.left + middle_x, bounds.top + middle_y))
                    assert get_ancestor(center, 2) == hwnd, (hwnd, center)
            finally:
                release_dc(backdrop, dc)
        finally:
            destroy_window(backdrop)
    with ThreadPoolExecutor(max_workers=1) as executor:
        executor.submit(test).result(timeout=10)


def run_app(desktop, exe, widget_titles=(), click_through=None, environment=None, measure=True):
    started = time.perf_counter()
    with desktop.start(exe, environment=environment) as child:
        expected = {"NEXORA", *widget_titles}
        deadline = started + 15
        while True:
            windows = child.windows()
            if expected.issubset(windows):
                break
            if wait_process(child.process, 0) != 258:
                child.wait(1)
                raise RuntimeError(f"Application exited before showing {expected}")
            if time.perf_counter() >= deadline:
                raise RuntimeError(f"Expected {expected}, observed windows {list(windows)}")
            time.sleep(0.03)
        first_window = time.perf_counter() - started
        for title in widget_titles:
            assert_auxiliary(windows[title])
        if click_through:
            extended = window_style(windows[click_through], -20)
            assert extended & 0x0020  # WS_EX_TRANSPARENT
            assert extended & 0x0008  # WS_EX_TOPMOST
        if widget_titles:
            hwnd = windows[widget_titles[-1]]
            previous_dpi = set_thread_dpi(c.c_void_p(-4))
            check(previous_dpi)
            try:
                before = assert_auxiliary(hwnd)
                width, height = before
                dpi_for_window = bind(user, "GetDpiForWindow", w.UINT, w.HWND)
                dpi = dpi_for_window(hwnd)
                assert dpi > 0
                assert all(abs(a-b) <= 1 for a, b in zip(before, (round(340*dpi/96), round(230*dpi/96))))
                style = window_style(hwnd, -16)
                extended_style = window_style(hwnd, -20)
                assert not style & 0x00040000
                initial = w.RECT()
                check(get_rect(hwnd, c.byref(initial)))
                wanted = (width + 40, height + 20)
                check(set_position(hwnd, None, 0, 0, *wanted, 0x0016))
                returned = time.monotonic()
                samples = {}
                for milliseconds in (0, 100, 400, 1000, 2000):
                    remaining = returned + milliseconds / 1000 - time.monotonic()
                    if remaining > 0:
                        time.sleep(remaining)
                    bounds = w.RECT()
                    check(get_rect(hwnd, c.byref(bounds)))
                    actual = (bounds.right - bounds.left, bounds.bottom - bounds.top)
                    samples[milliseconds] = actual
                    if all(0 < n <= 32768 for n in (*before, *wanted, *actual, dpi)):
                        print(f"WIDGET_GEOMETRY owner=goals at_ms={milliseconds} dpi={dpi} before={width}x{height} requested={wanted[0]}x{wanted[1]} actual={actual[0]}x{actual[1]}", flush=True)
                    assert (bounds.left, bounds.top) == (initial.left, initial.top)
                    assert dpi_for_window(hwnd) == dpi
                    assert window_style(hwnd, -16) == style
                    assert window_style(hwnd, -20) == extended_style
                    if milliseconds in (400, 2000):
                        assert milliseconds-2 <= round((time.monotonic()-returned)*1000) <= milliseconds+250
                        assert assert_auxiliary(hwnd) == actual
                # Preserve the original 400ms condition and add the settled
                # 2s observation: actual RC4 and RC5 both enlarged.
                assert samples[400] == wanted
                assert samples[2000] == wanted
            finally:
                set_thread_dpi(previous_dpi)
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
        installed_profile = Path((environment or {}).get("LOCALAPPDATA", exe.parent)) / "Nexora" / "ledger.sqlite3"
        portable_profile = exe.parent / "nexora-data" / "ledger.sqlite3"
        database = installed_profile if (exe.parent / "nexora-installed").exists() else portable_profile
        if database.exists():
            try:
                with closing(sqlite3.connect(database)) as db, db:
                    db.execute("INSERT OR REPLACE INTO local_settings(key,value) VALUES('close_to_tray','0')")
            except sqlite3.DatabaseError:
                pass  # The corrupt / pre-migration fixtures deliberately lack these settings.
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
        db.executemany("INSERT OR REPLACE INTO local_settings(key,value) VALUES(?,?)",
                       {**FIXTURE_PREFS, "profile_nickname": "Upgrade profile", "ui_advanced": "1"}.items())
        db.execute("INSERT INTO accounts(id,server,name,available,balance) VALUES(?, ?, ?, 1, 500)",
                   (account, "Phoenix", "Bank"))
        db.execute("INSERT INTO entries(id,server,kind,amount,credit,date,category,comment) "
                   "VALUES(?, ?, 1, 500, ?, 0, '', '')", (str(uuid.uuid4()), "Phoenix", account))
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
    sql = Path(__file__).resolve().parent.parent / "src"
    account = str(uuid.uuid4())
    with closing(sqlite3.connect(database)) as db, db:
        scripts = ["schema.sql", *(f"schema_v{version}.sql" for version in range(2, 14))]
        for name in scripts:
            db.executescript((sql / name).read_text(encoding="utf-8"))
        db.executemany("INSERT OR REPLACE INTO local_settings(key,value) VALUES(?,?)", FIXTURE_PREFS.items())
        db.execute("INSERT INTO accounts(id,server,name,available,balance) VALUES(?, 'Phoenix', 'Bank', 1, 500)",
                   (account,))
        db.execute("INSERT INTO entries(id,server,kind,amount,credit,date,category,comment) "
                   "VALUES(?, 'Phoenix', 1, 500, ?, 0, '', '')", (str(uuid.uuid4()), account))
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
    def wait_for_widget(app):
        deadline = time.monotonic() + 12
        while time.monotonic() < deadline:
            windows = app.windows()
            assert "NEXORA · Игровой помощник" not in windows, "Automatic farm notice appeared"
            assert "NEXORA" not in windows, "Game launch opened the main window"
            if "NEXORA · Баланс" in windows:
                assert_auxiliary(windows["NEXORA · Баланс"])
                time.sleep(.7)
                assert "NEXORA · Игровой помощник" not in app.windows()
                return
            time.sleep(.1)
        raise RuntimeError(f"Game start did not show its widget: {list(app.windows())}")

    def wait_for_game_exit(app):
        deadline = time.monotonic() + 8
        while time.monotonic() < deadline:
            windows = app.windows()
            if "NEXORA · Баланс" not in windows and "NEXORA" not in windows:
                return
            time.sleep(.1)
        raise RuntimeError(f"Game exit did not restore widget visibility: {list(windows)}")

    with desktop.start(probe, "-n", "20", "127.0.0.1"):
        with desktop.start(exe, "--tray") as app:
            wait_for_widget(app)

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
        for _ in range(2):
            with desktop.start(probe, "-n", "20", "127.0.0.1"):
                wait_for_widget(app)
            wait_for_game_exit(app)
        return background


def fresh_ledger(temp):
    """Select the exact portable ledger, separately from the legal library.

    Fresh RC6 also creates legal-library.sqlite3 in the same directory.
    Reject missing ledger, unexpected databases, and reparse points rather
    than substituting an arbitrary database or relaxing the integrity checks.
    """
    import stat
    root = temp / "nexora-data"
    ledger = root / "ledger.sqlite3"
    legal = root / "legal-library.sqlite3"

    def ordinary(path, directory=False):
        info = path.lstat()
        expected = stat.S_ISDIR if directory else stat.S_ISREG
        return expected(info.st_mode) and not (
            getattr(info, "st_file_attributes", 0) & 0x400  # FILE_ATTRIBUTE_REPARSE_POINT
        )

    if not ordinary(root, directory=True) or not ordinary(ledger):
        raise RuntimeError("Fresh portable ledger is not an ordinary file")
    for database in root.rglob("*.sqlite3"):
        if database not in (ledger, legal) or not ordinary(database):
            raise RuntimeError("Unexpected database in fresh portable fixture")
    return ledger


def main():
    import argparse
    parser = argparse.ArgumentParser()
    parser.add_argument("--previous", type=Path, help="Directory with the preceding Nexora.exe and Nexora-Setup.exe")
    parser.add_argument("--dist", type=Path, default=Path(__file__).resolve().parent.parent / "dist")
    arguments = parser.parse_args()
    previous = arguments.previous.resolve() if arguments.previous else None
    dist = arguments.dist.resolve()
    with Desktop() as desktop, tempfile.TemporaryDirectory(prefix="nexora-smoke-", ignore_cleanup_errors=True) as folder:
        temp = Path(folder)
        exe = Path(shutil.copy2(dist / "Nexora.exe", temp))
        for name in ("update.exe", "update-recovery.exe"):
            shutil.copy2(dist / name, temp)
        main_window = run_app(desktop, exe)
        database = fresh_ledger(temp)
        if database.with_name("legal-library.sqlite3").exists():
            with closing(sqlite3.connect(database.with_name("legal-library.sqlite3").as_uri()+"?mode=ro", uri=True)) as library:
                assert library.execute("PRAGMA integrity_check").fetchone() == ("ok",)
                assert library.execute("SELECT 1 FROM sqlite_master WHERE type='table' AND name='documents'").fetchone() == (1,)
        with closing(sqlite3.connect(database.as_uri()+"?mode=rw", uri=True)) as db, db:
            assert db.execute("PRAGMA integrity_check").fetchone()[0] == "ok"
            schema = db.execute("PRAGMA user_version").fetchone()[0]
            assert schema == 21, "Current reviewed ledger schema differs"
            assert {row[0] for row in db.execute("SELECT name FROM sqlite_master WHERE type='table'")} >= {"accounts", "entries", "local_settings", "cloud_identity"}
            assert db.execute("SELECT COUNT(*) FROM cloud_identity").fetchone() == (0,)
            db.executemany("INSERT OR REPLACE INTO local_settings(key,value) VALUES(?,?)", FIXTURE_PREFS.items())
            config = dict(enabled=True, pinned=True, passthrough=False, background=True, outline=True, blur=None,
                          opacity=245, zoom=1.0, size=[340, 230], position=None)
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
