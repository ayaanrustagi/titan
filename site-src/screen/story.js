// What happens on the display, as functions of one number t, so it plays forwards and backwards alike.
import { layout } from "./layout.js";

const { panel, points, parts } = layout;
export const PT = panel[0] / points[0];

const NOTCH = { width: 179, height: 32, corner: 9, flare: 3.5 };
const OPEN = { wing: 78, height: 40, corner: 17, flare: 8 };
const EYES = 44;
/// The rim of the drop of night, in pixels.
const RIM = 46 * PT;
/// How far the island is open when the work is done.
const SETTLED = 0.88;

const middle = ({ at: [left, top, right, bottom] }) => [(left + right) / 2, (top + bottom) / 2];
/// The pointer of the person stays where it is. He has his own.
const REST = [1226 * PT, 604 * PT];
const START = [612 * PT, 74 * PT];
const ICON = [middle(parts.settings)[0] + 3 * PT, middle(parts.settings)[1] + 1 * PT];
/// The second half of the two pictures is the one called Dark.
const DARK = [parts.picked.at[0] + (parts.picked.at[2] - parts.picked.at[0]) * 0.745, parts.picked.at[1] + (parts.picked.at[3] - parts.picked.at[1]) * 0.38];
export const DOCK_ICON = middle(parts.settings);
/// From the picture called Dark to the farthest corner of the display.
const FAR = Math.hypot(Math.max(DARK[0], panel[0] - DARK[0]), Math.max(DARK[1], panel[1] - DARK[1]));

/// Every moment of the story: [start, end]. One symbol leaves the island before the next one comes.
const T = {
  open: [0.06, 0.135], wave: [0.085, 0.13], waveOut: [0.290, 0.304], click: [0.301, 0.322], clickOut: [0.795, 0.808], check: [0.805, 0.828],
  settle: [0.86, 0.94], toDock: [0.316, 0.404], agent: [0.312, 0.326], agentOut: [0.716, 0.738], tagOpen: [0.322, 0.338], tagOpenOut: [0.545, 0.56], tagPick: [0.565, 0.581], ring: 0.034, press: [0.412, 0.417], release: [0.427, 0.436],
  front: 0.44, window: [0.424, 0.545], toDark: [0.553, 0.662], pick: [0.676, 0.681], turn: [0.688, 0.805],
};

const clamp = (x) => Math.min(1, Math.max(0, x));
const part = (span, t) => clamp((t - span[0]) / (span[1] - span[0]));
const smooth = (x) => x * x * (3 - 2 * x);
const mix = (a, b, k) => a + (b - a) * k;
/// The speed of a hand: it starts and stops softly and is quickest in the middle.
const reach = (x) => x * x * x * (10 + x * (6 * x - 15));
/// Goes a little too far and comes back, like the system's own island.
const spring = (x) => 1 + 2.1 * (x - 1) ** 3 + 1.1 * (x - 1) ** 2;
const step = (span, t) => smooth(part(span, t));
/// Up and down again around one moment.
const bump = (at, t) => Math.exp(-(((t - at) / 0.008) ** 2));

// One pose that is filled again for every frame, so that playing makes no garbage.
const now = { pointer: REST, agent: { at: [0, 0], show: 0, scale: 1, open: 0, pick: 0, ring: 0 }, island: {}, night: { x: DARK[0], y: DARK[1], radius: -1, rim: 1, glass: 0 }, press: 0, front: 0, window: 0, picked: 0 };

/// Spreads once from the tip for every click: 0 not there, then up to 1.
const ring = (from, t) => (t > from && t < from + T.ring ? (t - from) / T.ring : 0);

function glide(from, to, bend, k) {
  const dx = to[0] - from[0], dy = to[1] - from[1], away = 4 * k * (1 - k) * bend;
  now.agent.at[0] = from[0] + dx * k - dy * away;
  now.agent.at[1] = from[1] + dy * k + dx * away;
}

function agent(t) {
  const it = now.agent;
  if (t < T.toDark[0]) glide(START, ICON, -0.09, reach(part(T.toDock, t)));
  else glide(ICON, DARK, -0.06, reach(part(T.toDark, t)));
  const gone = step(T.agentOut, t);
  it.show = step(T.agent, t) * (1 - gone);
  it.scale = mix(0.6, 1, spring(part(T.agent, t))) * (1 - 0.18 * Math.max(step(T.press, t) * (1 - step(T.release, t)), bump(T.pick[1], t)));
  it.open = step(T.tagOpen, t) * (1 - step(T.tagOpenOut, t));
  it.pick = step(T.tagPick, t) * (1 - gone);
  it.ring = Math.max(ring(T.press[1], t), ring(T.pick[1], t));
}

const opened = (t) => spring(part(T.open, t)) * mix(1, SETTLED, step(T.settle, t));
const wide = (open) => NOTCH.width + 2 * OPEN.wing * open;
const high = (open) => mix(NOTCH.height, OPEN.height, open);

function island(t) {
  const open = opened(t), k = clamp(open), it = now.island;
  it.wing = OPEN.wing * open;
  it.width = wide(open);
  it.height = high(open);
  it.corner = mix(NOTCH.corner, OPEN.corner, k);
  it.flare = mix(NOTCH.flare, OPEN.flare, k);
  it.wave = step(T.wave, t) * (1 - step(T.waveOut, t));
  it.click = step(T.click, t) * (1 - step(T.clickOut, t));
  it.check = step(T.check, t);
  it.tap = bump(T.press[1], t) + bump(T.pick[0], t);
}

/// The drop that turns the day into the night: its size, its rim, and how much it is still glass.
function night(t) {
  const x = part(T.turn, t), it = now.night;
  const radius = mix(x * x, smooth(x), 0.6) * (FAR + RIM);
  it.radius = x > 0 ? radius : -1e4;
  it.rim = Math.max(1, Math.min(RIM, radius * 0.7));
  it.glass = x > 0 ? 1 - smooth(clamp((x - 0.6) / 0.4)) : 0;
}

export function darkness(t) {
  const x = part(T.turn, t);
  return smooth(clamp(x * 1.12 - 0.06));
}

export const isListening = (t) => t > T.wave[0] && t < T.waveOut[1];

/// Everything at one moment. The same object comes back every time.
export function pose(t) {
  agent(t);
  island(t);
  night(t);
  now.press = step(T.press, t) * (1 - step(T.release, t));
  now.front = t < T.front ? 0 : 1;
  now.window = part(T.window, t);
  now.picked = step(T.pick, t);
  return now;
}

let place, placeAt = NaN;

/// Where the island is on the display, and where a pair of eyes belongs in its left wing. All 0..1, v down.
export function islandPlace(t) {
  if (t === placeAt) return place;
  const open = opened(t), width = wide(open), [w, h] = points;
  // Before the wing is there the eyes already have their final place, so that he flies towards a point that stands still.
  const wing = OPEN.wing * (t < T.settle[0] ? 1 : open);
  placeAt = t;
  place = {
    left: 0.5 - width / 2 / w, right: 0.5 + width / 2 / w, bottom: high(open) / h, open: clamp(open),
    eyes: { u: 0.5 - (NOTCH.width / 2 + wing * 0.5 - 1) / w, v: (OPEN.height * 0.5) / h, width: EYES / w },
  };
  return place;
}
