"""Draws the picture behind the icons: Titan comes out of the night and looks at the Applications folder.

Usage: background.py [folder for previews]. Needs numpy and pillow. The result, background.tiff, is checked in.
titan.webp is his 3D head from the website (site-src/face, 760 points high at 2x), with yaw 0.3, pitch 0.2,
roll 0.04, and eyes at x 1, y 0.75, open 0.78.

macOS 27 writes the names of the icons in black over a picture, also in Dark mode. Other versions may use white. So
each icon stands in a pool of light with one tone on which both can be read, and check() measures it.
"""
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image, ImageCms, ImageDraw

from window import APPLICATIONS, HEIGHT, ICON, TITAN, WIDTH

HERE = Path(__file__).parent
SCALE = 2
NIGHT, STEEL, GLOW = 0x09090A, 0x5872B2, 0x1A61FF
#: A little more night than the window shows, in case its title bar is lower than expected.
TALL = HEIGHT + 20
#: Relative luminance on which black and white text have nearly the same contrast. Black gets a little more.
EVEN = 0.1805
#: The head: its height in points, the middle of it, and where it begins to melt into the night and is gone.
HEAD, HEAD_AT, MELT = 520, (330, 140), (166, 228)
#: Finder puts a name 10 points below its icon and makes it 16 points high. Here with 4 points of room.
NAME_TOP, NAME_END, NAME_HALF = ICON / 2 + 6, ICON / 2 + 30, 52
#: A pool of light: half the width and height of its even middle, and how far it reaches sideways, up and down.
POOL, REACH = (66, 18), (165, 66, 50)


def light(color):
    """From sRGB, 0 to 1, to amounts of light, which can be added and multiplied."""
    color = np.asarray(color, float)
    return np.where(color <= 0.04045, color / 12.92, ((color + 0.055) / 1.055) ** 2.4)


def screen(amount):
    return np.where(amount <= 0.0031308, amount * 12.92, 1.055 * np.maximum(amount, 0) ** (1 / 2.4) - 0.055)


def hex_light(value):
    return light([(value >> shift & 255) / 255 for shift in (16, 8, 0)])


def luminance(amount):
    return amount @ [0.2126, 0.7152, 0.0722]


def smooth(t):
    t = np.clip(t, 0, 1)
    return t**3 * (t * (t * 6 - 15) + 10)


def mix(a, b, amount):
    return a + (b - a) * amount[..., None]


#: Where the middle of every pixel is, in points.
Y, X = (np.mgrid[: TALL * SCALE, : WIDTH * SCALE] + 0.5) / SCALE


def head():
    """Titan in the night."""
    art = Image.open(HERE / "titan.webp").convert("RGBA")
    ratio = HEAD * SCALE / art.height
    art = art.resize((round(art.width * ratio), round(art.height * ratio)), Image.LANCZOS)
    page = Image.new("RGBA", (WIDTH * SCALE, TALL * SCALE))
    page.paste(art, tuple(round(at * SCALE - side / 2) for at, side in zip(HEAD_AT, art.size)))
    page = np.asarray(page) / 255
    night = np.full(page.shape[:2] + (3,), [(NIGHT >> shift & 255) / 255 for shift in (16, 8, 0)])
    return light(mix(night, page[..., :3], page[..., 3]))


def pool(x, y):
    """Light on the floor around a point, from 0 to 1. The middle is even, the edge has no end that can be seen."""
    across, along = X - x, Y - y
    inner = np.hypot(across / POOL[0], along / POOL[1])
    outer = np.hypot(across / REACH[0], along / np.where(along < 0, REACH[1], REACH[2]))
    # Along the ray from the middle: 0 where the even part ends, 1 at the reach.
    way = (inner - 1) / np.maximum(inner / np.maximum(outer, 1e-9) - 1, 1e-9)
    return np.exp(-((1.7 * np.maximum(way, 0)) ** 2))


def scene():
    """The head, his glow in the air below it, and the two pools with the shadows of the icons."""
    night = hex_light(NIGHT)
    image = night + (head() - night) * (1 - smooth((Y - MELT[0]) / (MELT[1] - MELT[0])))[..., None]
    glow = 0.056 * np.exp(-(((X - HEAD_AT[0]) / 230) ** 2 + ((Y - TITAN[1] - 6) / 50) ** 2))
    image = image + glow[..., None] * hex_light(GLOW)
    steel = hex_light(STEEL)
    steel = steel * EVEN / luminance(steel)
    middle = (NAME_TOP + NAME_END) / 2
    dark = np.prod([1 - pool(x, y + middle) for x, y in (TITAN, APPLICATIONS)], axis=0)
    image = mix(image, np.broadcast_to(steel, image.shape), 1 - dark)
    # The folder ends higher in its square than the app does.
    for (x, y), half, low in ((TITAN, 0.47, 0.452), (APPLICATIONS, 0.52, 0.41)):
        away = np.hypot((X - x) / (ICON * half), (Y - y - ICON * low) / 9)
        image = image * (1 - 0.62 * (1 - smooth(away)))[..., None]
    return image


def arrow():
    """How much of every pixel the arrow covers. Its tail comes out of the dark."""
    fine = 4 * SCALE
    page = Image.new("L", (WIDTH * fine, TALL * fine))
    draw, width = ImageDraw.Draw(page), 3.25 * fine
    x, y = (TITAN[0] + APPLICATIONS[0]) / 2, TITAN[1]
    tip = (x + 30, y)
    for start in ((x - 30, y), (x + 15, y - 15), (x + 15, y + 15)):
        ends = [(px * fine, py * fine) for px, py in (start, tip)]
        draw.line(ends, fill=255, width=round(width))
        for px, py in ends:
            draw.ellipse((px - width / 2, py - width / 2, px + width / 2, py + width / 2), fill=255)
    covered = np.asarray(page.resize((WIDTH * SCALE, TALL * SCALE), Image.LANCZOS)) / 255
    return covered * np.where(X < x + 14, smooth((X - x + 34) / 46), 1)


def draw():
    return mix(scene(), np.broadcast_to(hex_light(0xFFFFFF) * 0.95, (TALL * SCALE, WIDTH * SCALE, 3)), arrow())


def pixels(amount):
    """Rounds up or down by chance, so that slow gradients have no steps."""
    chance = np.random.default_rng(1).random(amount.shape)
    return np.clip(np.floor(screen(amount) * 255 + chance), 0, 255).astype(np.uint8)


def check(image, scale):
    """The contrast of both kinds of text everywhere the names can be."""
    for name, (x, y) in (("Titan", TITAN), ("Applications", APPLICATIONS)):
        top, end, left, right = (round(at * scale) for at in (y + NAME_TOP, y + NAME_END, x - NAME_HALF, x + NAME_HALF))
        found = luminance(light(image[top:end, left:right] / 255))
        black, white = found.min() / 0.05 + 1, 1.05 / (found.max() + 0.05)
        print(f"{name} @{scale}x: black {black:.2f}, white {white:.2f} to 1 (luminance {found.min():.4f} to {found.max():.4f})")
        assert black >= 4.5 and white >= 4.5, name


def main():
    fine = draw()
    coarse = fine.reshape(TALL, SCALE, WIDTH, SCALE, 3).mean((1, 3))
    profile = ImageCms.ImageCmsProfile(ImageCms.createProfile("sRGB")).tobytes()
    with tempfile.TemporaryDirectory() as folder:
        files = []
        for scale, amount in ((1, coarse), (2, fine)):
            image = pixels(amount)
            check(image, scale)
            files.append(f"{folder}/{scale}.tiff")
            Image.fromarray(image).save(files[-1], compression="tiff_lzw", dpi=(72 * scale, 72 * scale), icc_profile=profile)
            if len(sys.argv) > 1:
                Image.fromarray(image).save(Path(sys.argv[1], f"background@{scale}x.png"))
        subprocess.run(["tiffutil", "-cathidpicheck", *files, "-out", HERE / "background.tiff"], check=True)


if __name__ == "__main__":
    main()
