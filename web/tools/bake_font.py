#!/usr/bin/env python3
"""Bake the faces the web crate draws text with.

Writes web/src/font/atlas.bin, one byte a texel: a signed distance field of
every glyph, 128 on its outline and brighter inside. Writes
web/src/font/metrics.rs, which says where each glyph is in it and how far the
pen moves on. Needs Pillow and the Noto Sans files (SIL Open Font License;
see web/src/font/OFL.txt). Run it from anywhere, with the directory the fonts
are in if that is not /usr/share/fonts/noto:

    python3 web/tools/bake_font.py [font-dir]

The output is checked in, so the build needs neither Python nor the fonts.
"""

import string
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

FONTS = Path(sys.argv[1] if len(sys.argv) > 1 else "/usr/share/fonts/noto")
OUT = Path(__file__).resolve().parent.parent / "src" / "font"

ASCII = "".join(chr(c) for c in range(32, 127))
# name, file, texels to the em, glyphs
FACES = [
    ("TEXT", "NotoSans-Regular.ttf", 40, ASCII),
    ("BOLD", "NotoSans-Bold.ttf", 40, ASCII),
    ("TITLE", "NotoSans-CondensedBlack.ttf", 64, string.ascii_uppercase),
]
# How far from an outline the field reaches, in texels, and how many times
# finer than the atlas a glyph is drawn to measure it.
SPREAD = 5
FINE = 4
ATLAS_W = 1024
INF = 1e20


def edt_1d(f, n):
    """Felzenszwalb and Huttenlocher's squared distance transform of a row."""
    d = [0.0] * n
    v = [0] * n
    z = [0.0] * (n + 1)
    k = 0
    z[0], z[1] = -INF, INF
    for q in range(1, n):
        while True:
            p = v[k]
            s = ((f[q] + q * q) - (f[p] + p * p)) / (2 * q - 2 * p)
            if s > z[k]:
                break
            k -= 1
        k += 1
        v[k] = q
        z[k], z[k + 1] = s, INF
    k = 0
    for q in range(n):
        while z[k + 1] < q:
            k += 1
        p = v[k]
        d[q] = (q - p) * (q - p) + f[p]
    return d


def edt(inside, w, h):
    """Distance from every pixel to the nearest one that is `inside`."""
    grid = [[0.0 if inside[y * w + x] else INF for x in range(w)] for y in range(h)]
    for x in range(w):
        col = edt_1d([grid[y][x] for y in range(h)], h)
        for y in range(h):
            grid[y][x] = col[y]
    return [[v ** 0.5 for v in edt_1d(row, w)] for row in grid]


def field(font, ch, em):
    """The glyph's field at atlas size, and where its corner is from the pen
    on the baseline, in texels."""
    l, t, r, b = font.getbbox(ch, anchor="ls")
    if r <= l or b <= t:
        return None
    pad = (SPREAD + 1) * FINE
    # Whole texels, so that the fine grid falls on the coarse one.
    x0 = (l - pad) // FINE * FINE
    y0 = (t - pad) // FINE * FINE
    w = -(-(r + pad - x0) // FINE) * FINE
    h = -(-(b + pad - y0) // FINE) * FINE
    img = Image.new("L", (w, h), 0)
    ImageDraw.Draw(img).text((-x0, -y0), ch, font=font, fill=255, anchor="ls")
    ink = [p >= 128 for p in img.tobytes()]
    to_ink = edt(ink, w, h)
    to_paper = edt([not p for p in ink], w, h)
    cw, chh = w // FINE, h // FINE
    out = bytearray(cw * chh)
    for cy in range(chh):
        for cx in range(cw):
            total = 0.0
            for fy in range(cy * FINE, (cy + 1) * FINE):
                a, b2 = to_paper[fy], to_ink[fy]
                for fx in range(cx * FINE, (cx + 1) * FINE):
                    # Half a pixel either way puts the outline between the two.
                    total += (a[fx] - 0.5) if a[fx] > 0 else (0.5 - b2[fx])
            d = total / (FINE * FINE) / FINE
            out[cy * cw + cx] = max(0, min(255, round(128 + d / SPREAD * 127)))
    return out, cw, chh, x0 // FINE, y0 // FINE


def main():
    glyphs = []  # face, char, field, w, h, left, top
    faces = []
    for name, file, em, chars in FACES:
        font = ImageFont.truetype(str(FONTS / file), em * FINE)
        cap = -font.getbbox("H", anchor="ls")[1] / (em * FINE)
        faces.append((name, file, em, cap, {}))
        for ch in chars:
            adv = font.getlength(ch) / (em * FINE)
            faces[-1][4][ch] = [adv, None]
            baked = field(font, ch, em)
            if baked:
                glyphs.append((len(faces) - 1, ch, *baked))
        print(name, "measured", file=sys.stderr)

    # Shelves, tallest glyphs first.
    glyphs.sort(key=lambda g: -g[4])
    x = y = shelf = 0
    placed = []
    for g in glyphs:
        w, h = g[3], g[4]
        if x + w > ATLAS_W:
            x, y, shelf = 0, y + shelf, 0
        placed.append((g, x, y))
        x += w
        shelf = max(shelf, h)
    atlas_h = -(-(y + shelf) // 64) * 64
    atlas = bytearray(ATLAS_W * atlas_h)
    for (face, ch, data, w, h, left, top), ax, ay in placed:
        for row in range(h):
            at = (ay + row) * ATLAS_W + ax
            atlas[at : at + w] = data[row * w : (row + 1) * w]
        faces[face][4][ch][1] = (ax, ay, w, h, left, top)
    (OUT / "atlas.bin").write_bytes(atlas)

    lines = [
        "//! Made by web/tools/bake_font.py. Do not edit: run that again.",
        "",
        "use super::{Glyph, Metrics};",
        "",
        f"pub const ATLAS_W: u32 = {ATLAS_W};",
        f"pub const ATLAS_H: u32 = {atlas_h};",
        "",
    ]
    for name, file, em, cap, table in faces:
        lines += [
            f"/// {file}, {em} texels to the em.",
            "#[rustfmt::skip]",
            f"pub static {name}: Metrics = Metrics {{",
            f"    em: {em}.0,",
            f"    cap: {cap:.4},",
            f"    spread: {SPREAD}.0,",
            "    glyphs: [",
        ]
        for ch in ASCII:
            adv, at = table.get(ch, [0.0, None])
            ax, ay, w, h, left, top = at or (0, 0, 0, 0, 0, 0)
            lines.append(
                f"        Glyph {{ advance: {adv:.4}, at: ({ax}, {ay}), "
                f"size: ({w}, {h}), offset: ({left}, {top}) }}, // {ch!r}"
            )
        lines += ["    ],", "};", ""]
    (OUT / "metrics.rs").write_text("\n".join(lines))
    print(f"atlas {ATLAS_W}x{atlas_h}", file=sys.stderr)


if __name__ == "__main__":
    main()
