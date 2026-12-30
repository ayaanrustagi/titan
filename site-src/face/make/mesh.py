"""Triangles of the right half of the head. The left half is its mirror image and is made in the browser."""
import json
import numpy as np
from matplotlib.path import Path
from scipy.ndimage import gaussian_filter1d
from scipy.optimize import brentq
from scipy.spatial import Delaunay, cKDTree
from shape import FAR, MIDDLE, SLANT, TIP, Dome, Relief, bowl, ending, smooth

LENS = 2200.0                                   # how far away his own little camera is
RINGS = [0, 0.6, 1.5, 3.0, 5.2, 8.6]             # steps of the rounded edge, in box units
WALL = [0, 0.05, 0.15, 0.35, 0.65, 1]           # steps of the metal's thickness
GRID, RIM_STEP = 2.7, 2.0
LONGEST, BEND = 1.05, 0.036                     # the cut gets a point after this many degrees, or when it has turned so far


def resample(line, step, most=None):
    """Points at an even distance, but corners stay. With `most` they are closer where the line is curved."""
    d = np.diff(line, axis=0)
    long = np.hypot(*d.T)
    line, long = np.vstack([line[:-1][long > 1e-6], line[-1:]]), long[long > 1e-6]
    way = np.arctan2(*np.diff(line, axis=0).T[::-1])
    bend = np.abs((np.diff(way) + np.pi) % (2 * np.pi) - np.pi)
    corners = [0, *(np.where(bend > 0.6)[0] + 1), len(line) - 1]
    out = []
    for a, b in zip(corners[:-1], corners[1:]):
        s = np.concatenate([[0], np.cumsum(long[a:b])])
        s_ = s if most is None else s + turning(way[a:b], s) * step / most
        n = max(1, round(s_[-1] / step))
        t = np.linspace(0, s_[-1], n + 1)[:-1]
        out.append(np.column_stack([np.interp(t, s_, line[a:b + 1, i]) for i in (0, 1)]))
    return np.vstack([*out, line[-1:]])


def turning(way, s, calm=0.4):
    """How far a line has turned up to each of its points `s`, without the steps of its short straight pieces."""
    middle, even = (s[1:] + s[:-1]) / 2, np.linspace(0, s[-1], 2000)
    smooth_way = gaussian_filter1d(np.interp(even, middle, np.unwrap(way)), calm / max(s[-1], 1e-6) * 2000, mode='nearest')
    return np.interp(s, even, np.concatenate([[0], np.cumsum(np.abs(np.diff(smooth_way)))]))


def cut_line(shell):
    """The edge of the metal around the opening, from the tip of the brow to where it meets the outline at the chin."""
    right = shell[shell[:, 0] >= 314]
    tip = np.where((np.abs(shell[:, 0] - 314) < 3) & (shell[:, 1] > 300))[0]
    ring = np.roll(shell, -tip[np.argmin(np.abs(shell[tip, 0] - 314))], axis=0)
    if ring[len(ring) // 20, 0] < 314:
        ring = ring[::-1]
    skull = np.vstack([resample(bowl(), 0.3)])
    far = cKDTree(skull).query(ring)[0]
    end = next(i for i in range(len(ring)) if i > 40 and far[i] < 0.12 and ring[i, 1] > 700)
    assert len(right) > 100
    line = np.vstack([[314, ring[0, 1]], ring[1:end + 1]])
    return line[line[:, 0] >= 314]


def inward(line):
    """Normals of a line that point to its left side, where the metal is, and are shared at points."""
    d = np.gradient(line, axis=0)
    n = np.column_stack([d[:, 1], -d[:, 0]])
    return n / np.linalg.norm(n, axis=1, keepdims=True)


def fan(line, normals, turns=9):
    """At the outer corner of the eye the metal goes around the edge, so its strip has to open like a fan."""
    d = np.diff(line, axis=0)
    way = np.arctan2(d[:, 1], d[:, 0])
    bend = (np.diff(way) + np.pi) % (2 * np.pi) - np.pi
    i = np.argmax(np.abs(bend)) + 1
    a, b = [np.array([-d[j, 1], d[j, 0]]) / np.hypot(*d[j]) for j in (i - 1, i)]
    from_, to = np.arctan2(a[1], a[0]), np.arctan2(b[1], b[0])
    to = from_ + (to - from_ + np.pi) % (2 * np.pi) - np.pi
    angles = np.linspace(from_, to, turns)
    spread = np.column_stack([np.cos(angles), np.sin(angles)])
    isFan = np.zeros(len(line) + turns - 1, bool)
    isFan[i:i + turns] = True
    return np.vstack([line[:i], np.repeat(line[i:i + 1], turns, 0), line[i + 1:]]), np.vstack([normals[:i], spread, normals[i + 1:]]), isFan


def room(q, side, share=0.55, reach=5.0):
    """How wide the strip may be at each point, in degrees: around corners of the metal it must not run into itself."""
    d = np.diff(q, axis=0)
    long = np.maximum(np.hypot(*d.T), 1e-6)
    closing = -np.sum(np.diff(side, axis=0) * d, 1) / long ** 2
    piece = np.where(long > 1e-3, share / np.maximum(closing, 1e-3), 99)
    wide = np.minimum(np.concatenate([[99], piece]), np.concatenate([piece, [99]]))
    wide = np.minimum(wide, np.where(side[:, 0] < -1e-3, share * q[:, 0] / np.maximum(-side[:, 0], 1e-3), 99))
    s = np.concatenate([[0], np.cumsum(long)])
    return np.maximum(np.min(wide + np.maximum(np.abs(s[:, None] - s) - 0.3, 0) * 3 / reach, 1), 0.12)


def neck(dome, start):
    """Behind the outline the cut goes on and rises."""
    angle0 = np.arctan2(start[0], start[1])
    out = []
    for turn in np.linspace(92, FAR, 14):
        def miss(angle):
            x, y, z = dome.seen(np.array([[turn * np.sin(angle), turn * np.cos(angle)]]))[0]
            return y - 768 - SLANT * min(z - 56, 0)
        a = brentq(miss, 1.2, np.pi)
        out.append([turn * np.sin(min(a, angle0)), turn * np.cos(min(a, angle0))])
    return np.array(out)


def strips(columns, rows, first=0):
    i, k = np.meshgrid(np.arange(columns - 1), np.arange(rows - 1), indexing='ij')
    a = first + i * rows + k
    return np.concatenate([np.stack([a, a + rows, a + 1], -1).reshape(-1, 3), np.stack([a + 1, a + rows, a + rows + 1], -1).reshape(-1, 3)])


def region(loop, back, near, step=GRID):
    """Points inside of the metal, away from its strip. `near` gives the distance to the cut."""
    end = np.arctan2(*back[-1])
    arc = np.linspace(end, 0, 44)
    rim = FAR * np.column_stack([np.sin(arc), np.cos(arc)])
    tip = loop[0, 1]
    middle = np.column_stack([np.zeros(200), np.linspace(FAR, tip, 200)])
    middle = resample(middle, step)[1:-1]
    outline = np.vstack([loop, back, rim[1:], middle])
    points = []
    for turn, gap in [(90, RIM_STEP), (88, RIM_STEP), (86, 2.2), (83.5, 2.4), (81, 2.6), (78.2, 2.7), (92.5, 2.4), (95.5, 3), (99.5, 4), (105, 5), (112, 6)]:
        n = round(np.pi * turn / gap)
        a = np.linspace(0, np.pi, n + 1)[1:-1]
        points.append(turn * np.column_stack([np.sin(a), np.cos(a)]))
    xs, ys = np.arange(step / 2, 90, step), np.arange(-90, 90, step * 0.866)
    hexes = np.array([[x + (step / 2 if j % 2 else 0), y] for j, y in enumerate(ys) for x in xs])
    points.append(hexes[np.hypot(*hexes.T) < 76])
    points = np.vstack(points)
    inside = Path(outline).contains_points(points)
    border = np.vstack([outline + (np.roll(outline, -1, 0) - outline) * t for t in (0, 0.25, 0.5, 0.75)])
    far = apart(points, border)
    points = points[inside & (far > np.where(np.hypot(*points.T) > 77, 1.0, 1.25))]
    fine = close_points(outline, border, near)
    points = points[apart(points, np.vstack([fine, [[999, 999]]])) > 0.9]
    return outline, np.vstack([points, fine])


def close_points(outline, border, near):
    """Where the strip is narrow, small triangles have to make the rounded edge."""
    xs, ys = np.arange(0.3, 90, 0.6), np.arange(-90, 90, 0.52)
    fine = np.array([[x + (0.3 if j % 2 else 0), y] for j, y in enumerate(ys) for x in xs])
    fine = fine[np.hypot(*fine.T) < 89]
    fine = fine[near(fine) < 1.5 * RINGS[-1]]
    fine = fine[Path(outline).contains_points(fine) & (apart(fine, border) > 0.45)]
    return fine[(near(fine) < RINGS[-1]) | (apart(fine, border) < 1.2)]


def apart(points, others):
    return cKDTree(others).query(points)[0]


def fill(outline, points):
    everything = np.vstack([outline, points])
    tris = Delaunay(everything).simplices
    centre = everything[tris].mean(1)
    tris = tris[Path(outline).contains_points(centre)]
    a, b, c = (everything[tris[:, i]] for i in range(3))
    size = (b - a)[:, 0] * (c - a)[:, 1] - (b - a)[:, 1] * (c - a)[:, 0]
    tris[size < 0] = tris[size < 0][:, ::-1]
    tris = tris[np.abs(size) > 1e-5]
    edges = {tuple(sorted(pair)) for t in tris for pair in ((t[0], t[1]), (t[1], t[2]), (t[2], t[0]))}
    assert all(tuple(sorted((i, (i + 1) % len(outline)))) in edges for i in range(len(outline))), 'there is a gap in the metal'
    return everything, tris


def true(seen, normal):
    """From the drawing to space: his camera sees near things larger, so they have to be smaller."""
    p = np.column_stack([seen[:, 0] - 314, 384 - seen[:, 1], seen[:, 2]])
    n = normal * [1, -1, 1]
    w = 1 / (1 - p[:, 2:] / LENS)
    n = np.column_stack([w * n[:, :2], ((n[:, :1] * p[:, :1] + n[:, 1:2] * p[:, 1:2]) * w / LENS + n[:, 2:])[:, 0]])
    return np.column_stack([p[:, :2] / w, p[:, 2]]), n / np.linalg.norm(n, axis=1, keepdims=True)


def build(shell):
    dome = Dome()
    line = cut_line(shell)
    dense = resample(line, 0.25)
    relief = Relief(dense, inward(dense))
    # The strip along the cut: rounded edge, then the thickness of the metal.
    q = dome.find(resample(line, 0.5))
    q[0, 0] = 0
    q = resample(q, LONGEST, BEND)
    q, side, isFan = fan(q, -inward(q))     # q counts upwards, the drawing downwards
    side[0] = [0, 1]
    taper = smooth(0, 9, 90 - np.hypot(*q.T))
    unit = np.hypot(*((dome.seen(q + side * 0.5) - dome.seen(q))[:, :2] / 0.5).T)       # box units for a degree
    wide = np.minimum(np.minimum(RINGS[-1] / np.maximum(unit, 0.1), 2.3) * taper, room(q, side))
    strip = np.stack([q + side * (wide * r / RINGS[-1])[:, None] for r in RINGS], 1)
    # Where the cut is curved, the far side of the strip has its points very close. Those share one place, so nothing gapes.
    loop, back = strip[:, -1], neck(dome, q[-1])
    keep = [0]
    for i in range(1, len(loop)):
        if np.hypot(*(loop[i] - loop[keep[-1]])) > 0.12:
            keep.append(i)
        else:
            strip[i, -1] = loop[keep[-1]]
    outline, points = region(strip[keep, -1], back, lambda p: relief.near(dome.seen(p)[:, :2])[0])
    flat, tris = fill(outline, points)
    return dome, relief, isFan, strip, flat, tris


def thickness(y, turn):
    """The metal is thinner at the cheeks and ends in a point at the chin."""
    return (34 - 30 * smooth(430, 775, y)) * (1 - smooth(66, 85, turn))


def surface(dome, relief, q):
    seen, plain = dome.seen(q), dome.normal(q)
    turn = np.hypot(*q.T)
    h, slope = relief.lift(seen[:, :2], turn)
    round_ = dome.normal(q, TIP)
    steep = np.maximum(round_[:, 2:], 0.02)
    normal = np.where((turn < 88)[:, None], round_ / steep + np.column_stack([-slope, 0 * h]), round_)
    seen = seen + np.column_stack([0 * h, 0 * h, h])
    return seen, plain, normal / np.linalg.norm(normal, axis=1, keepdims=True)


def inner(dome, rows=26):
    """The dark inside: a smaller head right behind the metal, cut off flat at the bottom like in the drawing."""
    points = []
    angles = np.concatenate([np.linspace(0, 2.8, 53), np.linspace(2.8, np.pi, 25)[1:]])      # closer at the corners of the chin
    for angle in angles:
        turn = np.linspace(0, 116, 465)
        p = hollow(dome, np.column_stack([turn * np.sin(angle), turn * np.cos(angle)]))
        over = p[:, 1] - 768 - SLANT * np.minimum(p[:, 2], 0)
        over = np.where(p[:, 1] > 716, over + 3.5 * np.maximum(p[:, 0] - 314 - 70, 0), over)
        end, isCut = np.argmax(over > 0), over.max() > 0
        last = np.interp(0, over[end - 1:end + 1], turn[end - 1:end + 1]) if isCut else turn[-1]
        t = np.linspace(0, last, rows - 1)
        p = hollow(dome, np.column_stack([t * np.sin(angle), t * np.cos(angle)]))
        points.append(np.vstack([p, p[-1:] + ([0, -90, -150] if isCut else [0, 0, 0])]))
    return np.vstack(points), strips(len(angles), rows)


def shrink(p):
    """Seen place in the hollow for one on the dome. It is narrower, but reaches as far down as the metal."""
    d = p - MIDDLE
    return MIDDLE + np.column_stack([d[:, 0] * narrow(d[:, 1]), d[:, 1] * tall(d[:, 1])])


def grown(p):
    d = p - MIDDLE
    y = d[:, 1] / tall(d[:, 1])
    return MIDDLE + np.column_stack([d[:, 0] / narrow(y), y])


def tall(y):
    return np.where(y > 0, 1.025, 0.955)


def narrow(y):
    return 0.92 - 0.10 * smooth(200, 400, y)


def hollow(dome, q):
    p, turn = dome.seen(q), np.hypot(*q.T)
    gap = 64 - 12 * smooth(480, 690, p[:, 1]) - 25 * smooth(690, 768, shrink(p[:, :2])[:, 1])
    # At the chin the metal goes back and is thin, and the dark inside must not come through it.
    z = p[:, 2] - gap * (1 - smooth(62, 95, turn)) - ending(p[:, 1], turn)
    return np.column_stack([shrink(p[:, :2]), np.where(turn > 90, z * 0.8 + 6, z)])


def lining(dome, columns=16, rows=12):
    """The inner side of the metal beside the eyes. It is seen past the dark inside when he turns far."""
    turn, angle = np.meshgrid(np.linspace(57, 112, rows), np.radians(np.linspace(45, 150, columns)))
    p = dome.seen(np.column_stack([(turn * np.sin(angle)).ravel(), (turn * np.cos(angle)).ravel()]))
    p[:, :2] = MIDDLE + (p[:, :2] - MIDDLE) * 0.99
    return p, strips(columns, rows)


def pane(dome, left=-114, right=742, top=80, bottom=590, step=10):
    """What the eyes are drawn on. It lies on the dark inside and goes on past it for their glow in the notch."""
    xs, ys = np.arange(left, right + 1, step), np.arange(top, bottom + 1, step)
    x, y = [v.ravel() for v in np.meshgrid(xs, ys, indexing='ij')]
    p = np.column_stack([np.abs(x - 314) + 314, y])
    q = dome.find(grown(p))
    turn = np.hypot(*q.T)
    q *= (np.minimum(turn, 66) / np.maximum(turn, 1e-6))[:, None]
    tris = strips(len(xs), len(ys))
    return np.column_stack([x, y, hollow(dome, q)[:, 2] + 5]), tris


def outline_of(path):
    return np.array(max(json.load(open(path))['shell'], key=len))


__all__ = ['WALL', 'build', 'inner', 'lining', 'outline_of', 'pane', 'strips', 'surface', 'thickness', 'true']
