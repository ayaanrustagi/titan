"""The head as a surface: a dome behind the outline of the logo, with a keel, a soft fall towards the opening and a rounded edge.

Everything here is in "seen" space: x and y are where a point is in the drawing when he looks straight ahead
(box of 628 by 768, y down), z is towards the viewer. So the front view cannot differ from the drawing.
A point on the dome is named by q: its direction from the middle, and its angle from the front in degrees."""
import numpy as np
from scipy.ndimage import gaussian_filter1d
from scipy.spatial import cKDTree

MIDDLE = np.array([314.0, 345.0])
FRONT, BACK = 225.0, 262.0      # depth of the dome before and behind its outline
CHIN, CROWN = 56.0, 30.0        # the chin comes forward, the top of the skull goes back
TIP = 0.34                      # how much flatter the cheeks are where they end
END = 0.5                       # the same for their last bit, so their cut stays a straight line when he looks up
KEEL, KEEL_WIDTH = 15.0, 118.0
FALL, FALL_WIDTH = 10.0, 80.0   # soft fall towards the opening
EDGE = 9.0                      # width of the rounded edge
FAR = 124.0                     # how far the surface goes around, in degrees
SLANT = 0.62                    # the neck line rises towards the back


def cubic(a, b, c, d, n=160):
    t = np.linspace(0, 1, n)[:, None]
    a, b, c, d = map(np.array, (a, b, c, d))
    return (1 - t) ** 3 * a + 3 * (1 - t) ** 2 * t * b + 3 * (1 - t) * t * t * c + t ** 3 * d


def bowl():
    """Right half of the skull's outline from top to chin. The last piece is not in the drawing: he is cut off there."""
    pieces = [cubic((314, 0), (518, 0), (628, 140), (628, 320)), cubic((628, 320), (628, 450), (608, 540), (554, 626)),
              cubic((554, 626), (508, 696), (452, 740), (392, 768)), cubic((392, 768), (368.4, 779), (338, 790.4), (314, 790.4))]
    return np.vstack([p if i == 0 else p[1:] for i, p in enumerate(pieces)])


class Dome:
    def __init__(self):
        line = bowl() - MIDDLE
        angle, reach = np.arctan2(line[:, 0], -line[:, 1]), np.hypot(*line.T)   # 0 is up, pi is down
        self.grid = np.linspace(0, np.pi, 4001)
        self.reach = np.interp(self.grid, angle, reach)
        whole = np.concatenate([self.reach, self.reach[-2:0:-1]])
        self.calm = gaussian_filter1d(whole, 4000 * 14 / 180, mode='wrap')[:4001]

    def radius(self, angle, r):
        """The joints of the outline must not run over the whole dome as creases, so inside it is calmer."""
        a = np.abs(angle)
        w = np.clip((r - 0.35) / 0.6, 0, 1)
        w = w * w * (3 - 2 * w)
        return np.interp(a, self.grid, self.calm) * (1 - w) + np.interp(a, self.grid, self.reach) * w

    def seen(self, q, tip=TIP):
        """Seen place of points q (degrees). Without `tip` it is a plain egg, where no two places look the same way."""
        turn, angle = np.radians(np.hypot(*q.T)), np.arctan2(q[:, 0], q[:, 1])
        r = np.sin(turn)
        length = self.radius(angle, r) * r
        x, y = MIDDLE[0] + length * np.sin(angle), MIDDLE[1] - length * np.cos(angle)
        return np.column_stack([x, y, self.depth(turn, y, tip)])

    @staticmethod
    def depth(turn, y, tip):
        z = np.cos(turn) * (FRONT + (BACK - FRONT) * smooth(90, 125, np.degrees(turn))) * (1 - tip * smooth(400, 800, y))
        down = np.clip((y - MIDDLE[1]) / 423, 0, 1.2)
        up = np.clip((MIDDLE[1] - y) / 345, 0, 1.2)
        return z + CHIN * down ** 2 - CROWN * up ** 2

    def outward(self, q):
        """Places in the drawing for points of the head. What lies behind the outline goes on outside of it."""
        turn, p = np.hypot(*q.T), self.seen(q)[:, :2]
        edge = self.seen(q * (90 / np.maximum(turn, 1))[:, None])[:, :2]
        return np.where((turn > 90)[:, None], 2 * edge - p, p)

    def find(self, p):
        """The q of places on the front."""
        d = np.atleast_2d(p) - MIDDLE
        length, angle = np.hypot(*d.T), np.arctan2(d[:, 0], -d[:, 1])
        r = length / self.radius(angle, 0 * length + 1)
        for _ in range(30):
            r = length / self.radius(angle, np.clip(r, 0, 1))
        turn = np.degrees(np.arcsin(np.clip(r, 0, 1)))
        return np.column_stack([turn * np.sin(angle), turn * np.cos(angle)])

    def normal(self, q, tip=0, step=0.02):
        """Normal of the dome, y down."""
        a = self.seen(q + [step, 0], tip) - self.seen(q - [step, 0], tip)
        b = self.seen(q + [0, step], tip) - self.seen(q - [0, step], tip)
        n = np.cross(b, a)
        n /= np.linalg.norm(n, axis=1, keepdims=True)
        return np.where((np.sum(n * [0, 0, 1], 1) < 0)[:, None] & (np.hypot(*q.T) < 85)[:, None], -n, n)


def smooth(a, b, v):
    t = np.clip((v - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def ending(y, turn):
    """How far the last bit of the cheeks goes back."""
    return END * (1 - TIP) * FRONT * np.maximum(np.cos(np.radians(turn)), 0) * smooth(690, 790, y)


class Relief:
    """What lies on top of the dome. `edge` are close points on the cut, with the normals that point into the metal."""

    def __init__(self, edge, inward):
        self.tree, self.edge, self.inward = cKDTree(edge), edge, inward

    def near(self, p):
        """Distance to the cut, and the direction away from it."""
        far, i = self.tree.query(p)
        way = np.where((far > 0.3)[:, None], (p - self.edge[i]) / np.maximum(far, 1e-6)[:, None], self.inward[i])
        return far, way

    def lift(self, p, turn):
        """Height above the dome and its slope in x and y."""
        d, way = self.near(p)
        calm = 1 - smooth(74, 88, turn)
        x = np.maximum(p[:, 0] - MIDDLE[0], 0)
        k = np.clip(1 - x / KEEL_WIDTH, 0, 1)
        grow = smooth(10, 230, p[:, 1])
        h = KEEL * grow * k ** 2
        steep = np.clip((p[:, 1] - 10) / 220, 0, 1)
        slope = np.column_stack([-2 * KEEL * grow * k / KEEL_WIDTH, KEEL * k ** 2 * 6 * steep * (1 - steep) / 220])
        f = np.clip(1 - d / FALL_WIDTH, 0, 1)
        h, fall = h - FALL * f ** 3, 3 * FALL * f ** 2 / FALL_WIDTH
        e = np.clip(1 - d / EDGE, 0, 0.995)
        rest = np.sqrt(1 - e * e)            # steep at the cut, and it starts without a crease
        h, fall = h - EDGE * (np.arcsin(e) - e * rest) / 2, fall + e * e / rest
        h = h - ending(p[:, 1], turn)
        return h * calm, (slope + fall[:, None] * way) * calm[:, None]
