"""Puts the pictures of the native tool together for the website.

Usage: pack.py <folder with the raw pictures> <folder for the webp files> <layout.js>
The tool draws at twice the points, like macOS does; here everything becomes real pixels of the panel.
"""
import json
import sys

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter

PANEL = (2560, 1664)
POINTS = (1470, 956)
RAW = 2
# What NSWindow answers when it is asked for the shadow of an active window, in points.
SHADOW = dict(density=0.4, blur=20, down=18)
RIM = dict(density=0.6, blur=0.75)
INNER_RIM = 0.10
MARGIN = (56, 38, 56, 74)
# How much the glass of a tag hides of what is behind it.
TAG_COVER = 0.95
POINTER = dict(size=(28, 40), hot=(5, 5), zoom=1)
PAD = 4
DESK_QUALITY = 94


def read(folder, name):
    return Image.open(f"{folder}/{name}.png").convert("RGBA")


def shrink(picture):
    return picture.convert("RGBa").resize(PANEL, Image.LANCZOS).convert("RGBA")


def pixels(rect):
    """Points to whole pixels of the panel, outwards."""
    sx, sy = PANEL[0] / POINTS[0], PANEL[1] / POINTS[1]
    left, top, right, bottom = rect
    return int(np.floor(left * sx)), int(np.floor(top * sy)), int(np.ceil(right * sx)), int(np.ceil(bottom * sy))


def changed(one, other, limit=6):
    difference = np.abs(np.asarray(one.convert("RGB"), int) - np.asarray(other.convert("RGB"), int)).max(2) > limit
    rows, columns = np.where(difference.any(1))[0], np.where(difference.any(0))[0]
    return int(columns[0]), int(rows[0]), int(columns[-1]) + 1, int(rows[-1]) + 1


def grow(rect, by):
    return rect[0] - by, rect[1] - by, rect[2] + by, rect[3] + by


def framed(window, shape):
    """The window with round corners, its light edge and the shadow of the system."""
    inside = np.asarray(shape, float)[..., 3] / 255
    face = np.asarray(window, float)[..., :3] / 255
    lit = np.clip((1 - gaussian_filter(inside, 0.9)) * 2, 0, 1)[..., None] * INNER_RIM
    face = face + (1 - face) * lit
    soft = np.roll(gaussian_filter(inside, SHADOW["blur"] * RAW), SHADOW["down"] * RAW, 0) * SHADOW["density"]
    rim = gaussian_filter(inside, RIM["blur"] * RAW) * RIM["density"]
    dark = 1 - (1 - soft) * (1 - rim)
    alpha = inside + (1 - inside) * dark
    color = face * (inside / np.maximum(alpha, 1e-4))[..., None]
    return Image.fromarray(np.uint8(np.dstack([color, alpha]).clip(0, 1) * 255 + 0.5), "RGBA")


def pieces(raw, look):
    """Everything that moves, as (name, picture of the whole panel)."""
    shape = read(raw, f"shape-{look}")
    chosen = "light" if look == "light" else "dark"
    window = framed(read(raw, f"window-{chosen}-{look}"), shape)
    picked = framed(read(raw, f"window-dark-{look}"), shape)
    return {
        "window": shrink(window), "picked": shrink(picked),
        "label": shrink(read(raw, f"label-{look}")), "settings": shrink(read(raw, f"settings-{look}")),
        "finder": shrink(read(raw, f"menu-finder-{look}")), "menus": shrink(read(raw, f"menu-settings-{look}")),
    }


def places(desk, light, spot):
    """Where each piece stands on the panel. Both looks share this, so they share the atlas layout too."""
    left, top, width, height = spot
    window = pixels((left - MARGIN[0], top - MARGIN[1], left + width + MARGIN[2], top + height + MARGIN[3]))
    dock_top = PANEL[1] - round(75 * PANEL[1] / POINTS[1]) - 4
    above = (0, 0, PANEL[0], dock_top)
    label = changed(light["label"].crop(above), desk.crop(above))
    return {
        "window": window,
        "picked": grow(changed(light["window"], light["picked"]), 3),
        "label": grow(label, 4),
        "settings": grow(light["settings"].getbbox(), 2),
        "finder": grow(light["finder"].getbbox(), 2),
        "menus": grow(light["menus"].getbbox(), 2),
    }


def arrange(sizes):
    """A simple shelf: the window on top, the small pieces in rows below it."""
    spots, x, y, row = {}, 0, 0, 0
    width = max(w for w, _ in sizes.values()) + PAD * 2
    for name, (w, h) in sorted(sizes.items(), key=lambda item: -item[1][1]):
        if x + w + PAD * 2 > width:
            x, y, row = 0, y + row, 0
        spots[name] = (x + PAD, y + PAD)
        x, row = x + w + PAD * 2, max(row, h + PAD * 2)
    return spots, (width, y + row)


def marks(raw, target):
    """Pointer and symbols: twice their size on the panel, so that they stay sharp while they glide."""
    scale = PANEL[0] / POINTS[0] * 2
    arrow = Image.open(f"{raw}/mark-pointer.png").convert("RGBa")
    zoom = POINTER["zoom"]
    arrow = arrow.resize([round(side * zoom * scale) for side in POINTER["size"]], Image.LANCZOS)
    symbols = [Image.open(f"{raw}/mark-{name}.png").convert("RGBa").resize((arrow.height // 2,) * 2, Image.LANCZOS)
               for name in ("cursorarrow.click", "checkmark")]
    side = arrow.height // 2
    sheet = Image.new("RGBa", (arrow.width + side + PAD * 2, side * 2))
    sheet.paste(arrow, (0, 0))
    for index, symbol in enumerate(symbols):
        sheet.paste(symbol, (arrow.width + PAD * 2, side * index))
    sheet.convert("RGBA").save(f"{target}/marks.webp", lossless=True, exact=True)
    column = arrow.width + PAD * 2
    return {
        "size": sheet.size, "pointer": (0, 0, arrow.width, arrow.height),
        "click": (column, 0, column + side, side), "check": (column, side, column + side, side * 2),
        "pointerSize": [round(v * zoom * PANEL[0] / POINTS[0], 2) for v in POINTER["size"]],
        "pointerHot": [round(v * zoom * PANEL[0] / POINTS[0], 2) for v in POINTER["hot"]],
    }


def agent(raw, target):
    """Titan's own pointer and its tags. The tags were drawn on a plain colour, which is taken out again here."""
    edge, scale = 20 * 2, 4
    pictures, places, y = [], {}, 0
    for name in ("arrow", "open", "pick"):
        sheet = np.asarray(Image.open(f"{raw}/agent-{name}.png").convert("RGBA")).astype(float) / 255
        back = sheet[2, -3]
        ys, xs = np.where(np.abs(sheet - back).sum(2) > 0.02)
        left, bottom = 0, sheet.shape[0]
        width = 24 * scale if name == "arrow" else xs.max() + 1 - edge
        if name != "arrow":
            solid = np.where(sheet[bottom - edge - 14 * scale, :, :3].min(1) > back[:3].max() + 0.01)[0]
            width = int(solid.max()) + 2 - edge
        height = 28 * scale
        cut = sheet[bottom - height - 2 * edge:bottom, left:left + width + 2 * edge].copy()
        if name != "arrow":
            gy, gx = np.mgrid[0:cut.shape[0], 0:cut.shape[1]] + 0.5
            radius = height / 2
            nearest = np.clip(gx, edge + radius, edge + width - radius)
            inside = np.clip(radius + 0.5 - np.hypot(gx - nearest, gy - edge - radius), 0, 1)[..., None]
            shade = np.clip(1 - (cut[..., :3] / back[:3]).min(2, keepdims=True), 0, 1)
            alpha = inside * TAG_COVER + (1 - inside) * shade
            cut = np.concatenate([cut[..., :3] * inside * TAG_COVER, alpha], 2)
        else:
            cut[..., :3] *= cut[..., 3:]
        pictures.append(cut)
        places[name] = {"in": (0, y, cut.shape[1], y + cut.shape[0]), "size": [round(cut.shape[1] / scale, 2), round(cut.shape[0] / scale, 2)], "edge": edge / scale}
        y += cut.shape[0]
    whole = np.zeros((y, max(cut.shape[1] for cut in pictures), 4))
    for cut, place in zip(pictures, places.values()):
        whole[place["in"][1]:place["in"][3], :cut.shape[1]] = cut
    plain = np.where(whole[..., 3:] > 0, whole[..., :3] / np.maximum(whole[..., 3:], 1e-6), 0)
    picture = Image.fromarray((np.concatenate([np.clip(plain, 0, 1), whole[..., 3:]], 2) * 255 + 0.5).astype("uint8"), "RGBA")
    picture.save(f"{target}/agent.webp", quality=94, method=6, exact=True)
    return {"size": picture.size, **places}


def main():
    raw, target, script = sys.argv[1:4]
    spot = (373, 132, 723, 640)
    desks = {look: read(raw, f"desk-{look}").convert("RGB").resize(PANEL, Image.LANCZOS) for look in ("light", "dark")}
    parts = {look: pieces(raw, look) for look in desks}
    rects = places(desks["light"], parts["light"], spot)
    spots, size = arrange({name: (r[2] - r[0], r[3] - r[1]) for name, r in rects.items()})
    for look, desk in desks.items():
        desk.save(f"{target}/desk-{look}.webp", quality=DESK_QUALITY, method=6)
        sheet = Image.new("RGBA", size)
        for name, rect in rects.items():
            sheet.paste(parts[look][name].crop(rect), spots[name])
        # Without loss: the smooth grey of the window shows every trace of compression.
        sheet.save(f"{target}/parts-{look}.webp", lossless=True, quality=100, method=6)
    layout = {
        "panel": PANEL, "points": POINTS, "atlas": size,
        "parts": {name: {"at": rect, "in": spots[name]} for name, rect in rects.items()},
        "marks": marks(raw, target),
        "agent": agent(raw, target),
    }
    with open(script, "w") as file:
        file.write("// Written by scripts/site-screen/pack.py. Pixels of the panel, y down.\n")
        file.write(f"export const layout = {json.dumps(layout, indent=2)};\n")


if __name__ == "__main__":
    main()
