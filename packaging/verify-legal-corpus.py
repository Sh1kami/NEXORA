"""Verify the exact compressed, complete offline catalogue in Nexora.exe."""
from __future__ import annotations

import hashlib
import mmap
import sys
import zlib
from pathlib import Path

CORPUS_LIMIT = 64_000_000
EXE_LIMIT = 120_000_000  # Existing RC13 signed updater limit; do not change.


def verify(corpus_path: Path, executable_path: Path, build_dir: Path) -> tuple[int, int, str]:
    if not 0 < corpus_path.stat().st_size <= CORPUS_LIMIT:
        raise ValueError("Offline legal catalogue size is invalid")
    raw = corpus_path.read_bytes()
    if not 0 < len(raw) <= CORPUS_LIMIT:
        raise ValueError("Offline legal catalogue size is invalid")
    if not 0 < executable_path.stat().st_size <= EXE_LIMIT:
        raise ValueError("Nexora.exe exceeds the signed updater size limit")
    # Cargo can retain output directories from older debug/release builds.
    # Require one exact generated gzip blob whose bounded decoded bytes equal
    # the independently prepared raw file AND whose bytes occur in this EXE.
    with executable_path.open("rb") as executable, mmap.mmap(
        executable.fileno(), 0, access=mmap.ACCESS_READ
    ) as image:
        for candidate in build_dir.glob("nexora-*/out/legal-corpus.json.gz"):
            if not 0 < candidate.stat().st_size <= CORPUS_LIMIT + 128_000:
                continue
            packed = candidate.read_bytes()
            if image.find(packed) < 0:
                continue
            try:
                decoder = zlib.decompressobj(16 + zlib.MAX_WBITS)
                decoded = decoder.decompress(packed, len(raw) + 1)
            except zlib.error:
                continue
            if (decoder.eof and not decoder.unconsumed_tail and not decoder.unused_data
                and decoded == raw):
                return len(raw), len(packed), hashlib.sha256(raw).hexdigest()
    raise ValueError("Exact compressed offline legal catalogue is missing or invalid in Nexora.exe")


def main() -> None:
    if len(sys.argv) != 4:
        raise SystemExit("Usage: verify-legal-corpus.py <raw-corpus> <Nexora.exe> <cargo-build-dir>")
    raw_size, packed_size, digest = verify(*(Path(arg) for arg in sys.argv[1:]))
    print(f"Offline catalogue verified: {raw_size} -> {packed_size} bytes; raw SHA256 {digest}")


if __name__ == "__main__":
    main()
