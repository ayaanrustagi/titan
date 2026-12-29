"""Draws the Titan mark: a Greek helmet whose opening is a glowing T. Usage: draw.py <icon assets folder> <logo.png>"""
import sys
from PIL import Image, ImageDraw, ImageFilter

S, N = 4, 1024


def curve(a, b, c, d, n=60):
    steps = (i / n for i in range(n + 1))
    return [tuple((1 - t) ** 3 * p + 3 * (1 - t) ** 2 * t * q + 3 * (1 - t) * t * t * r + t ** 3 * s
                  for p, q, r, s in zip(a, b, c, d)) for t in steps]


def placed(half, scale=.86):
    """Scales a right half around the middle, then adds its mirror image."""
    half = [((x - 512) * scale + 512, (y - 534) * scale + 512) for x, y in half]
    return half + [(N - x, y) for x, y in reversed(half)]


def mask(add, cut=None, soften=7):
    m = Image.new('L', (N * S, N * S), 0)
    d = ImageDraw.Draw(m)
    d.polygon([(x * S, y * S) for x, y in placed(add)], fill=255)
    if cut:
        d.polygon([(x * S, y * S) for x, y in placed(cut)], fill=0)
    m = m.resize((N, N), Image.LANCZOS)
    # Blurring and sharpening again rounds every corner alike.
    return m.filter(ImageFilter.GaussianBlur(soften)).point(lambda v: max(0, min(255, int((v - 128) * soften * 1.1 + 128))))


def shade(top, bottom, m, y0, y1):
    im = Image.new('RGBA', (N, N))
    d = ImageDraw.Draw(im)
    for y in range(N):
        t = min(1, max(0, (y - y0) / (y1 - y0)))
        d.line([(0, y), (N, y)], fill=tuple(int(a + (b - a) * t) for a, b in zip(top, bottom)) + (255,))
    im.putalpha(m)
    return im


BOWL = [(512, 150)] + curve((512, 150), (716, 150), (826, 290), (826, 470)) + curve((826, 470), (826, 600), (806, 690), (752, 776)) \
    + curve((752, 776), (706, 846), (650, 890), (590, 918)) + [(512, 918)]


def opening(inset, end):
    """The T. The light reaches a little under the helmet, so no gap shows between them."""
    i = inset
    return [(512, 512 + i)] + curve((512, 512 + i), (566, 500 + i), (668, 456 + i), (764 - i, 420 + i * 1.4)) \
        + curve((764 - i, 420 + i * 1.4), (770 - i, 512), (726 - i, 590 - i), (650, 604 - i)) \
        + curve((650, 604 - i), (596 - i, 614 - i), (574 - i, 636), (572 - i, 684)) + [(568 - i, end), (512, end)]


helmet = shade((255, 255, 255), (186, 198, 222), mask(BOWL, opening(0, 1100)), 190, 850)
light = mask(opening(-6, 900))
visor = shade((158, 212, 255), (40, 98, 255), light, 420, 820)
if __name__ == '__main__':
    folder, logo = sys.argv[1:]
    helmet.save(folder + '/helmet.png')
    visor.save(folder + '/visor.png')
    tile = Image.new('L', (N * S, N * S), 0)
    ImageDraw.Draw(tile).rounded_rectangle((0, 0, N * S - 1, N * S - 1), 230 * S, fill=255)
    flat = shade((40, 44, 62), (8, 9, 14), tile.resize((N, N), Image.LANCZOS), 0, N)
    glow = Image.new('RGBA', (N, N), (64, 130, 255, 0))
    glow.putalpha(light.filter(ImageFilter.GaussianBlur(40)).point(lambda v: int(v * .8)))
    for layer in (glow, visor, helmet):
        flat = Image.alpha_composite(flat, layer)
    flat.save(logo)
