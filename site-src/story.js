// Where everything is, for every point of the scroll. Places are counted in screens.
import { clamp, mix, mixSize, track } from "./track.js";

/// Screens after the start of the work section.
const RISE = -0.8, LOOK = 0.24, LEAVE = 1.46;
/// The story on the display. The notch is open before he gets there, and he listens until the camera moves back.
const JOB = [[-0.2, 0], [-0.06, 0.06], [0.09, 0.135], [0.38, 0.296], [0.52, 0.318], [1.46, 1]];
/// Height of the face for a pair of eyes that is one wide, when they sit close together (gap 76).
const FACE_FOR_EYES = 768 / 336, EYES_ABOVE_MIDDLE = (384 - 328) / 768;

export function createStory(size) {
  const { vw, vh, isSmall } = size, work = size.work / vh, room = size.eyes / vh, get = size.get / vh, end = size.end / vh;
  const at = (offset) => work + offset, pinned = room - work - 1;

  const hero = { x: vw / 2, y: vh * (isSmall ? 0.4 : 0.52), h: Math.min(vh * (isSmall ? 0.72 : 1.18), vw * (isSmall ? 1.3 : 0.98)) };
  const inRoom = isSmall ? { x: vw / 2, y: vh * 0.29, h: vh * 0.46 } : { x: vw * 0.28, y: vh * 0.5, h: Math.min(vh * 0.88, vw * 0.56) };
  const home = isSmall ? { x: vw / 2, y: vh * 0.86, h: vh * 0.56 } : { x: vw / 2, y: vh * 0.9, h: Math.min(vh * 0.86, vw * 0.58) };

  // The camera: where the notch is on the screen and how wide the display is.
  const wide = Math.min(vh * 0.86, vw * 0.8), full = isSmall ? vw * 1.62 : Math.min(vh * 1.16, vw * 0.9);
  const top = vh * (isSmall ? 0.15 : 0.055);
  const close = wide * (isSmall ? 2.7 : 2.3), down = vh * (isSmall ? 0.24 : 0.27);
  const zoom = track([[at(-0.02), wide], [at(LOOK), close], [at(0.36), close], [at(0.58), full], [at(1.34), full], [at(pinned), wide]].map(([p, w]) => [p, Math.log(w)]));
  const notchDown = track([[at(-0.02), 0], [at(LOOK), down], [at(0.36), down], [at(0.58), 0]]);
  // On a phone the display is wider than the window, so the camera moves over to where he works.
  const pan = track([[at(0.4), 0], [at(0.6), 1], [at(1.34), 1], [at(1.62), 0]]);
  const rise = track([[at(RISE), 0], [at(-0.02), 1]]);
  const lid = track([[at(-0.68), 2], [at(0.06), 108]]);
  const swing = track([[at(-0.7), 0.5], [at(0.04), 0]]);

  const dive = track([[0.05, 0], [at(LOOK), 1]]);
  const job = track(JOB.map(([p, t]) => [at(p), t])), enter = track([[at(0.03), 0], [at(0.17), 1]]);
  const leave = track([[at(LEAVE), 0], [room - 0.05, 1]]);
  // The light comes on once the MacBook is gone, and goes out before the last words come.
  const light = track([[at(2.02), 0], [at(2.5), 1], [room + 0.14, 1], [room + 0.54, 0]]);
  const fade = track([[at(1.62), 1], [at(2.06), 0]]);
  const go = track([[room + 0.1, 0], [Math.min(end, get) - 0.3, 1]]);

  return {
    hero, inRoom, home, end,
    job, light,
    /// Where he belongs, given the place of the eyes on the display.
    face(p, notch) {
      const d = dive(p), l = leave(p), g = go(p);
      const inNotch = { x: notch.x, y: notch.y + notch.width * FACE_FOR_EYES * EYES_ABOVE_MIDDLE, h: notch.width * FACE_FOR_EYES };
      let a = hero, b = inNotch, t = d, bow = vh * 0.1, sag = 0;
      if (g > 0) [a, b, t, bow] = [inRoom, home, g, 0];
      else if (l > 0) [a, b, t, bow, sag] = [inNotch, inRoom, l, -vh * 0.05, vh * 0.3];
      const arc = Math.sin(Math.PI * t);
      const held = g > 0 ? 0 : l > 0 ? clamp(1 - l * 7) : enter(p);
      return {
        x: mix(a.x, b.x, t) + arc * bow * (isSmall ? 0.4 : 1), y: mix(a.y, b.y, t) + arc * sag, h: mixSize(a.h, b.h, t),
        held, shell: 1 - held * held * (3 - 2 * held), lean: arc,
      };
    },
    laptop(p) {
      return {
        width: Math.exp(zoom(p)), x: vw / 2 - (isSmall ? pan(p) * vw * 0.25 : 0), y: mix(vh * 1.12, top, rise(p)) + notchDown(p) + (1 - fade(p)) * vh * 0.1,
        lid: lid(p), swing: swing(p), opacity: fade(p), isStory: p > at(0) && p < at(LEAVE + 0.1), isVisible: p > at(RISE) && p < at(2.06),
      };
    },
    mood(p, chosen) {
      if (p > at(0.18) && p < at(LEAVE + 0.06)) {
        const t = job(p);
        return t < 0.3 ? "listening" : t < 0.79 ? "working" : "done";
      }
      return p > room - 0.55 && p < room + 0.5 ? chosen : "ready";
    },
  };
}
