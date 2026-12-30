"""Bakes the keyboard legends into one distance-field picture: art/laptop-legends.webp.

Run: python3 tools/legends.py   (needs Pillow, numpy, scipy and the macOS system font)
Brightness 128 is the edge of a shape; it changes by 127 over SPREAD millimetres.
"""
import json
import re
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import distance_transform_edt

import legend_icons as icons

HERE = Path(__file__).resolve().parent.parent
FONT = "/System/Library/Fonts/SFNS.ttf"
PITCH, GAP, BORDER = 19.0, 2.5, 0.75
COLUMNS, ROWS = 14.5, 6
WIDTH, DEPTH = COLUMNS * PITCH + BORDER * 2, ROWS * PITCH + BORDER * 2
FINE = 40                 # drawing scale, pixels per millimetre
OUT_WIDTH = 2560
SPREAD = 0.42             # millimetres on each side of an edge
MARGIN = 1.35             # words keep this far from the key's sides
WORD, LETTER, DIGIT, FKEY = 1.72, 3.5, 2.75, 1.5   # cap heights in millimetres
WEIGHT = {"word": 430, "letter": 400}
CAP = 0.705               # cap height of the font, as a share of its size

WORDS = {
    "esc": "left", "delete": "right", "tab": "left", "caps lock": "left",
    "return": "right", "shift": "left", "shift right": "right",
}
MODIFIERS = {"control": "right", "option": "right", "command": "right", "command right": "left", "option right": "left"}


def layout():
    text = (HERE / "layout.js").read_text()
    return json.loads(re.search(r"LAYOUT = (\[.*\]);", text, re.S).group(1))


def font(cap, weight):
    face = ImageFont.truetype(FONT, round(cap / CAP * FINE))
    face.set_variation_by_axes([100, 28, 400, weight])
    return face


def text(pen, value, x, baseline, cap, anchor="m", weight=WEIGHT["word"]):
    pen.text((x * FINE, baseline * FINE), value, fill=255, font=font(cap, weight), anchor=anchor + "s")


def word(pen, value, side, w, h):
    x = MARGIN if side == "left" else w - MARGIN
    text(pen, value, x, h - MARGIN - 0.25, WORD, "l" if side == "left" else "r")


def modifier(pen, name, side, w, h):
    label = name.split()[0]
    x = w - MARGIN - 1.45 if side == "right" else MARGIN + 1.45
    getattr(icons, label)(pen, FINE, x, MARGIN + 1.75)
    word(pen, label, side, w, h)


def pair(pen, name, w, h):
    text(pen, name[0], w / 2, h / 2 - 1.15, DIGIT)
    text(pen, name[1], w / 2, h / 2 + 4.55, DIGIT)


def legend(pen, name, w, h):
    if name in WORDS:
        return word(pen, name.split(" right")[0], WORDS[name], w, h)
    if name in MODIFIERS:
        return modifier(pen, name, MODIFIERS[name], w, h)
    if re.fullmatch(r"f\d+", name):
        icons.FUNCTION[int(name[1:]) - 1](pen, FINE, w / 2, h / 2 - 1.7)
        return text(pen, name.upper(), w / 2, h - MARGIN - 0.55, FKEY)
    if name == "fn":
        text(pen, "fn", w - MARGIN, MARGIN + 2.3, WORD, "r")
        return icons.globe(pen, FINE, MARGIN + 1.6, h - MARGIN - 1.6)
    if name in ("left", "right", "up down"):
        return icons.arrows(pen, FINE, name, w, h)
    if len(name) == 1:
        return text(pen, name, w / 2, h / 2 + LETTER / 2, LETTER, weight=WEIGHT["letter"])
    if len(name) == 2:
        return pair(pen, name, w, h)


def field(mask):
    inside, outside = distance_transform_edt(mask), distance_transform_edt(~mask)
    return np.clip((inside - outside) / FINE / SPREAD, -1, 1)


def main():
    scale = OUT_WIDTH / WIDTH
    out = np.zeros((round(DEPTH * scale), OUT_WIDTH), np.float32) - 1
    for r, row in enumerate(layout()):
        at = 0.0
        for name, units in row:
            w, h = units * PITCH - GAP, PITCH - GAP
            tile = Image.new("L", (round(w * FINE), round(h * FINE)))
            legend(ImageDraw.Draw(tile), name, w, h)
            x, y = BORDER + at * PITCH + GAP / 2, BORDER + r * PITCH + GAP / 2
            at += units
            mask = np.asarray(tile) > 127
            if mask.any():
                paste(out, field(mask), x * scale, y * scale, scale)
    picture = Image.fromarray(np.uint8(np.round(128 + out * 127)))
    target = HERE / "art" / "laptop-legends.webp"
    picture.convert("RGB").save(target, lossless=True, quality=100, method=6)
    print(target, picture.size, target.stat().st_size)


def paste(out, tile, x, y, scale):
    x0, y0 = int(np.floor(x)), int(np.floor(y))
    w, h = int(tile.shape[1] / FINE * scale), int(tile.shape[0] / FINE * scale)
    ratio = FINE / scale
    box = ((x0 - x) * ratio, (y0 - y) * ratio, (x0 - x + w) * ratio, (y0 - y + h) * ratio)
    size = tuple(int(np.ceil(v)) for v in (box[2] - box[0], box[3] - box[1]))
    shifted = Image.fromarray(tile.astype(np.float32)).transform(size, Image.AFFINE, (1, 0, box[0], 0, 1, box[1]), fillcolor=-1)
    out[y0:y0 + h, x0:x0 + w] = np.maximum(out[y0:y0 + h, x0:x0 + w], np.asarray(shifted.resize((w, h), Image.BOX)))


if __name__ == "__main__":
    main()
