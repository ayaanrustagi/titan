// Poses the 3D head and the MacBook of the website for the pictures in the README. See shoot.mjs.
import { createAura } from "../aura.js";
import { createFace } from "../face/index.js";
import { createLaptop } from "../laptop/index.js";
import { MOODS } from "../life.js";
import { createRoom } from "../room.js";
import { createScreen } from "../screen/index.js";
import { createStage } from "../stage.js";

const name = new URLSearchParams(location.search).get("pic");
document.documentElement.dataset.pic = name;
const w = innerWidth, h = innerHeight, $ = (s) => document.querySelector(s);

/// Heads: where, how tall, which mood, where they look (-1..1) and how they are turned. The MacBook: see stage.js.
const PICTURES = {
  hero: { heads: [{ x: 0, y: 288, h: 470, mood: "ready" }], glow: 0.16 },
  mac: { heads: [{ isInNotch: true, mood: "working", look: [0.9, 0.7] }], laptop: { width: 800, x: 874, y: 104, lid: 108, swing: -0.3, t: 0.7165 } },
  eyes: { light: 1, heads: [
    { x: 226, y: 352, h: 360, mood: "listening", look: [0.5, 0.1], yaw: 0.2 },
    { x: 600, y: 352, h: 360, mood: "working", look: [0, 0.4], pitch: 0.06 },
    { x: 974, y: 352, h: 360, mood: "done", look: [-0.3, 0], yaw: -0.2 },
  ] },
  asks: { heads: [{ x: 600, y: 222, h: 560, mood: "ready", look: [0, 0.9], pitch: 0.16 }], glow: 0.14 },
  looks: { light: 1, heads: [] },
  install: { light: 1, heads: [] },
};

const picture = PICTURES[name], isLight = picture.light === 1;
const stage = createStage($("#stage")), { renderer, view } = stage;
stage.resize(w, h);
const [face, room, aura] = [await createFace(renderer, { art: "art/face/" }), await createRoom("art/"), createAura()];
stage.front.add(aura.mesh, face.object);
room.set(w, h, { from: -1e5, to: 1e5, light: picture.light ?? 0, x: w / 2, y: h / 2, scroll: 0 });

let laptop, screen;
if (picture.laptop) {
  const pose = picture.laptop;
  [laptop, screen] = [await createLaptop(renderer, { art: "art/laptop/" }), await createScreen(renderer, { art: "art/screen/", isSmall: false })];
  laptop.setScreen(screen.texture);
  stage.desk.add(laptop.object);
  screen.set(pose.t);
  screen.update(renderer, 1);
  stage.placeLaptop(laptop, pose);
  laptop.setGlow(0.6, 0.72, 1, 0.8);
  stage.desk.updateMatrixWorld(true);
  stage.camera.updateMatrixWorld();
  // In the notch only his eyes are left. They lie on the display, so they are as slanted as its upper edge.
  const eyes = screen.island(pose.t).eyes, { x, y, width } = stage.findNotch(laptop, eyes, pose.width), tall = width * 768 / 336;
  const beside = stage.findNotch(laptop, { ...eyes, u: eyes.u + 0.02 }, pose.width), slant = Math.atan2(beside.y - y, beside.x - x);
  Object.assign(picture.heads[0], { x, y: y + tall * 56 / 768, h: tall, roll: slant });
}
await document.fonts.ready;
if (name === "hero") {
  // The letters stand as close to him as to each other.
  const head = picture.heads[0], half = head.h * 628 / 768 / 2, [left, right] = ["#left", "#right"].map((s) => $(s).getBoundingClientRect().width);
  const x = head.x = (w + left - right) / 2;
  $("#left").style.right = `${w - x + half + 12}px`;
  $("#right").style.left = `${x + half}px`;
}

function draw() {
  renderer.clear();
  renderer.render(room.scene, stage.camera);
  if (laptop) renderer.render(stage.desk, stage.camera);
  for (const { x, y, h: tall, mood, look = [0, 0], yaw = 0, pitch = 0, roll = 0, isInNotch = false } of picture.heads) {
    const { glow: [r, g, b], ...shape } = MOODS[mood];
    Object.assign(face.eyes, shape, { r, g, b, lit: 1, x: look[0], y: look[1], voice: 0, gap: isInNotch ? 76 : 208 });
    face.shell = isInNotch ? 0 : 1;
    face.stone = Object.assign(face.stone, { from: -1e5, to: 1e5, amount: isLight ? 1 : 0 });
    stage.placeFace(face, { x, y, h: tall }, { yaw, pitch, leanYaw: 0, leanPitch: 0, leanRoll: roll, dent: 0 });
    aura.set(face.eyes, face.object.position, tall, 0, isInNotch ? 0 : picture.glow ?? 0);
    face.update(view);
    renderer.clearDepth();
    renderer.render(stage.front, stage.camera);
  }
  requestAnimationFrame(draw);
}
draw();
await Promise.all([...document.images].map((image) => image.decode().catch(() => {})));
window.isReady = true;
