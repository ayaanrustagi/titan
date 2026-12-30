// Shared by the body and the desk: the display as a light, own tone curve, dither.
export const SCREEN_LIGHT = /* glsl */ `
uniform vec3 uGlow;                 // light leaving the display
uniform vec3 uScreenC, uScreenX, uScreenY, uScreenN;   // centre, half axes, facing direction (world)
uniform vec2 uScreenInv;            // 1 / squared half lengths

float knee(float x) { return x / sqrt(1.0 + x * x); }
float slab(float at, float width) { return 0.5 * (knee((at + 1.0) / width) - knee((at - 1.0) / width)); }

// Where a mirrored ray lands on the display's plane: xy in half sizes, z the spread per unit of roughness.
vec3 landing(vec3 from, vec3 ray) {
  float facing = -dot(ray, uScreenN), away = dot(from - uScreenC, uScreenN);
  float reach = max(away, 0.0) / max(facing, 0.015);
  vec3 hit = from + ray * reach - uScreenC;
  return vec3(dot(hit, uScreenX), dot(hit, uScreenY), facing > 0.0 && away > 0.0 ? reach : 1e6) * vec3(uScreenInv, 1.0);
}

// Share of a blurred mirror ray that falls inside a rectangle \`grow\` times the display.
float seen(vec3 land, float rough, vec2 grow) {
  vec2 blur = max(land.z * rough * sqrt(uScreenInv), 0.004) / grow;
  return slab(land.x / grow.x, blur.x) * slab(land.y / grow.y, blur.y);
}

vec3 arcTo(vec3 a, vec3 b) {
  float c = clamp(dot(a, b), -0.9999, 0.9999);
  return cross(a, b) * (acos(c) / sqrt(1.0 - c * c));
}

// Exact light of a glowing rectangle on a matte surface.
float bathed(vec3 at, vec3 n) {
  vec3 to = uScreenC - at;
  vec3 a = normalize(to - uScreenX - uScreenY), b = normalize(to + uScreenX - uScreenY);
  vec3 c = normalize(to + uScreenX + uScreenY), d = normalize(to - uScreenX + uScreenY);
  float front = step(0.0, dot(at - uScreenC, uScreenN));
  return front * max(0.0, dot(arcTo(a, b) + arcTo(b, c) + arcTo(c, d) + arcTo(d, a), n)) / 6.2832;
}`;

export const FINISH = /* glsl */ `
vec3 filmCurve(vec3 x) {
  return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
}
float dither(vec2 p) { return (fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715)))) - 0.5) / 255.0; }`;

// Keeps small rounded edges at least LINE pixels wide on the screen; see edgeBevel in shape.js.
export const BEVEL = /* glsl */ `
attribute vec4 bend;
uniform float uPixel;               // millimetres in a pixel, for each unit of distance
const float LINE = 1.7, MOST = 2.4;
vec3 bevelled(out float far) {
  float pixel = -(modelViewMatrix * vec4(position, 1.0)).z * uPixel;
  far = 1.0 - smoothstep(3.0, 8.0, bend.w / pixel);
  return position + bend.xyz * (clamp(pixel * LINE, bend.w, bend.w * MOST) - bend.w);
}`;
