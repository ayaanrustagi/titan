// One clock for everything: the scroll is smoothed once, and page, face and MacBook all follow that one number.
import gsap from "gsap";
import Lenis from "lenis";
import { createAura } from "./aura.js";
import { createFace } from "./face/index.js";
import { createLife } from "./life.js";
import { createRoom } from "./room.js";
import { createStage } from "./stage.js";
import { createStory } from "./story.js";
import { clamp, damp } from "./track.js";
import { createWords, type } from "./words.js";

const $ = (s) => document.querySelector(s), all = (s) => [...document.querySelectorAll(s)], state = document.documentElement.classList;
const isStill = matchMedia("(prefers-reduced-motion: reduce)").matches, art = "art/";

async function start() {
  const canvas = $("#stage"), stage = createStage(canvas), { renderer, view } = stage;
  const size = {}, notch = { x: 0, y: 0, width: 1 }, lean = { x: 0, y: 0 }, head = {};
  const aura = createAura();
  let story, words, laptop, screen, lenis, life, face, room, last = 0, lastX = 0, lastY = 0, arrival = 0, isPointing = false, isHappy = false;
  const buttons = all(".words button");
  let chosen = 0, isChosen = false;

  /// The canvas is as high as a phone's window without its bars, and so is a screen of the page.
  function fit() {
    const vw = document.documentElement.clientWidth, vh = canvas.clientHeight;
    Object.assign(size, { vw, vh, isSmall: vw <= 820, work: $("#work").offsetTop, eyes: $("#eyes").offsetTop, get: $("#get").offsetTop, end: document.documentElement.scrollHeight - vh });
    stage.resize(vw, vh);
    story = createStory(size);
  }

  function measure() {
    fit();
    words?.kill();
    gsap.set(".pitch, .says span, .says i, .moods, .moods h2, .words button, .ask .line > span, .ask .go, .ask p, .facts li", { clearProps: "all" });
    words = createWords(size, isStill);
  }

  /// Without motion there are only four pictures, one for each part of the page. Each comes and goes with its words, like any picture on a page:
  /// its moment in the story, from where to where it stands still, and where its part ends.
  function picture() {
    const { vh, work, eyes, get, end } = size;
    if (scrollY < work - vh * 0.5) return [0, 0, 0, work];
    if (scrollY < eyes - vh * 0.5) return [work / vh + 1.45, work, eyes - vh, eyes];
    return scrollY < get - vh * 0.6 ? [eyes / vh, eyes, eyes, get] : [story.end, end, end, Infinity];
  }
  const place = () => (isStill ? picture()[0] : lenis.animatedScroll / size.vh);
  function still() {
    const [, from, to, floor] = picture();
    return { shift: clamp(scrollY, from, to) - scrollY, floor: floor - scrollY };
  }

  function feel(p) {
    const mood = isHappy ? "done" : story.mood(p, buttons[chosen].dataset.mood);
    if (mood !== life.mood) life.show(mood, { x: 440, y: 730 });
  }

  /// Where the notch is. His way leads there long before the MacBook can be seen, so this is needed at every point of the scroll.
  function aim(p, pose) {
    if (!laptop) return Object.assign(notch, stage.guessNotch(pose));
    stage.placeLaptop(laptop, pose);
    Object.assign(notch, stage.findNotch(laptop, screen.island(story.job(p)).eyes, pose.width));
  }

  function loop(ms) {
    requestAnimationFrame(loop);
    frame(ms);
  }

  function frame(ms) {
    const dt = clamp((ms - last) / 1000, 0.001, 0.05);
    if (!document.hidden) stage.watch(ms - last);
    last = ms;
    lenis?.raf(ms);
    const p = place(), time = ms / 1000, scroll = isStill ? scrollY : p * size.vh, { shift, floor } = isStill ? still() : { shift: 0, floor: Infinity };
    words.time(p);
    feel(p);
    const pose = story.laptop(p), hasLaptop = Boolean(laptop) && pose.isVisible;
    pose.y += shift;
    // On a slow network the MacBook comes when somebody is already looking at its place, so it fades in.
    if (laptop) arrival = isStill ? 1 : clamp(arrival + dt * 2);
    pose.opacity *= arrival * arrival * (3 - 2 * arrival);
    aim(p, pose);
    if (hasLaptop) {
      const t = story.job(p);
      laptop.setOpacity(pose.opacity);
      screen.set(t);
      screen.update(renderer, time);
      const night = screen.dark(t);
      laptop.setGlow(0.72 - night * 0.3, 0.8 - night * 0.25, 1, 1 - night * 0.55);
    }
    if (hasLaptop && pose.isStory) {
      const { u, v } = screen.pointer(story.job(p)), { eyes } = screen.island(story.job(p));
      life.watch(clamp((u - eyes.u) / 0.32, -1, 1), clamp((v - eyes.v) / 0.7, 0, 1), true);
    } else life.watch(0, 0, false);
    const at = story.face(p, notch);
    if (at.held === 0) at.y += shift;
    // Leaning comes from how fast he really moves, so it starts and ends with the movement.
    if (!isStill) {
      lean.x = damp(lean.x, clamp((at.x - lastX) / dt / 2600, -0.3, 0.3), 7, dt);
      lean.y = damp(lean.y, clamp((at.y - lastY) / dt / 3200, -0.22, 0.22), 7, dt);
    }
    [lastX, lastY] = [at.x, at.y];
    const free = 1 - at.held;
    Object.assign(head, life.update(dt, time, at.held), { leanYaw: lean.x * free, leanPitch: lean.y * free, leanRoll: -lean.x * 0.35 * free });
    stage.placeFace(face, at, head);
    face.shell = at.shell;
    face.eyes.gap = 208 - 132 * at.held;
    // Without motion the rooms simply lie one above the other.
    const from = isStill ? size.eyes - scroll : -1e5, to = isStill ? size.get - scroll : 1e5, light = isStill ? 1 : story.light(p);
    const bright = room.at(light), free_ = at.shell * (1 - bright);
    Object.assign(face.stone, { from, to, amount: bright });
    aura.set(face.eyes, face.object.position, at.h, hasLaptop ? 0.42 * pose.opacity * free_ : 0, isStill ? 0 : 0.1 * free_);
    face.update(view);
    room.set(size.vw, size.vh, { from, to, light, x: at.x, y: isStill ? size.vh / 2 : at.y, scroll });
    stage.draw(room, hasLaptop, floor);
    Object.assign(size, { faceX: at.x, faceY: at.y, faceH: at.h, shell: at.shell });
  }

  function listen() {
    let back, width = innerWidth, wait;
    addEventListener("resize", () => {
      // Phones change the height all the time while their address bar hides.
      if (innerWidth === width && matchMedia("(pointer: coarse)").matches) return;
      width = innerWidth;
      fit();
      clearTimeout(wait);
      wait = setTimeout(measure, 120);
    });
    // The graphics card can be taken away, for example from a tab that sleeps. Then the page is plain, and starts again when the card is back.
    canvas.addEventListener("webglcontextlost", () => state.replace("ready", "flat"));
    canvas.addEventListener("webglcontextrestored", () => { if (performance.now() > 10000) location.reload(); });
    addEventListener("pointermove", (e) => {
      if (e.pointerType === "touch" || isStill) return;
      isPointing = true;
      clearTimeout(back);
      back = setTimeout(() => { isPointing = false; life.look(0, 0); }, 2600);
      life.look(clamp((e.clientX - size.faceX) / (size.vw * 0.36), -1, 1), clamp((e.clientY - size.faceY + size.faceH * 0.07) / (size.vh * 0.42), -1, 1));
    }, { passive: true });
    addEventListener("click", (e) => {
      if (e.target.closest("a, button") || size.shell < 0.5) return;
      if (Math.hypot((e.clientX - size.faceX) / (size.faceH * 0.4), (e.clientY - size.faceY) / (size.faceH * 0.5)) < 1) life.poke();
    });
    all(".go").forEach((b) => ["pointerenter", "pointerleave"].forEach((kind, i) => b.addEventListener(kind, () => { isHappy = i === 0; })));
    const mark = () => buttons.forEach((b, i) => b.setAttribute("aria-pressed", i === chosen));
    buttons.forEach((b, i) => b.addEventListener("click", () => { chosen = i; isChosen = true; mark(); }));
    mark();
    setInterval(() => {
      if (isStill || isChosen || document.hidden || Math.abs(scrollY - size.eyes) > size.vh * 0.5) return;
      chosen = (chosen + 1) % buttons.length;
      mark();
    }, 2100);
  }

  function enter() {
    // On a slow network the words are there before him, see site.css. Then they stay where they are.
    const isWaiting = getComputedStyle($(".bar")).opacity === "0";
    state.add("ready");
    if (isStill) { $("#typed").textContent = "Make it dark"; return; }
    if (isWaiting) {
      $("#typed").textContent = "";
      gsap.from("h1 .line > span", { yPercent: 115, duration: 0.95, stagger: 0.11, ease: "power4.out", delay: 0.25 });
      gsap.from(".bar", { y: 60, scale: 0.86, opacity: 0, duration: 0.8, ease: "back.out(1.4)", delay: 0.6 });
    }
    gsap.delayedCall(1.4, () => type($("#typed"), () => !isPointing && scrollY < size.vh * 0.2, life.look));
  }

  /// The MacBook is far below the first screen, so it loads and warms up after he has opened his eyes.
  async function bringLaptop() {
    const [{ createLaptop }, { createScreen }] = await Promise.all([import("./laptop/index.js"), import("./screen/index.js")]);
    const [body, display] = await Promise.all([createLaptop(renderer, { art: `${art}laptop/` }), createScreen(renderer, { art: `${art}screen/` })]);
    body.setScreen(display.texture);
    for (const t of [0, 0.5, 1]) { display.set(t); display.update(renderer, 0); }
    stage.desk.add(body.object);
    stage.placeLaptop(body, story.laptop(size.work / size.vh));
    await renderer.compileAsync(stage.desk, stage.camera);
    // Drawn once for real, half see-through and whole, and painted over at once. Otherwise its first frame comes late.
    for (const opacity of [0.5, 1]) {
      body.setOpacity(opacity);
      renderer.render(stage.desk, stage.camera);
    }
    [laptop, screen] = [body, display];
    frame(last + 1);
  }

  [face, room] = await Promise.all([createFace(renderer, { art: `${art}face/` }), createRoom(art)]);
  stage.front.add(aura.mesh, face.object);
  life = createLife(face, isStill);
  if (!isStill) lenis = new Lenis({ lerp: 0.115, wheelMultiplier: 1, anchors: true });
  measure();
  listen();
  await renderer.compileAsync(stage.front, stage.camera);
  requestAnimationFrame((ms) => { last = ms; loop(ms); enter(); });
  document.fonts.ready.then(measure);
  await bringLaptop();
  window.titan = { size, view, renderer, frame, notch, place, lenis };
}

start().catch((error) => {
  console.error(error);
  state.add("flat");
});
