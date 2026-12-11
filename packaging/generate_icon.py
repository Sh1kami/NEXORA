"""Generate NEXORA's original window and installer mark."""
from pathlib import Path
from struct import pack
from zlib import compress, crc32

ROOT = Path(__file__).resolve().parent
SIZES = (16, 32, 48, 256)
BACKGROUND = (27, 27, 38)
PURPLE = (148, 117, 255)
LIGHT = (212, 196, 255)


def color_at(x, y):
    x_close = min(max(x, 0.2), 0.8)
    y_close = min(max(y, 0.2), 0.8)
    if (x-x_close)**2 + (y-y_close)**2 > 0.18**2:
        return (0, 0, 0, 0)
    stems = 0.25 <= y <= 0.75 and (0.27 <= x <= 0.38 or 0.62 <= x <= 0.73)
    diagonal = 0.30 <= x <= 0.70 and abs(y - (1.3*x-0.15)) <= 0.077
    if stems or diagonal:
        return (*(round(lo+(hi-lo)*(1-y)) for lo, hi in zip(PURPLE, LIGHT)), 255)
    return (*BACKGROUND, 255)


def rgba(size):
    pixels = bytearray()
    for row in range(size):
        for col in range(size):
            samples = [color_at((col+x)/size, (row+y)/size)
                       for x in (0.25, 0.75) for y in (0.25, 0.75)]
            filled = [sample for sample in samples if sample[3]]
            if filled:
                pixels.extend(round(sum(sample[channel] for sample in filled)/len(filled))
                              for channel in range(3))
                pixels.append(round(255 * len(filled) / len(samples)))
            else:
                pixels.extend((0, 0, 0, 0))
    return bytes(pixels)


def chunk(kind, data):
    return pack(">I", len(data)) + kind + data + pack(">I", crc32(kind+data))


def png(size, pixels):
    rows = b"".join(b"\0" + pixels[row*size*4:(row+1)*size*4] for row in range(size))
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)) + \
        chunk(b"IDAT", compress(rows)) + chunk(b"IEND", b"")


def main():
    (ROOT / "nexora.rgba").write_bytes(rgba(48))
    images = [png(size, rgba(size)) for size in SIZES]
    offset = 6 + 16 * len(SIZES)
    header = bytearray(pack("<HHH", 0, 1, len(SIZES)))
    for size, image in zip(SIZES, images):
        header.extend(pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(image), offset))
        offset += len(image)
    (ROOT / "nexora.ico").write_bytes(header + b"".join(images))


if __name__ == "__main__":
    main()
