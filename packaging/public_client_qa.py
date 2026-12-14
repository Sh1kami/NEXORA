"""Sync the original published Windows client to a separate, authorized QA endpoint."""
import argparse
from contextlib import closing
import json
import os
from pathlib import Path
import socket
import sqlite3
import tempfile
import uuid
from live_update_windows import asset, check_cdp, node_ui, release, wait_until
from smoke_windows import Desktop, check, post_message


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    endpoint = os.environ["NEXORA_QA_ENDPOINT"]
    repository = Path(__file__).resolve().parent.parent
    assert endpoint != (repository / "cloud/endpoint.txt").read_text().strip()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=False)
    nickname = "NEXORA_QA_V053_" + uuid.uuid4().hex[:10]
    (output / "audit.json").write_text(json.dumps({"nickname": nickname,"version":"0.5.3"}), encoding="utf-8")
    os.environ["NEXORA_QA_NICK"] = nickname
    published = release("0.5.3")
    with Desktop() as desktop, tempfile.TemporaryDirectory(prefix="nexora-053-qa-", ignore_cleanup_errors=True) as folder:
        root = Path(folder)
        for name in ("Nexora.exe","update.exe","update-recovery.exe"):
            (root / name).write_bytes(asset(published,name))
        with socket.socket() as listener:
            listener.bind(("127.0.0.1",0))
            port = listener.getsockname()[1]
        with desktop.start(root/"Nexora.exe",environment={
                "LOCALAPPDATA": str(root/"appdata"),
                "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS":f"--remote-debugging-port={port}",
            }) as process:
            hwnd = wait_until(lambda:process.windows().get("NEXORA"),25,"Public 0.5.3 did not start")
            database = root/"nexora-data"/"ledger.sqlite3"
            wait_until(lambda:check_cdp(port),25,"Original WebView2 not available")
            node_ui(port,"stable-cloud","0.5.3",str(output))
            with closing(sqlite3.connect(database)) as db, db:
                db.execute("INSERT OR REPLACE INTO local_settings VALUES ('close_to_tray','0')")
                owner, = db.execute("SELECT owner FROM cloud_identity WHERE nickname=?",(nickname,)).fetchone()
            (output/"audit.json").write_text(json.dumps({"nickname":nickname,"owner":owner,"version":"0.5.3"}),encoding="utf-8")
            check(post_message(hwnd,0x0010,0,0))
            process.wait(8000)
    print("Published NEXORA 0.5.3 registered and synced an isolated QA profile.")


if __name__=="__main__":
    main()
