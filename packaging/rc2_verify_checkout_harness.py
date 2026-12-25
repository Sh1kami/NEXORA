"""Verify exact committed RC2 harness bytes before running Windows QA.
Only the byte-identical raw blob or its complete LF-to-CRLF checkout transform
is accepted. No arbitrary normalization or checkout of another revision.
"""
import hashlib
import json
import subprocess
import sys
from pathlib import Path

REQUIRED = {
    "packaging/smoke_windows.py",
    "packaging/vexora_native_smoke.py",
    "packaging/vexora_native_smoke.mjs",
    "packaging/stable_native_user_smoke.py",
    "ui/tests/main-window-status-smoke.mjs",
}

def need(value, message):
    if not value:
        raise ValueError(message)

def verify_file(root, name, expected):
    def git(*args):
        return subprocess.check_output(["git", "-C", str(root), *args])
    need(name in REQUIRED, "Unexpected harness path")
    blob = git("rev-parse", "HEAD:" + name).decode("ascii").strip()
    need(blob == expected["blob"], "Exact committed harness blob differs: " + name)
    raw = git("cat-file", "blob", blob)
    need(0 < len(raw) <= 1_000_000 and b"\r" not in raw, "Invalid pinned LF-only harness: " + name)
    need(hashlib.sha256(raw).hexdigest() == expected["sha256"], "Exact raw Git harness SHA-256 differs: " + name)
    path = root.joinpath(*name.split("/"))
    need(path.is_file() and not path.is_symlink() and path.resolve().is_relative_to(root), "Unsafe harness path: " + name)
    need(path.stat().st_size <= len(raw) + raw.count(b"\n"), "Oversized working-tree harness: " + name)
    original = path.read_bytes()
    transformed = original != raw
    if transformed:
        need(original == raw.replace(b"\n", b"\r\n"), "Unexpected working-tree harness bytes: " + name)
        path.write_bytes(raw)
    need(hashlib.sha256(path.read_bytes()).hexdigest() == expected["sha256"], "Harness materialization differs: " + name)
    return transformed

def main():
    need(len(sys.argv) == 4, "Explicit checkout, pin and review paths required")
    root = Path(sys.argv[1]).resolve(strict=True)
    pins = json.loads(Path(sys.argv[2]).read_text(encoding="utf-8-sig"))
    review = json.loads(Path(sys.argv[3]).read_text(encoding="utf-8-sig"))
    def git(*args):
        return subprocess.check_output(["git", "-C", str(root), *args]).decode("ascii").strip()
    need(git("rev-parse", "HEAD") == review["candidate_source"], "Unexpected candidate commit")
    need(git("rev-parse", "HEAD^{tree}") == review["candidate_tree"], "Unexpected candidate tree")
    files = pins["native_harness"]["files"]
    need(set(files) == REQUIRED, "Incomplete pinned harness set")
    checkout = sum(verify_file(root, name, files[name]) for name in sorted(files))
    print(f"Exact raw Git SHA-256 verified for {len(files)} harnesses; {checkout} strict CRLF checkout transforms restored.")

if __name__ == "__main__":
    main()
