// What his eyes do on their own: moods, blinking, looking around. The numbers are those of the app (macos/Mood.swift).
import gsap from "gsap";
import { damp } from "./track.js";

export const MOODS = {
  ready: { glow: [26, 97, 255], open: 1, arch: 0, level: 0, smile: 0 },
  listening: { glow: [26, 97, 255], open: 1.22, arch: 0.55, level: 4, smile: 0 },
  working: { glow: [255, 106, 20], open: 0.72, arch: 0, level: 0, smile: 0 },
  done: { glow: [18, 199, 90], open: 1, arch: 1.25, level: 21, smile: 1 },
  stopped: { glow: [255, 42, 34], open: 0.72, arch: 0.15, level: 34, smile: 0 },
};
const SHUT = { open: 0.05, smile: 0, arch: 0 };

export function createLife(face, isStill) {
  const { eyes, sweep } = face;
  let mood = null, change, blink, glance = 0;
  const wants = { x: 0, y: 0 }, target = { x: 0, y: 0, isSet: false }, turnWants = { yaw: 0, pitch: 0 };
  /// Extra squash from a poke.
  const dent = { value: 0 };

  function show(next, from) {
    if (next === mood) return;
    const isFirst = mood === null, { glow, ...shape } = MOODS[next], color = { r: glow[0], g: glow[1], b: glow[2] };
    mood = next;
    change?.kill();
    if (isStill) { Object.assign(eyes, color, shape, { lit: 1 }); return; }
    const opens = isFirst ? 0.45 : 0.16;
    change = gsap.timeline()
      .to(eyes, { ...SHUT, lit: 0, duration: 0.1, ease: "power1.out" })
      .set(eyes, color, opens)
      .to(eyes, { ...shape, lit: 1, duration: 0.55, ease: "back.out(1.8)" }, opens);
    if (from) {
      Object.assign(sweep, from, color, { radius: 0 });
      gsap.fromTo(sweep, { radius: 20, strength: 0.85 }, { radius: 1050, strength: 0, duration: 0.95, ease: "power2.out", overwrite: true });
    }
    blinkSoon();
  }

  function blinkSoon() {
    blink?.kill();
    blink = gsap.delayedCall(mood === "working" ? 1.25 : gsap.utils.random(2.6, 5.5), () => {
      const { open, smile, arch } = MOODS[mood];
      if (mood === "working") glance = glance > 0 ? -0.75 : 0.75;
      if (!change?.isActive()) {
        change = gsap.timeline().to(eyes, { ...SHUT, duration: 0.085, ease: "power1.in" })
          .to(eyes, { open, smile, arch, duration: 0.2, ease: "power2.out" });
      }
      blinkSoon();
    });
  }

  function poke() {
    if (isStill) return;
    const { glow, ...shape } = MOODS[mood];
    change?.kill();
    change = gsap.timeline()
      .to(eyes, { open: 1.5, arch: 0.9, smile: 0, level: 0, duration: 0.26, ease: "back.out(2.2)" })
      .to(eyes, { ...shape, duration: 0.5, ease: "back.out(1.5)" }, 0.8);
    gsap.timeline().to(dent, { value: 1, duration: 0.09 }).to(dent, { value: 0, duration: 0.7, ease: "elastic.out(1, 0.42)" });
  }

  /// `held` is 1 while he is in the notch, where the head has to lie flat on the display.
  function update(dt, time, held) {
    const isBusy = mood === "working";
    eyes.x = damp(eyes.x, isBusy ? (target.isSet ? target.x : glance) : wants.x, 11, dt);
    eyes.y = damp(eyes.y, isBusy ? (target.isSet ? target.y : 0.2) : wants.y, 11, dt);
    eyes.voice = mood === "listening" ? 0.35 + 0.3 * Math.sin(time * 9) * Math.sin(time * 3.7) : damp(eyes.voice, 0, 14, dt);
    // The head follows the eyes, later and less than they move.
    const breath = isStill ? 0 : Math.sin(time * 0.9) * 0.012, free = 1 - held;
    turnWants.yaw = damp(turnWants.yaw, wants.x * 0.2, 4.2, dt);
    turnWants.pitch = damp(turnWants.pitch, wants.y * 0.1 + breath, 4.2, dt);
    return { yaw: turnWants.yaw * free, pitch: turnWants.pitch * free, dent: dent.value };
  }

  return {
    show, poke, update,
    /// While he works he keeps his eyes on one thing, here the pointer on the display.
    watch(x, y, isSet) { Object.assign(target, { x, y, isSet }); },
    look: (x, y) => Object.assign(wants, { x, y }),
    get mood() { return mood; },
  };
}
