"""Verify repeated Start menu launches without sending user input."""
from contextlib import closing
from pathlib import Path
import shutil
import sqlite3
import sys
import tempfile
import time

import smoke_windows as win


def await_state(callback):
    for _ in range(120):
        value = callback()
        if value:
            return value
        time.sleep(.1)
    raise AssertionError("Timed out waiting for the NEXORA window")


def main():
    source = Path(sys.argv[1]).resolve()
    with win.Desktop() as desktop, tempfile.TemporaryDirectory(prefix="nexora-start-qa-", ignore_cleanup_errors=True) as tmp:
        root = Path(tmp)
        exe = Path(shutil.copy2(source, root))
        win.run_app(desktop, exe, measure=False)
        database = root / "nexora-data" / "ledger.sqlite3"
        win.seed_upgrade_state(database)
        with closing(sqlite3.connect(database)) as db, db:
            db.execute("DELETE FROM local_settings WHERE key='close_to_tray'")
        with desktop.start(exe) as original:
            hwnd = await_state(lambda: original.windows().get("NEXORA"))
            for _ in range(2):
                win.check(win.post_message(hwnd, 16, 0, 0))
                await_state(lambda: "NEXORA" not in original.windows())
                with desktop.start(exe) as next_process:
                    next_process.wait(7000)
                assert await_state(lambda: original.windows().get("NEXORA")) == hwnd
            with closing(sqlite3.connect(database)) as db, db:
                db.execute("INSERT OR REPLACE INTO local_settings(key,value) VALUES('close_to_tray','0')")
            win.check(win.post_message(hwnd, 16, 0, 0))
            original.wait(7000)
    print("PASS default tray close and repeated launcher activation")


if __name__ == "__main__":
    main()
