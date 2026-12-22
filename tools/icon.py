"""Draws the program's icon: assets/rustycursor.ico and assets/rustycursor-256.png. usage: python tools/icon.py"""

import struct
import zlib
from pathlib import Path

ARROW = [(0.34, 0.20), (0.34, 0.74), (0.465, 0.625), (0.55, 0.81), (0.645, 0.765), (0.56, 0.585), (0.73, 0.575)]


def inside(x, y, points):
    hit = False
    for (x1, y1), (x2, y2) in zip(points, points[1:] + points[:1]):
        if (y1 > y) != (y2 > y) and x < (x2 - x1) * (y - y1) / (y2 - y1) + x1:
            hit = not hit
    return hit


def tile(x, y, r=0.22, m=0.03):
    dx, dy = max(m + r - x, x - (1 - m - r), 0), max(m + r - y, y - (1 - m - r), 0)
    return dx * dx + dy * dy <= r * r


def png(n, s=4):
    rows = bytearray()
    for py in range(n):
        rows.append(0)
        for px in range(n):
            a = r = g = b = 0
            for k in range(s * s):
                x, y = (px + (k % s + 0.5) / s) / n, (py + (k // s + 0.5) / s) / n
                if tile(x, y):
                    c = (255, 255, 255) if inside(x, y, ARROW) else (int(236 - 40 * y), int(108 - 50 * y), int(56 - 26 * y))
                    a, r, g, b = a + 1, r + c[0], g + c[1], b + c[2]
            rows += bytes((r // a, g // a, b // a, a * 255 // (s * s))) if a else bytes(4)

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    head = struct.pack(">IIBBBBB", n, n, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(bytes(rows), 9)) + chunk(b"IEND", b"")


out = Path(__file__).resolve().parent.parent / "assets"
out.mkdir(exist_ok=True)
images = [(n, png(n)) for n in (16, 24, 32, 48, 64, 256)]
(out / "rustycursor-256.png").write_bytes(images[-1][1])
ico, at = struct.pack("<HHH", 0, 1, len(images)), 6 + 16 * len(images)
for n, data in images:
    ico += struct.pack("<BBBBHHII", n % 256, n % 256, 0, 0, 1, 32, len(data), at)
    at += len(data)
(out / "rustycursor.ico").write_bytes(ico + b"".join(d for _, d in images))
