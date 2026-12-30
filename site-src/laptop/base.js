import { mergeGeometries } from "three/addons/utils/BufferGeometryUtils.js";
import { BASE, BASE_EDGE, BODY, FEET, AXIS_Y, THUMB, WELL } from "./sizes.js";
import { inset, roundedRect } from "./outline.js";
import { DECK, WALL, bevelled, bottomRound, edgeBevel, face, holeBevel, loft } from "./shape.js";

const HOLE_BEVEL = 0.26;
const SCOOP_STEPS = 6;
const SCOOP_ANGLES = [0.8, 0.66];   // the scoop starts steeper under the deck than it ends
const SCOOP_BELLY = 0.53, SCOOP_SHADE = 1.3;
const FILLET = 0.12, FLARE_STOPS = 18;
const EDGE_LINE = [3, 1.3], LIP_LINE = 1.9;      // from afar the deck edge is one bright line; [front edge, notch]
const LIP = 0.2;               // small bevel where the thumb notch meets the front wall
const EDGE_LIFT = 0.6;         // the cut edge is polished brighter than the blasted faces
const PROUD = 0.02;            // port faces sit this far out of the wall
const PORT_Y = 5.75;

const TOP = BASE.top;
const centerZ = (BASE.rear + BASE.front) / 2;

const wellOutline = roundedRect({
  width: WELL.width, depth: WELL.depth, corner: WELL.corner, centerZ: WELL.rear + WELL.depth / 2, steps: 6,
});

// The thumb notch: how much of its depth is reached at x, and how fast that changes. Seen from
// above and from the front, its ends start with a tiny rounding and then run out in a wide curve.
function notchAt(x) {
  const { width, flare } = THUMB, t = Math.max(0, (width / 2 - Math.abs(x)) / flare);
  const along = Math.min(1, t < FILLET ? t * t / (2 * FILLET) : t - FILLET / 2), pace = Math.min(1, t / FILLET);
  return { amount: 1 - (1 - along) ** 3, slope: -Math.sign(x) * 3 * (1 - along) ** 2 * pace / flare };
}

function notchStops() {
  const flare = Array.from({ length: FLARE_STOPS }, (_, i) => THUMB.width / 2 - THUMB.flare * (1 + FILLET / 2) * (i / (FLARE_STOPS - 1)) ** 1.7);
  return [...flare, ...flare.slice().reverse().map((x) => -x)];
}

// The outline of the deck, which steps back at the thumb notch, with `amount` added.
function deckStation(station) {
  if (station.nz < 0.999) return { ...station, amount: 0 };
  const { amount, slope } = notchAt(station.x), lean = THUMB.depth * slope, long = Math.hypot(lean, 1);
  return { x: station.x, z: station.z - THUMB.depth * amount, nx: lean / long, nz: 1 / long, amount };
}

const curve = (a, b, c, t) => a * (1 - t) ** 2 + 2 * b * t * (1 - t) + c * t * t;
const slopeSide = (angle, way) => ({ in: -Math.cos(angle) * way, y: -Math.sin(angle) * way, out: Math.sin(angle), up: Math.cos(angle) });

const bare = ({ in: by, y, bend, at }) => ({ in: by, y, bend, at, shade: SCOOP_SHADE });   // its normal gets averaged

// Deck edge, scoop of the thumb notch (nothing at all outside it), lip, front wall, underside.
function baseProfile(station) {
  const deck = deckStation(station), { amount } = deck, { bevel, bottomInset, bottomRise } = BASE_EDGE;
  const [steep, shallow] = SCOOP_ANGLES, down = slopeSide(steep + (Math.PI / 2 - steep) * (1 - amount), 1);
  const top = edgeBevel({ in: 0, y: TOP }, bevel, DECK, down, { at: deck, line: EDGE_LINE[0] + (EDGE_LINE[1] - EDGE_LINE[0]) * amount, shade: ({ out, up }) => 1 + EDGE_LIFT * out * up * 2 });
  const from = { in: THUMB.depth * amount + down.in * bevel, y: TOP + down.y * bevel };
  const to = { in: 0, y: TOP - bevel - (THUMB.height - bevel) * amount };
  const scoop = Array.from({ length: SCOOP_STEPS + 1 }, (_, i) => {
    const t = i / SCOOP_STEPS;
    return { in: curve(from.in, from.in * SCOOP_BELLY, to.in, t), y: curve(from.y, (from.y + to.y) / 2, to.y, t), shade: SCOOP_SHADE };
  });
  const lip = edgeBevel(to, LIP * amount, slopeSide(shallow, -1), WALL, { line: LIP_LINE });
  const inner = [bare(top.after), ...scoop.slice(1, -1), bare(lip.before), ...lip.rows, lip.after];
  return [
    ...top.rows, ...(amount > 0 ? inner : inner.map(() => top.after)),
    ...bottomRound(bottomInset, bottomRise, BASE.bottom, 8),
  ];
}

const outline = roundedRect({
  width: BODY.width, depth: BODY.depth, corner: BODY.corner, centerZ, steps: 16, frontStops: notchStops(),
});

const ringAt = (stations, by) => stations.map((s) => inset(s, by));

export function baseShell() {
  const underside = face(ringAt(outline, BASE_EDGE.bottomInset), BASE.bottom, { down: true });
  return mergeGeometries([loft(outline, baseProfile), underside]);
}

// The trackpad is drawn by the shader: its hairline gap is thinner than a pixel most of the time.
export function baseMetal() {
  const deck = outline.map((s) => bevelled(deckStation(s), BASE_EDGE.bevel));
  const holes = [wellOutline.map((s) => bevelled(s, -HOLE_BEVEL))];
  return mergeGeometries([
    baseShell(),
    face(deck, TOP, { holes }),
    loft(wellOutline, () => holeBevel(HOLE_BEVEL, TOP)),
  ]);
}

// Everything black that belongs to the base, apart from the keys.
export function baseDark() {
  const wall = [{ in: 0, y: WELL.floor, shade: 0.5 }, { in: 0, y: TOP - HOLE_BEVEL, shade: 0.5, bend: { in: 0, y: -1, size: HOLE_BEVEL } }];
  return [
    loft(wellOutline, () => wall),
    face(ringAt(wellOutline, 0), WELL.floor, { shade: 0.5 }),
    ...ports(), ...feet(), hingeBar(),
  ];
}

function port(side, z, width, height, { proud = PROUD, shade = 0.12 } = {}) {
  const pill = roundedRect({ width: height, depth: width, corner: height / 2 / 1.02, steps: 5 });
  const cap = face(pill.map((p) => ({ x: p.x, z: p.z })), 0, { shade });
  cap.rotateZ(-side * Math.PI / 2);
  return cap.translate(side * (BODY.width / 2 + proud), PORT_Y, z);
}

function ports() {
  const tongue = { proud: PROUD * 2, shade: 1.6 };
  const usb = [38, 51].flatMap((z) => [port(-1, z, 8.9, 2.9), port(-1, z, 6.4, 0.7, tongue)]);
  const magsafe = [port(-1, 21.5, 14.4, 2.9), port(-1, 21.5, 9.6, 0.9, tongue)];
  return [...usb, ...magsafe, port(1, 21.5, 3.1, 3.1)];
}

function feet() {
  return [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([sx, sz]) => {
    const foot = roundedRect({ width: 15, depth: 15, corner: 6.1, steps: 4 });
    const body = loft(foot, () => [{ in: 0, y: FEET, shade: 0.3 }, { in: 0.6, y: 0, shade: 0.3 }]);
    return body.translate(sx * 128, 0, centerZ + sz * 84);
  });
}

// Closes the gap between the deck and the lid.
function hingeBar() {
  const RADIUS = 1.9, SIDES = 12, half = 132;
  const bar = roundedRect({ width: half * 2, depth: RADIUS * 2, corner: 0.8, steps: 1 });
  const rows = Array.from({ length: SIDES }, (_, i) => {
    const a = i / (SIDES - 1) * Math.PI;
    return { in: RADIUS * (1 - Math.sin(a)) * 0.98, y: AXIS_Y + RADIUS * Math.cos(a), shade: 0.4 };
  });
  return loft(bar, () => rows).translate(0, 0, -0.9);
}
