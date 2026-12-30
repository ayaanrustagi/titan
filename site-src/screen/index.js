// The display of the MacBook: a small flat scene that is drawn into a texture, only when something has changed.
import * as THREE from "three";
import { layout } from "./layout.js";
import * as code from "./shaders.js";
import { DOCK_ICON, PT, darkness, isListening, islandPlace, pose } from "./story.js";

const { panel, atlas, parts, marks, agent } = layout;
const SMALL = "(max-width: 820px)";
const DOCK = { left: 158, right: 1312, top: 881, bottom: 951, corner: 25 };
/// His pointer is drawn larger than in the app, so that its words can be read on a page.
const AGENT_ZOOM = 1.42;
/// Where the tags stand from the tip, in points: [left edge, middle]. Above it at the lower edge of the display.
const TAGS = { open: [22, -24], pick: [22, 32] };
const DOCK_COVER = 0.8;
const ICON_SHADE = 0.42;
/// A little more than the usual display, so that no frame is left out.
const WAVE_FPS = 70;
/// The part of the picture that the island can reach, in pixels from the top left corner.
const ISLAND = { left: panel[0] * 0.36, right: panel[0] * 0.64, bottom: 60 * PT };
const SPEECH = [0.55, 0.85, 1, 0.8, 0.5];
const COLORS = { blue: [0.659, 0.785, 1.0], orange: [1.0, 0.793, 0.697], green: [0.73, 0.923, 0.76] };

async function load(url, size) {
  const answer = await fetch(url);
  if (!answer.ok) throw new Error(`Cannot load ${url}: ${answer.status}`);
  const about = { premultiplyAlpha: "premultiply", colorSpaceConversion: "none" };
  if (size) Object.assign(about, { resizeWidth: size[0], resizeHeight: size[1], resizeQuality: "high" });
  return createImageBitmap(await answer.blob(), about);
}

function toTexture(renderer, bitmap, hasSizes) {
  const texture = new THREE.Texture(bitmap);
  texture.flipY = false;
  texture.colorSpace = THREE.NoColorSpace;
  texture.generateMipmaps = hasSizes;
  texture.minFilter = hasSizes ? THREE.LinearMipmapLinearFilter : THREE.LinearFilter;
  // Keeps the words readable while the genie squeezes the window from the sides only.
  if (hasSizes) texture.anisotropy = Math.min(8, renderer.capabilities.getMaxAnisotropy());
  texture.needsUpdate = true;
  renderer.initTexture(texture);
  // The graphics card has its own copy now.
  bitmap.close();
  return texture;
}

/// Five bars that move like speech: every bar has its own rhythm, and all rise and fall together with the words.
function levels(time, into) {
  const word = 0.5 + 0.5 * Math.sin(time * 2.9 + 1.3 * Math.sin(time * 1.7));
  for (let i = 0; i < into.length; i++) {
    const own = 0.5 + 0.28 * Math.sin(time * (8.1 + i * 1.37) + i * 2.1) + 0.22 * Math.sin(time * (13.3 - i * 0.9) + i * 4.4);
    into[i] = SPEECH[i] * Math.min(1, 0.16 + 1.25 * own * (0.4 + 0.6 * word));
  }
}

const unit = (cells = [1, 1]) => new THREE.PlaneGeometry(1, 1, ...cells).translate(0.5, 0.5, 0);
const inside = ([left, top, right, bottom], [w, h]) => new THREE.Vector4(left / w, top / h, right / w, bottom / h);

function createLayers(pictures) {
  const scene = new THREE.Scene(), square = unit();
  const shared = { uPanel: { value: new THREE.Vector2(...panel) }, uNight: { value: new THREE.Vector4() }, uGlass: { value: 0 }, uMarks: { value: pictures.marks } };
  const desk = { uLight: { value: pictures.deskLight }, uDark: { value: pictures.deskDark } };
  const sheet = { uLight: { value: pictures.partsLight }, uDark: { value: pictures.partsDark } };
  let order = 0;

  function add(at, from, fragmentShader, uniforms, vertexShader = code.flat, geometry = square) {
    const material = new THREE.ShaderMaterial({
      vertexShader, fragmentShader, transparent: true, premultipliedAlpha: true, depthTest: false, depthWrite: false, side: THREE.DoubleSide,
      uniforms: { ...shared, uAt: { value: new THREE.Vector4(...at) }, uIn: { value: from }, uShow: { value: 1 }, uShade: { value: 0 }, ...uniforms },
    });
    const mesh = new THREE.Mesh(geometry, material);
    mesh.frustumCulled = false;
    mesh.renderOrder = order++;
    scene.add(mesh);
    return { mesh, ...material.uniforms };
  }

  function addPart(name, uniforms, ...rest) {
    const { at, in: [x, y] } = parts[name];
    return add(at, inside([x, y, x + at[2] - at[0], y + at[3] - at[1]], atlas), code.piece, { ...sheet, ...uniforms }, ...rest);
  }

  const whole = [0, 0, ...panel], bar = [DOCK.left, DOCK.top, DOCK.right, DOCK.bottom].map((v) => v * PT);
  bar[1] = panel[1] - (956 - DOCK.top) * PT;
  bar[3] = panel[1] - (956 - DOCK.bottom) * PT;
  const layers = {
    desk: add(whole, inside(whole, panel), code.desk, desk),
    finder: addPart("finder"), menus: addPart("menus"),
    window: addPart("window", { uDock: { value: new THREE.Vector3(DOCK_ICON[0], DOCK_ICON[1] + 6 * PT, 34 * PT) }, uOpen: { value: 0 } }, code.genie, unit([16, 64])),
    picked: addPart("picked"),
    dock: add(bar, inside(bar, panel), code.dock, { ...desk, uCorner: { value: DOCK.corner * PT } }),
    settings: addPart("settings"),
    island: add([ISLAND.left, 0, ISLAND.right, ISLAND.bottom], new THREE.Vector4(), code.island, {
      uBody: { value: new THREE.Vector4() }, uShow: { value: new THREE.Vector3() }, uMiddle: { value: new THREE.Vector2() },
      uClick: { value: inside(marks.click, marks.size) }, uCheck: { value: inside(marks.check, marks.size) },
      uUnit: { value: PT }, uTap: { value: 0 }, uLevels: { value: [0, 0, 0, 0, 0] },
      uBlue: { value: COLORS.blue }, uOrange: { value: COLORS.orange }, uGreen: { value: COLORS.green },
    }),
    pointer: add(whole, inside(marks.pointer, marks.size), code.pointer),
    ring: add(whole, new THREE.Vector4(0, 0, 1, 1), code.ring, { uTip: { value: new THREE.Vector2() }, uRing: { value: new THREE.Vector3() } }),
    ...Object.fromEntries(["open", "pick", "arrow"].map((name) => [name, add(whole, inside(agent[name].in, agent.size), code.agent, { uAgent: { value: pictures.agent } })])),
  };
  return { scene, shared, layers };
}

function show(layer, amount) {
  layer.uShow.value = amount;
  layer.mesh.visible = amount > 0;
}

function arrange({ shared, layers }, now) {
  const { night, island, pointer } = now;
  shared.uNight.value.set(night.x, night.y, night.radius, night.rim);
  shared.uGlass.value = night.glass;
  show(layers.finder, 1 - now.front);
  show(layers.menus, now.front);
  layers.settings.uShade.value = now.press * ICON_SHADE;
  layers.window.uOpen.value = now.window * now.window * (3 - 2 * now.window);
  show(layers.window, Math.min(1, now.window * 14));
  show(layers.picked, now.window < 1 ? 0 : now.picked);
  show(layers.dock, now.window > 0 && now.window < 1 ? DOCK_COVER : 0);

  const middle = panel[0] / 2;
  layers.island.uBody.value.set((island.width / 2) * PT, island.height * PT, island.corner * PT, island.flare * PT);
  layers.island.uMiddle.value.set(middle, middle + ((179 + island.wing) / 2 - 1) * PT);
  layers.island.uShow.value.set(island.wave, island.click, island.check);
  layers.island.uTap.value = island.tap;

  const [w, h] = marks.pointerSize, [hotX, hotY] = marks.pointerHot, x = pointer[0] - hotX, y = pointer[1] - hotY;
  layers.pointer.uAt.value.set(x, y, x + w, y + h);
  arrangeAgent(layers, now.agent);
}

/// Everything grows and shrinks around the tip.
function arrangeAgent(layers, { at: [x, y], show: shown, scale, open, pick, ring }) {
  const unit_ = PT * AGENT_ZOOM * scale;
  const put = (layer, { size: [w, h], edge }, left, top, amount) => {
    layer.uAt.value.set(x + (left - edge) * unit_, y + (top - edge) * unit_, x + (left - edge + w) * unit_, y + (top - edge + h) * unit_);
    show(layer, amount);
  };
  put(layers.arrow, agent.arrow, -0.7, -0.5, shown);
  put(layers.open, agent.open, TAGS.open[0], TAGS.open[1] - 14, shown * open);
  put(layers.pick, agent.pick, TAGS.pick[0], TAGS.pick[1] - 14, shown * pick);
  const reach = 40 * PT * AGENT_ZOOM;
  layers.ring.mesh.visible = ring > 0;
  layers.ring.uAt.value.set(x - reach, y - reach, x + reach, y + reach);
  layers.ring.uTip.value.set(x, y);
  layers.ring.uRing.value.set((0.2 + 0.8 * (1 - (1 - ring) ** 2)) * 34 * PT * AGENT_ZOOM, 2.5 * PT * AGENT_ZOOM, 0.9 * (1 - ring));
}

function createTargets(renderer, [width, height]) {
  const plain = new THREE.WebGLRenderTarget(width, height, { depthBuffer: false, colorSpace: THREE.NoColorSpace, minFilter: THREE.LinearFilter });
  const target = new THREE.WebGLRenderTarget(width, height, {
    depthBuffer: false, colorSpace: THREE.SRGBColorSpace, generateMipmaps: true, minFilter: THREE.LinearMipmapLinearFilter,
    anisotropy: Math.min(8, renderer.capabilities.getMaxAnisotropy()),
  });
  const material = new THREE.ShaderMaterial({ vertexShader: code.cover, fragmentShader: code.finish, depthTest: false, depthWrite: false, side: THREE.DoubleSide, uniforms: { uPicture: { value: plain.texture } } });
  const last = new THREE.Mesh(unit(), material), scene = new THREE.Scene();
  last.frustumCulled = false;
  scene.add(last);
  return { plain, target, scene };
}

/// `art` is the folder with the pictures. `isSmall` halves everything; without it the width of the window decides.
export async function createScreen(renderer, { art = "art/screen/", isSmall = matchMedia(SMALL).matches } = {}) {
  const part = isSmall ? 0.5 : 1, half = (size) => (isSmall ? size.map((v) => Math.round(v * part)) : undefined), folder = art.replace(/\/?$/, "/");
  const files = { deskLight: ["desk-light", panel], deskDark: ["desk-dark", panel], partsLight: ["parts-light", atlas], partsDark: ["parts-dark", atlas], marks: ["marks", marks.size], agent: ["agent", agent.size] };
  const names = Object.keys(files);
  const bitmaps = await Promise.all(names.map((name) => load(`${folder}${files[name][0]}.webp`, name === "marks" || name === "agent" ? undefined : half(files[name][1]))));
  const pictures = Object.fromEntries(names.map((name, i) => [name, toTexture(renderer, bitmaps[i], !name.startsWith("desk"))]));

  const world = createLayers(pictures), size = panel.map((v) => v * part);
  const { plain, target, scene: last } = createTargets(renderer, size), camera = new THREE.Camera();
  let t = 0, shown = -1, waved = -1;
  for (const { scissor } of [plain, target]) {
    scissor.set(ISLAND.left * part, (panel[1] - ISLAND.bottom) * part, (ISLAND.right - ISLAND.left) * part, ISLAND.bottom * part);
  }

  /// When only the waveform has moved, only the island is drawn again.
  function draw(isIslandOnly) {
    const before = renderer.getRenderTarget(), clears = renderer.autoClear;
    plain.scissorTest = target.scissorTest = isIslandOnly;
    renderer.autoClear = false;
    renderer.setRenderTarget(plain);
    renderer.render(world.scene, camera);
    renderer.setRenderTarget(target);
    renderer.render(last, camera);
    renderer.setRenderTarget(before);
    renderer.autoClear = clears;
  }

  return {
    texture: target.texture,
    set(value) { t = Math.min(1, Math.max(0, value)); },
    update(_, time = 0) {
      const moves = isListening(t) && Math.abs(time - waved) >= 1 / WAVE_FPS;
      if (t === shown && !moves) return false;
      if (moves) { levels(time, world.layers.island.uLevels.value); waved = time; }
      const isIslandOnly = t === shown;
      if (!isIslandOnly) arrange(world, pose(t));
      shown = t;
      draw(isIslandOnly);
      return true;
    },
    island: islandPlace,
    /// Where his pointer is on the display, 0..1, v down.
    pointer(value) { const [x, y] = pose(value).agent.at; return { u: x / panel[0], v: y / panel[1] }; },
    dark: darkness,
    dispose() {
      for (const thing of [plain, target, ...Object.values(pictures)]) thing.dispose();
      for (const { mesh } of Object.values(world.layers)) { mesh.geometry.dispose(); mesh.material.dispose(); }
    },
  };
}
