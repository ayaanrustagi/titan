"""Small drawings for the function row, the modifiers and the arrows, all in millimetres."""
from math import cos, pi, sin

STROKE = 0.3


class Ink:
    def __init__(self, pen, scale, x, y):
        self.pen, self.s, self.x, self.y = pen, scale, x, y

    def at(self, x, y):
        return ((self.x + x) * self.s, (self.y + y) * self.s)

    def line(self, *points, width=STROKE):
        dots = [self.at(*p) for p in points]
        self.pen.line(dots, fill=255, width=round(width * self.s), joint="curve")
        for x, y in points:
            self.disc(x, y, width / 2)

    def disc(self, x, y, r, fill=255):
        self.pen.ellipse([*self.at(x - r, y - r), *self.at(x + r, y + r)], fill=fill)

    def ring(self, x, y, r, width=STROKE):
        self.pen.ellipse([*self.at(x - r, y - r), *self.at(x + r, y + r)], outline=255, width=round(width * self.s))

    def shape(self, *points, fill=255):
        self.pen.polygon([self.at(*p) for p in points], fill=fill)

    def box(self, x, y, w, h, r=0.3, width=STROKE, fill=None):
        self.pen.rounded_rectangle([*self.at(x, y), *self.at(x + w, y + h)], round(r * self.s), outline=255,
                                   fill=fill, width=round(width * self.s))

    def curve(self, x, y, r, start, end, width=STROKE, squash=1.0):
        steps = [start + (end - start) * i / 40 for i in range(41)]
        self.line(*[(x + cos(a * pi / 180) * r * squash, y + sin(a * pi / 180) * r) for a in steps], width=width)


def _sun(core, ray):
    def draw(pen, scale, x, y):
        ink = Ink(pen, scale, x, y)
        ink.ring(0, 0, core)
        for i in range(8):
            a = i * pi / 4
            near, far = core + 0.62, core + 0.62 + ray
            ink.line((cos(a) * near, sin(a) * near), (cos(a) * far, sin(a) * far))
    return draw


def mission(pen, scale, x, y):
    ink = Ink(pen, scale, x, y)
    ink.box(-2.55, -1.2, 1.35, 2.4)
    ink.box(-0.75, -1.75, 3.3, 1.55)
    ink.box(-0.75, 0.25, 3.3, 1.5)


def search(pen, scale, x, y):
    ink = Ink(pen, scale, x, y)
    ink.ring(-0.35, -0.35, 1.5, 0.34)
    ink.line((0.8, 0.8), (1.95, 1.95), width=0.42)


def dictation(pen, scale, x, y):
    ink = Ink(pen, scale, x, y)
    ink.box(-0.68, -2.2, 1.36, 2.75, r=0.68)
    ink.curve(0, -0.35, 1.5, 0, 180)
    ink.line((0, 1.15), (0, 2.1))
    ink.line((-0.85, 2.1), (0.85, 2.1))


def moon(pen, scale, x, y):
    ink = Ink(pen, scale, x, y)
    ink.disc(0, 0, 1.95)
    ink.disc(0, 0, 1.95 - STROKE, fill=0)
    ink.disc(0.95, -0.95, 1.62)
    ink.disc(0.95 + STROKE * 0.5, -0.95 - STROKE * 0.5, 1.62, fill=0)
    ink.pen.rectangle([*ink.at(1.7, -3), *ink.at(3, 1.2)], fill=0)


def _double(direction):
    def draw(pen, scale, x, y):
        ink, d = Ink(pen, scale, x, y), direction
        for shift in (-2.35, 0.05):
            ink.shape((d * shift, -1.45), (d * (shift + 2.3), 0), (d * shift, 1.45))
    return draw


def play(pen, scale, x, y):
    ink = Ink(pen, scale, x, y)
    ink.shape((-2.3, -1.45), (0.1, 0), (-2.3, 1.45))
    for at in (0.6, 1.65):
        ink.pen.rectangle([*ink.at(at, -1.4), *ink.at(at + 0.58, 1.4)], fill=255)


def _speaker(waves):
    def draw(pen, scale, x, y):
        ink = Ink(pen, scale, x - 0.55 * min(waves, 2), y)
        ink.shape((-1.6, -0.62), (-0.7, -0.62), (0.55, -1.75), (0.55, 1.75), (-0.7, 0.62), (-1.6, 0.62))
        for i in range(waves):
            ink.curve(0.35, 0, 1.0 + i * 0.78, -42, 42)
    return draw


FUNCTION = [
    _sun(0.72, 0.18), _sun(0.95, 0.55), mission, search, dictation, moon,
    _double(-1), play, _double(1), _speaker(0), _speaker(1), _speaker(3),
]


def globe(pen, scale, x, y):
    ink, r, thin = Ink(pen, scale, x + 0.1, y - 0.1), 1.72, 0.17
    ink.ring(0, 0, r, 0.23)
    ink.line((0, -r + 0.1), (0, r - 0.1), width=thin)
    ink.line((-r + 0.1, 0), (r - 0.1, 0), width=thin)
    ink.curve(0, 0, r - 0.12, 0, 360, width=thin, squash=0.48)
    for side in (-1, 1):
        ink.curve(0, side * 2.55, 1.95, -53 if side > 0 else 53, -127 if side > 0 else 127, width=thin)


def control(pen, scale, x, y):
    Ink(pen, scale, x, y).line((-1.05, -0.35), (0, -1.4), (1.05, -0.35), width=0.27)


def option(pen, scale, x, y):
    ink = Ink(pen, scale, x, y)
    ink.line((-1.4, -1.25), (-0.5, -1.25), (0.55, 0.95), (1.4, 0.95), width=0.25)
    ink.line((0.4, -1.25), (1.4, -1.25), width=0.25)


def command(pen, scale, x, y):
    ink, a, r = Ink(pen, scale, x, y), 0.58, 0.5
    for sx, sy in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
        ink.ring(sx * (a + r - 0.12), sy * (a + r - 0.12), r + 0.12, 0.25)
    ink.pen.rectangle([*ink.at(-a, -a), *ink.at(a, a)], fill=0)
    for side in (-1, 1):
        ink.line((side * a, -a - 0.4), (side * a, a + 0.4), width=0.25)
        ink.line((-a - 0.4, side * a), (a + 0.4, side * a), width=0.25)


def arrows(pen, scale, name, w, h):
    half = h / 4 - 0.12
    size, tall = 0.92, 1.55
    if name == "up down":
        up, down = Ink(pen, scale, w / 2, half), Ink(pen, scale, w / 2, h - half)
        up.shape((-size, tall / 2), (size, tall / 2), (0, -tall / 2))
        return down.shape((-size, -tall / 2), (size, -tall / 2), (0, tall / 2))
    side = 1 if name == "right" else -1
    ink = Ink(pen, scale, w / 2, h - half)
    return ink.shape((-side * tall / 2, -size), (-side * tall / 2, size), (side * tall / 2, 0))
