"""Makes art/head.bin and art/maps.webp.  python3 bake.py <paths.json from outline.swift> <shell-light.webp for the grain>"""
import json
import struct
import sys
from pathlib import Path
import numpy as np
from PIL import Image
import maps
import mesh
from shape import bowl, cubic

ART = Path(__file__).resolve().parent.parent / 'art'
UNIT = 50          # steps for one box unit
ROUND = 757        # below this the end of a cheek is round


def walls(edge, side, turn):
    """The thickness of the metal: from the rounded edge straight back. The last result is that way for each point of the edge."""
    n, rows = len(edge), len(mesh.WALL)
    points, deep, thick = np.repeat(edge, rows, 0), np.tile(mesh.WALL, n), mesh.thickness(edge[:, 1], turn)
    points[:, 2] -= deep * np.repeat(thick, rows)
    return points, np.repeat(np.column_stack([-side, np.zeros(n)]), rows, 0), deep, side * [-1, 1] * np.maximum(thick, 0.5)[:, None]


def metal(shell):
    dome, relief, isFan, strip, flat, tris = mesh.build(shell)
    n, rows = strip.shape[:2]
    q = np.vstack([flat, strip.reshape(-1, 2)])
    seen, plain, normal = mesh.surface(dome, relief, q)
    first = len(flat)
    edge = seen[first::rows]
    side = relief.near(edge[:, :2])[1]
    side[0] = [0, -1]
    back, facing, deep, thick = walls(edge, side, np.hypot(*strip[:, 0].T))
    last = len(seen)
    everything = [np.vstack([seen, back]), np.vstack([plain, np.repeat(plain[first::rows], len(mesh.WALL), 0)]), np.vstack([normal, facing])]
    # The walls come first, so that soft edges in front of them lie on them.
    index = np.vstack([mesh.strips(n, len(mesh.WALL), last), mesh.strips(n, rows, first)[:, ::-1], tris])
    place = dome.outward(q)
    # For smooth edges: the rest of the wall behind each point, how far the cut is, and how much a point may be pushed out.
    # The wall itself has -1 and the rest of the metal 99 as distance. At the round chin ends the strip runs along the outline,
    # where this distance says nothing: -1 as freedom keeps them solid.
    far, free = relief.near(seen[:, :2])[0], np.where(edge[:, 1] > ROUND, -1, np.where(isFan | (edge[:, 1] > ROUND - 3), 0, 1))
    ring = 1 - mesh.smooth(0, mesh.RINGS[-1], np.array(mesh.RINGS))
    beyond = np.vstack([np.column_stack([np.zeros((first, 2)), np.full(first, 99), mesh.smooth(8, 40, far[:first])]),
                        np.column_stack([np.repeat(thick, rows, 0), far[first:], np.where(free[:, None] < 0, -1, np.outer(free, ring)).ravel()]),
                        np.column_stack([np.repeat(thick, len(mesh.WALL), 0) * (1 - deep[:, None]), 0 * deep - 1, np.repeat(free, len(mesh.WALL))])])
    return dome, [*everything, np.vstack([place, np.repeat(place[first::rows], len(mesh.WALL), 0)])], np.concatenate([np.zeros(last), deep]), beyond, index, 6 * (n - 1) * (len(mesh.WALL) - 1)


def facing_front(points, tris):
    """Turns triangles so that all look out of the head."""
    a, b, c = (points[tris[:, i]] for i in range(3))
    return np.cross(b - a, c - a)


def turn_out(points, normals, tris):
    way = np.sum(facing_front(points, tris) * normals[tris].sum(1), 1)
    return np.where((way < 0)[:, None], tris[:, ::-1], tris)


def packed(parts):
    head, body = {}, b''
    for name, data in parts.items():
        kind = np.int16 if data.min() < 0 else np.uint16
        assert data.min() >= -32767 and data.max() <= 65535
        raw = np.round(data).astype(kind).tobytes()
        head[name] = [len(body), data.size, 'int16' if kind is np.int16 else 'uint16']
        body += raw + b'\0' * (-len(raw) % 4)
    return head, body


def opening():
    """The opening as the first version of the page draws it."""
    c = cubic
    right = np.vstack([c((314, 362), (368, 350), (470, 306), (566, 270)), c((566, 270), (572, 362), (528, 440), (452, 454)),
                       c((452, 454), (398, 464), (376, 486), (374, 534)), [[370, 768]]])
    return np.vstack([right, (right * [-1, 1] + [628, 0])[::-1]])


def main(paths, light):
    shell, inside = mesh.outline_of(paths), opening()
    dome, (seen, plain, normal, drawn), deep, beyond, index, wall = metal(shell)
    place, n1 = mesh.true(seen, normal)
    n0 = mesh.true(seen, plain)[1]
    index = turn_out(place, n1, index)
    hollow, hollow_index = mesh.inner(dome)
    lining, lining_index = mesh.lining(dome)
    middle = np.array([314, 380, -40])
    out = np.vstack([hollow - middle, middle - lining])
    hollow, hollow_index = np.vstack([hollow, lining]), np.vstack([hollow_index, lining_index + len(hollow)])
    pane, pane_index = mesh.pane(dome)
    hollow_place = mesh.true(hollow, out)[0]
    pane_place = mesh.true(pane, out[:1] * 0 + [0, 0, 1])[0]
    parts = {
        'metal': place * UNIT, 'metalNormal': n1 * 32767, 'metalPlain': n0 * 32767, 'metalDeep': deep * 255, 'metalPlace': (drawn - [314, 384]) * UNIT, 'metalBeyond': beyond * UNIT, 'metalIndex': index,
        'hollow': hollow_place * UNIT, 'hollowIndex': turn_out(hollow_place, out * [1, -1, 1], hollow_index),
        'pane': pane_place * UNIT, 'paneIndex': turn_out(pane_place, pane_place * 0 + [0, 0, 1], pane_index),
    }
    skull = bowl()
    skull = np.vstack([skull, (skull * [-1, 1] + [628, 0])[::-1]])
    stone = np.asarray(Image.open(light).convert('RGB'), dtype=float).mean(-1) / 255
    sheet, places = maps.atlas(maps.make(shell, inside, skull, dome, stone))
    sheet.save(ART / 'maps.webp', lossless=True, method=6)       # small steps would show on the wide shadows
    head, body = packed(parts)
    text = json.dumps({'unit': UNIT, 'wall': wall, 'lens': mesh.LENS, 'parts': head, 'maps': places, 'sheet': sheet.size}, separators=(',', ':')).encode()
    text += b' ' * (-len(text) % 4)
    (ART / 'head.bin').write_bytes(struct.pack('<I', len(text)) + text + body)
    print(len(place), 'points', len(index), 'triangles', (ART / 'head.bin').stat().st_size, 'bytes', (ART / 'maps.webp').stat().st_size, 'bytes', sheet.size)


if __name__ == '__main__':
    main(*sys.argv[1:])
