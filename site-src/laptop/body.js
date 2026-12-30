import { Color, DataTexture, LinearFilter, LinearMipmapLinearFilter, RedFormat, RepeatWrapping, ShaderMaterial } from "three";
import { BEVEL, FINISH, SCREEN_LIGHT } from "./light.glsl.js";
import { BASE, KEY, KEYBOARD, KEY_PITCH, TRACKPAD, WELL } from "./sizes.js";

const GRAIN_SIZE = 256;
const MIRRORED = 0.62;       // the display as the metal mirrors it, against the light it sheds
const TOUCH_ID = { x: WELL.width / 2 - KEYBOARD.border - KEY_PITCH / 2, z: WELL.rear + KEYBOARD.border + KEY_PITCH / 2 };

// Fine even noise for the blasted aluminium. A fixed seed keeps every visit the same.
export function grainTexture() {
  let seed = 7;
  const next = () => { seed = (seed * 16807) % 2147483647; return seed / 2147483647; };
  const data = Uint8Array.from({ length: GRAIN_SIZE ** 2 }, () => 128 + (next() + next() + next() - 1.5) * 85);
  const texture = new DataTexture(data, GRAIN_SIZE, GRAIN_SIZE, RedFormat);
  texture.wrapS = RepeatWrapping;
  texture.wrapT = RepeatWrapping;
  texture.magFilter = LinearFilter;
  texture.minFilter = LinearMipmapLinearFilter;
  texture.generateMipmaps = true;
  texture.anisotropy = 4;
  texture.needsUpdate = true;
  return texture;
}

const VERTEX = /* glsl */ `
attribute float shade;
attribute vec4 mid;
centroid varying vec3 vWorld, vTurn, vLocal, vFlat;
centroid varying float vShade;
varying vec2 vPlan;
${BEVEL}
void main() {
  float far;
  vec3 placed = bevelled(far), n = mid.w > 0.0 ? normalize(mix(normal, mid.xyz, far)) : normal;
  vec4 world = modelMatrix * vec4(placed, 1.0);
  vWorld = world.xyz;
  vTurn = mat3(modelMatrix) * n;
  vLocal = placed;
  vPlan = placed.xz;
  vFlat = n;
  vShade = mid.w > 0.0 ? mix(shade, mid.w, far) : shade;
  gl_Position = projectionMatrix * viewMatrix * world;
}`;

const LEGENDS = /* glsl */ `
uniform sampler2D uLegends;
uniform float uBacklight;
const float TAPS = 5.0;
const vec2 WELL_AT = vec2(${(-WELL.width / 2).toFixed(3)}, ${WELL.rear.toFixed(3)}), WELL_SIZE = vec2(${WELL.width.toFixed(3)}, ${WELL.depth.toFixed(3)});

// Edges are cut first and averaged afterwards, so thin strokes survive a flat viewing angle.
float inkAt(vec2 at) {
  vec2 across = dFdx(at), down = dFdy(at);
  vec2 far = dot(across, across) > dot(down, down) ? across : down;
  vec2 near = dot(across, across) > dot(down, down) ? down : across;
  float width = clamp(length(near * WELL_SIZE) * 0.6, 0.015, 0.4), sum = 0.0;
  for (float i = 0.0; i < TAPS; i += 1.0) {
    vec2 tap = at + far * ((i + 0.5) / TAPS - 0.5);
    float field = (textureGrad(uLegends, tap, near * 0.5, far / TAPS * 0.7).r - 0.502) * ${(0.42 * 2).toFixed(2)};
    sum += smoothstep(-width, width, field);
  }
  return sum / TAPS;
}

vec3 keyLight(vec3 p, vec3 n) {
  vec2 at = (vPlan - WELL_AT) / WELL_SIZE;
  float ink = inkAt(vec2(at.x, 1.0 - at.y)) * step(0.9, n.y) * step(${(KEY.top - 0.05).toFixed(3)}, p.y);
  float inWell = step(0.0, at.x) * step(at.x, 1.0) * step(0.0, at.y) * step(at.y, 1.0);
  float leak = inWell * (1.0 - smoothstep(${WELL.floor.toFixed(3)}, ${KEY.top.toFixed(3)}, p.y));
  return vec3(0.96, 0.98, 1.0) * uBacklight * (ink + leak * 0.03);
}
float touchRing(vec3 p) {
  float r = length(vPlan - vec2(${TOUCH_ID.x.toFixed(3)}, ${TOUCH_ID.z.toFixed(3)}));
  return 1.0 + hairline(r, 6.05, 0.45, max(fwidth(r), 1e-4)) * 1.6 * step(${(BASE.top - 1).toFixed(2)}, p.y);
}`;

const FRAGMENT = /* glsl */ `
${SCREEN_LIGHT}
${FINISH}
uniform samplerCube uStudio;
uniform sampler2D uGrain;
uniform vec3 uTint, uMatte, uMirror;
uniform mat3 uToStudio;
uniform float uRough, uGrainAmount, uExposure, uOpacity, uGloss;
centroid varying vec3 vWorld, vTurn, vLocal, vFlat;
centroid varying float vShade;
varying vec2 vPlan;                 // not centroid: its slopes must stay even across triangles
// Exact share of a pixel covered by a line, however thin it gets.
float hairline(float d, float middle, float width, float pixel) {
  vec2 ends = clamp((d - middle + width * vec2(0.5, -0.5)) / pixel + 0.5, 0.0, 1.0);
  return ends.x - ends.y;
}
#ifdef KEYS
${LEGENDS}
#endif

// The studio as seen through a surface of this roughness (three's own mip layout).
vec3 studio(vec3 ray, float rough) {
  return textureLod(uStudio, uToStudio * ray * uMirror, STUDIO_MAX_LOD * rough * (2.0 - rough)).rgb;
}

const vec2 SHUT = vec2(0.985, 0.9998);   // cosines: starts at 10 degrees of lid, done at 1
#ifdef TRACKPAD
const vec2 PAD_AT = vec2(0.0, ${(TRACKPAD.front - TRACKPAD.depth / 2).toFixed(3)}), PAD_HALF = vec2(${(TRACKPAD.width / 2).toFixed(2)}, ${(TRACKPAD.depth / 2).toFixed(2)});
float padEdge(vec2 p) {
  vec2 q = abs(p - PAD_AT) - PAD_HALF + ${(TRACKPAD.corner * 1.2).toFixed(3)}, m = max(q, 0.0);
  return min(max(q.x, q.y), 0.0) + pow(pow(m.x, 2.5) + pow(m.y, 2.5), 0.4) - ${(TRACKPAD.corner * 1.2).toFixed(3)};
}
#endif

float grainAt(vec3 p, vec3 n) {
  vec3 a = abs(n);
  vec2 at = a.y > 0.6 ? p.xz : (a.x > a.z ? p.zy : p.xy);
  float wideFace = smoothstep(0.94, 0.995, max(a.x, max(a.y, a.z)));
  return (texture2D(uGrain, at * 0.037).r + texture2D(uGrain, at.yx * 0.089 + 0.37).r - 1.0) * wideFace;
}

// Split-sum environment response, after Karis.
vec2 response(float rough, float facing) {
  vec4 r = rough * vec4(-1.0, -0.0275, -0.572, 0.022) + vec4(1.0, 0.0425, 1.04, -0.04);
  float a = min(r.x * r.x, exp2(-9.28 * facing)) * r.x + r.y;
  return vec2(-1.04, 1.04) * a + r.zw;
}

void main() {
  vec3 n = normalize(vTurn) * (gl_FrontFacing ? 1.0 : -1.0), toEye = normalize(cameraPosition - vWorld);
  float grain = grainAt(vLocal, vFlat), rough = clamp(uRough + grain * uGrainAmount, 0.05, 1.0);
  vec3 ray = reflect(-toEye, n);
  vec2 split = response(rough, clamp(dot(n, toEye), 0.0, 1.0));
  vec3 mirrored = studio(normalize(mix(ray, n, pow(rough, 4.0))), rough);
  vec3 matte = uMatte * studio(n, 1.0);
  #ifdef FACES_SCREEN
    vec3 land = landing(vWorld, ray);
    float lid = seen(land, rough, vec2(1.05, 1.14));
    mirrored = mirrored * (1.0 - lid) + uGlow * ${MIRRORED} * seen(land, rough, vec2(1.0));
    matte += uMatte * uGlow * bathed(vWorld, n);
  #endif
  vec3 light = mirrored * (uTint * split.x + split.y * uGloss) * (1.0 + grain * uGrainAmount * 2.0) + matte;
  light *= vShade;
  #ifdef FACES_SCREEN
    // A shut lid leaves no light on what faces it.
    light *= 1.0 - smoothstep(SHUT.x, SHUT.y, -(uToStudio * uScreenN).y) * smoothstep(0.1, 0.5, vFlat.y);
  #endif
  #ifdef TRACKPAD
    if (vFlat.y > 0.99) {
      float d = padEdge(vPlan), pixel = max(fwidth(d), 1e-4);
      float lip = hairline(d, ${(TRACKPAD.gap / 2 + 0.09).toFixed(3)}, 0.18, pixel) + 0.6 * hairline(d, ${(-TRACKPAD.gap / 2 - 0.07).toFixed(3)}, 0.14, pixel);
      light *= mix(1.0, ${TRACKPAD.tone.toFixed(2)}, clamp(0.5 - d / pixel, 0.0, 1.0)) + lip * 0.55;
      light *= 1.0 - 0.86 * hairline(d, 0.0, ${TRACKPAD.gap.toFixed(3)}, pixel);
    }
  #endif
  #ifdef KEYS
    light = light * touchRing(vLocal) + keyLight(vLocal, vFlat);
  #endif
  float opacity = uOpacity;
  #ifdef MIRROR_FADE
    float height = clamp(vLocal.y / MIRROR_HEIGHT, 0.0, 1.0);
    light *= (1.0 - height) * (1.0 - height) * MIRROR_STRENGTH * uOpacity;
    opacity = 0.0;
  #endif
  gl_FragColor = vec4(filmCurve(light * uExposure), opacity);
  #include <colorspace_fragment>
  gl_FragColor.rgb += dither(gl_FragCoord.xy);
}`;

export function bodyMaterial(shared, studio, { tint, matte, rough, grain = 0, gloss = 1, defines = {}, uniforms = {}, mirror = [1, 1, 1], ...rest }) {
  return new ShaderMaterial({
    vertexShader: VERTEX,
    fragmentShader: FRAGMENT,
    defines: { STUDIO_MAX_LOD: (studio.texture.mipmaps.length - 1).toFixed(1), ...defines },
    uniforms: {
      ...shared,
      uStudio: { value: studio.texture },
      uTint: { value: new Color(...tint) },
      uMatte: { value: new Color(...(matte ?? [0, 0, 0])) },
      uMirror: { value: mirror },
      uRough: { value: rough },
      uGrainAmount: { value: grain },
      uGloss: { value: gloss },
      ...uniforms,
    },
    transparent: true,
    toneMapped: false,
    ...rest,
  });
}

// Fills only the depth buffer, with exactly the shape of the real parts.
export const depthMaterial = (shared) => new ShaderMaterial({
  vertexShader: `${BEVEL} void main() { float far; gl_Position = projectionMatrix * modelViewMatrix * vec4(bevelled(far), 1.0); }`,
  fragmentShader: "void main() { gl_FragColor = vec4(0.0); }",
  uniforms: { uPixel: shared.uPixel },
  colorWrite: false, transparent: true, polygonOffset: true, polygonOffsetFactor: 1, polygonOffsetUnits: 2,
});
