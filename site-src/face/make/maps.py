"""Light and shade of the logo as soft masks. Light at the outline is stored by direction, because it does not turn with
the head. Light at the opening is stored by place, because it does."""
import numpy as np
from PIL import Image, ImageDraw
from scipy.interpolate import griddata
from scipy.ndimage import distance_transform_edt, gaussian_filter, shift

SCALE, PAD = 1.7, 60
BIG, SMALL, ROUND = (1272, 1510), (424, 504), 512
# blur, x and y of the inner shadows. The first three belong to the metal, the last two to the stone.
SHADES = {'deep': (56, 0, -38), 'rim': (3, 0, 3), 'haze': (25, 0, 10), 'chalk': (5, 4, 6), 'under': (36, -15, -28)}


def stencil(line, width=None):
    s = 4
    im = Image.new('L', (BIG[0] * s, BIG[1] * s), 0)
    pts = [((x + PAD) * SCALE * s, (y + PAD) * SCALE * s) for x, y in line]
    if width:
        ImageDraw.Draw(im).line([*pts, *pts[:2]], fill=255, width=round(width * SCALE * s), joint='curve')
    else:
        ImageDraw.Draw(im).polygon(pts, fill=255)
    return np.asarray(im.resize(BIG, Image.BOX), dtype=float) / 255


def outlined(line, width):
    """A closed outline with pointed corners, like SVG draws it."""
    p = np.asarray(line, dtype=float)
    p = p[np.hypot(*(p - np.roll(p, 1, 0)).T) > 1e-3]
    a, b = p - np.roll(p, 1, 0), np.roll(p, -1, 0) - p
    a, b = a / np.hypot(*a.T)[:, None], b / np.hypot(*b.T)[:, None]
    im = stencil(p, width)
    for i in np.where(np.sum(a * b, 1) < 0.8)[0]:
        side = np.sign(a[i, 0] * b[i, 1] - a[i, 1] * b[i, 0])
        n1, n2 = np.array([a[i, 1], -a[i, 0]]) * side, np.array([b[i, 1], -b[i, 0]]) * side
        tip = (n1 + n2) / (1 + n1 @ n2)
        im = np.maximum(im, stencil(p[i] + np.array([[0, 0], n1, tip, n2]) * width / 2))
    return im


def shadow(metal):
    """The second shadow of the stone also falls from the first one. Both go on behind the metal, which may uncover them."""
    first = 0.36 * blurred(metal, 21, 12, 20)
    return 1 - (1 - first) * (1 - 0.28 * blurred(metal + (1 - metal) * first, 3, 2, 3))


def blurred(mask, blur, dx=0, dy=0):
    m = np.pad(mask, 200)
    return gaussian_filter(shift(m, (dy * SCALE, dx * SCALE), order=1), blur * SCALE)[200:-200, 200:-200]


def seen_at(image, p):
    from scipy.ndimage import map_coordinates
    return map_coordinates(image, [(p[:, 1] + PAD) * SCALE - 0.5, (p[:, 0] + PAD) * SCALE - 0.5], order=1, mode='nearest')


def by_direction(dome, image):
    """The value at the place on the dome that looks in each direction. The middle of the round picture looks at the viewer."""
    turn, angle = [v.ravel() for v in np.meshgrid(np.concatenate([np.linspace(0, 78, 60), np.linspace(79, 90, 56)]), np.linspace(-np.pi, np.pi, 361), indexing='ij')]
    side = np.column_stack([turn * np.sin(np.abs(angle)), turn * np.cos(angle)])
    p, n = dome.seen(side), dome.normal(side)
    sign = np.where(angle < 0, -1, 1)
    p[:, 0] = 314 + (p[:, 0] - 314) * sign
    n = n * np.column_stack([sign, sign * 0 + 1, sign * 0 + 1])
    tilt = np.arccos(np.clip(n[:, 2], -1, 1)) / (np.pi / 2)
    way = n[:, :2] / np.maximum(np.hypot(n[:, 0], n[:, 1]), 1e-6)[:, None]
    place = way * tilt[:, None]
    g = (np.arange(ROUND) + 0.5) / ROUND * 2.1 - 1.05
    gx, gy = np.meshgrid(g, g)
    far = np.maximum(np.hypot(gx, gy) / 0.998, 1)
    value = seen_at(image, p)
    out = griddata(place, value, (gx / far, gy / far), method='linear')
    rest = griddata(place, value, (gx / far, gy / far), method='nearest')
    return np.where(np.isnan(out), rest, out)


def make(shell, inside, skull, dome, stone):
    """All masks, 0 to 1."""
    metal, whole = stencil(shell), stencil(skull)
    out = {}
    for name, (blur, dx, dy) in SHADES.items():
        total = 1 - blurred(metal, blur, dx, dy)
        rim = 1 - blurred(whole, blur, dx, dy)
        out[name + ' round'] = by_direction(dome, rim)
        out[name] = np.clip((total - rim) / np.maximum(1 - rim, 0.04), 0, 1)
    out['lit'] = blurred(outlined(inside, 26), 15)
    out['drop'] = shadow(metal)
    chalk, under = [1 - blurred(metal, *SHADES[k]) for k in ('chalk', 'under')]
    plain = (0.8675 * (1 - 0.95 * chalk) + 0.95 * chalk) * (1 - 0.30 * under)
    speck = np.where(metal > 0.999, stone - plain, 0)
    speck -= gaussian_filter(speck, 14) / np.maximum(gaussian_filter((metal > 0.999).astype(float), 14), 0.05)
    speck = np.sign(speck) * np.maximum(np.abs(speck) - 0.006, 0)      # drops what the old picture's compression left
    speck *= np.clip(distance_transform_edt(metal > 0.999) / SCALE / 4 - 1, 0, 1)       # and the dots along the edges
    out['grain'] = np.where(metal > 0.999, np.clip(0.5 + speck * 3, 0, 1), 0.5)
    return out


def atlas(masks):
    """One grey picture. Returns where each mask is in it: x, y, width, height."""
    big, small = ['grain', 'rim', 'chalk'], ['deep', 'under', 'haze', 'lit', 'drop']
    round_ = ['deep round', 'rim round', 'chalk round', 'under round', 'haze round']
    width = BIG[0] + 2 * 720 + 16
    sheet, places = Image.new('L', (width, BIG[1]), 128), {}

    def put(name, x, y, size):
        im = Image.fromarray(np.uint8(np.clip(masks[name], 0, 1) * 255 + 0.5))
        sheet.paste(im.resize(size, Image.LANCZOS) if im.size != size else im, (x, y))
        places[name] = [x, y, *size]
    put('grain', 0, 0, BIG)
    middle = (636, 755)
    put('rim', BIG[0] + 8, 0, middle)
    put('chalk', BIG[0] + 8, 755, middle)
    for i, name in enumerate(round_[:4]):
        put(name, BIG[0] + 652 + (i % 2) * 404, (i // 2) * 404, (400, 400))
    put('haze round', BIG[0] + 652 + 540, 1136, (260, 260))
    for i, name in enumerate(small):
        put(name, BIG[0] + 652 + (i % 3) * 270, 812 + (i // 3) * 324, (265, 315))
    assert set(big + small + round_) == set(masks)
    return sheet, places
