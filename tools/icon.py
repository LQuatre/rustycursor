"""Draws the program's icon: assets/rustycursor.svg, .ico and -256.png. usage: python tools/icon.py"""

import struct
import zlib
from pathlib import Path

ORANGE, INK = (0xFF, 0x5B, 0x1F), (0x14, 0x11, 0x0F)

# A pointer that also reads as the letter r, in thousandths of the picture's side.
MARK = [
    (310, 177), (303, 173), (296, 171), (288, 171), (280, 173), (273, 177), (268, 183), (264, 190), (262, 199),
    (262, 834), (265, 843), (270, 851), (278, 856), (287, 860), (408, 860), (417, 857), (424, 853), (429, 847),
    (433, 839), (434, 830), (434, 720), (437, 698), (442, 679), (449, 661), (459, 645), (474, 630), (486, 621),
    (502, 612), (516, 606), (537, 600), (746, 569), (756, 564), (762, 556), (766, 546), (767, 536), (763, 525),
    (755, 517),
]
LEFT, STEM, TOP, FOOT = 262, 434, 171, 860
RADIUS, MARGIN = 225, 30


def fitted(n):
    """The mark in parts of the side. In small sizes its stem and its ends lie on whole pixels, so they stay sharp."""

    def axis(a, b):
        if n > 64:
            return lambda v: v / 1000
        p, q = round(a * n / 1000), round(b * n / 1000)
        return lambda v: (p + (v - a) * (q - p) / (b - a)) / n

    fx, fy = axis(LEFT, STEM), axis(TOP, FOOT)
    return [(fx(x), fy(y)) for x, y in MARK]


def inside(x, y, points):
    hit = False
    for (x1, y1), (x2, y2) in zip(points, points[1:] + points[:1]):
        if (y1 > y) != (y2 > y) and x < (x2 - x1) * (y - y1) / (y2 - y1) + x1:
            hit = not hit
    return hit


def tile(x, y, m, r=RADIUS / 1000):
    dx, dy = max(m + r - x, x - (1 - m - r), 0), max(m + r - y, y - (1 - m - r), 0)
    return dx * dx + dy * dy <= r * r


def png(n):
    s, margin = (8, round(MARGIN * n / 1000) / n) if n <= 64 else (4, MARGIN / 1000)
    mark, rows = fitted(n), bytearray()
    for py in range(n):
        rows.append(0)
        for px in range(n):
            a = r = g = b = 0
            for k in range(s * s):
                x, y = (px + (k % s + 0.5) / s) / n, (py + (k // s + 0.5) / s) / n
                if tile(x, y, margin):
                    c = INK if inside(x, y, mark) else ORANGE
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
box = f'x="{MARGIN}" y="{MARGIN}" width="{1000 - 2 * MARGIN}" height="{1000 - 2 * MARGIN}" rx="{RADIUS}"'
path = "M" + "L".join(f"{x} {y}" for x, y in MARK) + "Z"
(out / "rustycursor.svg").write_text(
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1000 1000">'
    f'<rect {box} fill="#%02x%02x%02x"/><path d="{path}" fill="#%02x%02x%02x"/></svg>\n' % (*ORANGE, *INK),
    encoding="utf-8",
    newline="\n",
)
