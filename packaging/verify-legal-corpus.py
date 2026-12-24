"""Prove the complete, lossless gzip catalogue is in the actual Nexora.exe."""
from __future__ import annotations

import hashlib
import mmap
import sys
import zlib
from pathlib import Path

CORPUS_LIMIT = 64_000_000
EXE_LIMIT = 120_000_000  # Existing RC13 signed updater limit; do not change.
MAX_PACKED = CORPUS_LIMIT + 128_000
MAX_CANDIDATES = 4096
CHUNK = 64 * 1024
MAGIC = b"\x1f\x8b\x08"


def exact_member(image: mmap.mmap, start: int, raw: bytes) -> int | None:
    """Decode a single gzip member directly from PE bytes, with strict caps.

    Compare output incrementally against the independent raw source; a mismatch,
    excess output, corrupt checksum or truncated member can never match. Bytes
    after the member belong to the executable, not the gzip stream.
    """
    decoder = zlib.decompressobj(16 + zlib.MAX_WBITS)
    end = min(len(image), start + MAX_PACKED)
    cursor, matched = start, 0
    try:
        while cursor < end:
            chunk = image[cursor:min(cursor + CHUNK, end)]
            # Keep output bounded by the independently prepared raw byte count.
            # A low per-chunk cap also stops zip bombs before allocating RAM.
            remaining = len(raw) - matched
            decoded = decoder.decompress(chunk, min(CHUNK, remaining + 1))
            if len(decoded) > remaining or decoded != raw[matched:matched + len(decoded)]:
                return None
            matched += len(decoded)
            if decoder.eof:
                consumed = cursor + len(chunk) - len(decoder.unused_data) - start
                return consumed if matched == len(raw) else None
            used = len(chunk) - len(decoder.unconsumed_tail)
            if used == 0 and not decoded:
                return None
            cursor += used
    except zlib.error:
        return None
    return None


def verify(corpus_path: Path, executable_path: Path, build_dir: Path | None = None) -> tuple[int, int, str]:
    if not 0 < corpus_path.stat().st_size <= CORPUS_LIMIT:
        raise ValueError("Offline legal catalogue size is invalid")
    raw = corpus_path.read_bytes()
    if not 0 < len(raw) <= CORPUS_LIMIT:
        raise ValueError("Offline legal catalogue size is invalid")
    size = executable_path.stat().st_size
    if not 0 < size <= EXE_LIMIT:
        raise ValueError("Nexora.exe exceeds the signed updater size limit")
    digest = hashlib.sha256(raw).hexdigest()
    # Cargo OUT_DIR location can differ for host/target build scripts. This
    # check reads the exact executable, independent of any stale/missing OUT_DIR.
    with executable_path.open("rb") as executable, mmap.mmap(
        executable.fileno(), 0, access=mmap.ACCESS_READ
    ) as image:
        start = 0
        count = 0
        while True:
            offset = image.find(MAGIC, start)
            if offset < 0:
                break
            count += 1
            if count > MAX_CANDIDATES:
                raise ValueError("Too many gzip headers in executable; catalogue verification refused")
            packed_size = exact_member(image, offset, raw)
            if packed_size is not None:
                print(f"Verified gzip member at executable offset {offset}; examined {count} header(s).")
                return len(raw), packed_size, digest
            start = offset + 1
    # Redacted diagnostics: no payload, credentials, or arbitrary path dump.
    candidates = []
    if build_dir is not None:
        directories = [build_dir, build_dir.parent.parent.parent / "release" / "build"]
        for directory in dict.fromkeys(directories):
            candidates.extend(path.stat().st_size for path in directory.glob("nexora-*/out/legal-corpus.json.gz")
                              if path.is_file())
    print(f"Catalogue verifier: executable={size} bytes, raw={len(raw)} bytes, raw SHA256={digest}, "
          f"gzip headers={count}, Cargo gzip sizes={candidates[:20]}", file=sys.stderr)
    raise ValueError("Exact compressed offline legal catalogue is missing or invalid in Nexora.exe")


def main() -> None:
    if len(sys.argv) != 4:
        raise SystemExit("Usage: verify-legal-corpus.py <raw-corpus> <Nexora.exe> <cargo-build-dir>")
    raw_size, packed_size, digest = verify(*(Path(arg) for arg in sys.argv[1:]))
    print(f"Offline catalogue verified: {raw_size} -> {packed_size} bytes; raw SHA256 {digest}")


if __name__ == "__main__":
    main()
