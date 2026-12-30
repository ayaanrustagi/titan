import { AdditiveBlending, Color, Group, Matrix3, Mesh, NoColorSpace, SRGBColorSpace, TextureLoader, Vector2, Vector3, Vector4 } from "three";
import { AXIS_Y, GLASS_Y, SCREEN } from "./sizes.js";
import { baseMetal, baseShell } from "./base.js";
import { keyboard } from "./keys.js";
import { glassPanel, lidDark, lidMetal, logoShape } from "./lid.js";
import { bodyMaterial, depthMaterial, grainTexture } from "./body.js";
import { glassMaterial } from "./glass.js";
import { buildStudio } from "./studio.js";
import { deskMesh } from "./desk.js";

const LEGENDS_FILE = "laptop-legends.webp";
const MIDNIGHT = [0.094, 0.106, 0.129];
const BLACK = { tint: [0.034, 0.035, 0.037], matte: [0.011, 0.0112, 0.0118] };
const EXPOSURE = 0.82;
const BACKLIGHT = 0.62;
const ORDER = { depth: -5, desk: -4, reflection: -3, body: 0 };
const REFLECTION = { MIRROR_FADE: 1, MIRROR_HEIGHT: "7.4", MIRROR_STRENGTH: "0.5" };
const GLOW_COLOUR = 0.5;   // aluminium greys the light it throws back; full colour looks painted
const MAX_ANISOTROPY = 8;
const SCREEN_CENTER_Z = SCREEN.top - SCREEN.height / 2;

const sharedUniforms = () => ({
  uGlow: { value: new Color(0, 0, 0) },
  uScreenC: { value: new Vector3() },
  uScreenX: { value: new Vector3() },
  uScreenY: { value: new Vector3() },
  uScreenN: { value: new Vector3() },
  uScreenInv: { value: new Vector2() },
  uToStudio: { value: new Matrix3() },
  uPixel: { value: 1e-3 },
  uExposure: { value: EXPOSURE },
  uOpacity: { value: 1 },
});

function materials(shared, studio, legends) {
  const grained = { ...shared, uGrain: { value: grainTexture() } };
  const make = (options) => bodyMaterial(grained, studio, options);
  const metal = { tint: MIDNIGHT, rough: 0.36, grain: 0.12 };
  const facing = { FACES_SCREEN: 1 };
  return {
    base: make({ ...metal, defines: { ...facing, TRACKPAD: 1 } }),
    lid: make(metal),
    dark: make({ ...BLACK, rough: 0.5, gloss: 0.6 }),
    keys: make({
      ...BLACK, rough: 0.5, grain: 0.1, gloss: 0.4, defines: { ...facing, KEYS: 1 },
      uniforms: { uLegends: { value: legends }, uBacklight: { value: BACKLIGHT } },
    }),
    logo: make({ tint: [0.2, 0.235, 0.29], rough: 0.13, polygonOffset: true, polygonOffsetFactor: -1, polygonOffsetUnits: -2 }),
    reflection: make({ ...metal, rough: 0.44, defines: REFLECTION, mirror: [1, -1, 1], blending: AdditiveBlending, depthWrite: false, premultipliedAlpha: true }),
    glass: glassMaterial(shared),
  };
}

function add(parent, geometry, material, renderOrder = ORDER.body) {
  const mesh = new Mesh(geometry, material);
  mesh.renderOrder = renderOrder;
  parent.add(mesh);
  return mesh;
}

// While fading, the nearest surface must win before any colour is blended.
function depthCopies(meshes, shared) {
  const material = depthMaterial(shared);
  return meshes.map((mesh) => {
    const copy = add(mesh.parent, mesh.geometry, material, ORDER.depth);
    copy.visible = false;
    return copy;
  });
}

function assemble(shared, look, logo) {
  const object = new Group(), lid = new Group();
  lid.position.y = AXIS_Y;
  object.add(lid);
  const solid = [
    add(object, baseMetal(), look.base),
    add(object, keyboard(), look.keys),
    add(lid, lidMetal(), look.lid),
    add(lid, lidDark(), look.dark),
    add(lid, glassPanel(), look.glass),
  ];
  if (logo) add(lid, logoShape(), look.logo);
  const reflection = add(object, baseShell(), look.reflection, ORDER.reflection);
  reflection.scale.y = -1;
  const desk = deskMesh(shared);
  desk.renderOrder = ORDER.desk;
  object.add(desk);
  return { object, lid, desk, copies: depthCopies(solid, shared) };
}

const x = new Vector3(), y = new Vector3(), n = new Vector3(), up = new Vector3(), front = new Vector3(), right = new Vector3(), port = new Vector4(), neutral = new Color();

// Tells the shaders where the display is.
function trackScreen(shared, lid) {
  lid.matrixWorld.extractBasis(x, n, y);
  shared.uScreenC.value.set(0, GLASS_Y, SCREEN_CENTER_Z).applyMatrix4(lid.matrixWorld);
  shared.uScreenX.value.copy(x).multiplyScalar(SCREEN.width / 2);
  shared.uScreenY.value.copy(y).multiplyScalar(SCREEN.height / 2);
  shared.uScreenN.value.copy(n).normalize().negate();
  shared.uScreenInv.value.set(1 / shared.uScreenX.value.lengthSq(), 1 / shared.uScreenY.value.lengthSq());
}

// The lamps stand on the same desk as the laptop but stay facing the camera, so tilting the
// machine acts like raising the camera, and turning it lets the highlights slide.
function trackStudio(shared, object) {
  up.setFromMatrixColumn(object.matrixWorld, 1).normalize();
  front.set(0, -1e-4, 1).addScaledVector(up, -up.z).normalize();
  right.crossVectors(up, front);
  shared.uToStudio.value.set(right.x, right.y, right.z, up.x, up.y, up.z, front.x, front.y, front.z);
}

function trackPixel(shared, object, renderer, camera) {
  renderer.getCurrentViewport(port);
  shared.uPixel.value = 2 / (camera.projectionMatrix.elements[5] * port.w * x.setFromMatrixColumn(object.matrixWorld, 0).length());
}

function prepare(texture, anisotropy) {
  if (texture.colorSpace === NoColorSpace && !texture.isRenderTargetTexture) texture.colorSpace = SRGBColorSpace;
  texture.anisotropy = Math.max(texture.anisotropy, anisotropy);
  return texture;
}

export async function createLaptop(renderer, { art = "art/", logo = true } = {}) {
  const anisotropy = Math.min(MAX_ANISOTROPY, renderer.capabilities.getMaxAnisotropy());
  const legends = await new TextureLoader().loadAsync(`${art.replace(/\/?$/, "/")}${LEGENDS_FILE}`);
  legends.anisotropy = anisotropy;
  const shared = sharedUniforms();
  const look = materials(shared, buildStudio(renderer), legends);
  const { object, lid, desk, copies } = assemble(shared, look, logo);
  // Whichever part is drawn first brings the shared values up to date.
  const track = (_, scene, camera) => {
    trackScreen(shared, lid);
    trackStudio(shared, object);
    trackPixel(shared, object, renderer, camera);
  };
  for (const first of [desk, copies[0]]) Object.assign(first, { onBeforeRender: track, frustumCulled: false });

  const laptop = {
    object,
    setLid(degrees) { lid.rotation.x = -degrees * Math.PI / 180; },
    setScreen(texture) {
      look.glass.uniforms.uPicture.value = prepare(texture, anisotropy);
      look.glass.uniforms.uHasPicture.value = 1;
    },
    screenPoint(u, v, target = new Vector3()) {
      lid.updateWorldMatrix(true, false);
      return target.set((u - 0.5) * SCREEN.width, GLASS_Y, SCREEN.top - v * SCREEN.height).applyMatrix4(lid.matrixWorld);
    },
    setGlow(r, g, b, strength) {
      const glow = shared.uGlow.value.setRGB(r, g, b, SRGBColorSpace), grey = 0.2126 * glow.r + 0.7152 * glow.g + 0.0722 * glow.b;
      glow.lerp(neutral.setScalar(grey), 1 - GLOW_COLOUR).multiplyScalar(strength);
    },
    setOpacity(value) {
      const opacity = Math.min(1, Math.max(0, value));
      shared.uOpacity.value = opacity;
      object.visible = opacity > 0.002;
      for (const copy of copies) copy.visible = opacity < 0.999;
    },
  };
  laptop.setLid(108);
  return laptop;
}
