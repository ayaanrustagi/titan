import { PAINT, SPACE } from "./space.glsl.js";
import { SLICES } from "./curves.js";

const LIGHT = /* glsl */ `
uniform vec4 uEye;              // middle between both, height of the inner corner, half the gap, slope
uniform vec4 uSlice[${SLICES}]; // x, top, bottom, thickness of the outline
const float SLICE = 130.0 / ${SLICES}.0;

vec2 inEye(vec2 p) { return vec2(abs(p.x - uEye.x) - uEye.z, p.y - uEye.y); }

// Gauss curve summed up from the left.
float sum(float x) {
  float q = x * x * 0.5, k = 0.147 * q;
  return 0.5 + 0.5 * sign(x) * sqrt(max(0.0, 1.0 - exp(-q * (1.2732395 + k) / (1.0 + k))));
}

// Fill and outline of one eye, blurred by s.
vec2 blurredEye(vec2 e, float s) {
  vec2 a = vec2(0.0);
  for (int i = 0; i < ${SLICES}; i += 1) {
    vec4 c = uSlice[i];
    float x = (e.x - c.x) / s, up = (e.y - c.y) / s, down = (e.y - c.z) / s;
    float across = exp(-0.5 * x * x);
    a += across * vec2(sum(up) - sum(down), c.w / s * 0.3989423 * (exp(-0.5 * up * up) + exp(-0.5 * down * down)));
  }
  return a * SLICE * 0.3989423 / s;
}

vec2 blurredPair(vec2 p, float s) {
  vec2 e = inEye(p);
  return blurredEye(e, s) + blurredEye(vec2(-e.x - 2.0 * uEye.z, e.y), s);
}
`;

export const eyesVertex = /* glsl */ `
varying vec2 vPlace;
varying vec2 vWide;
${SPACE}
${LIGHT}
void main() {
  vPlace = inBox(position);
  vWide = blurredPair(vPlace, 58.0);
  gl_Position = onScreen(turned(position), vec2(0.0));
}
`;

export const eyesFragment = /* glsl */ `
uniform sampler2D uCrisp;
uniform vec3 uGlow;
uniform vec3 uLid;   // arch, how low the lower lid is, strength of the wide glow
varying vec2 vPlace;
varying vec2 vWide;
${PAINT}
${LIGHT}
float both(float a, float b) { return a + (1.0 - a) * b; }

// Squared length to the curve near t. Two steps of Newton take away the noise that is left when the curve is almost straight.
float polished(vec2 d, vec2 c, vec2 b, float t) {
  for (int i = 0; i < 2; i += 1) {
    vec2 v = d + (c + b * t) * t, g = c + 2.0 * b * t;
    t = clamp(t - dot(v, g) / max(dot(g, g) + 2.0 * dot(v, b), 0.25 * dot(g, g)), 0.0, 1.0);
  }
  vec2 v = d + (c + b * t) * t;
  return dot(v, v);
}

// Squared distance to a quadratic curve, after Inigo Quilez.
float toCurve(vec2 p, vec2 A, vec2 B, vec2 C) {
  vec2 a = B - A, b = A - 2.0 * B + C, c = a * 2.0, d = A - p;
  float kk = 1.0 / dot(b, b), kx = kk * dot(a, b), ky = kk * (2.0 * dot(a, a) + dot(d, b)) / 3.0, kz = kk * dot(d, a);
  float P = ky - kx * kx, q = kx * (2.0 * kx * kx - 3.0 * ky) + kz, h = q * q + 4.0 * P * P * P;
  if (h >= 0.0) {
    h = sqrt(h);
    vec2 x = (vec2(h, -h) - q) / 2.0, uv = sign(x) * pow(abs(x), vec2(1.0 / 3.0));
    return polished(d, c, b, clamp(uv.x + uv.y - kx, 0.0, 1.0));
  }
  float z = sqrt(-P), w = acos(clamp(q / (P * z * 2.0), -1.0, 1.0)) / 3.0, m = cos(w), n = sin(w) * 1.7320508;
  vec2 t = clamp(vec2(m + m, -n - m) * z - kx, 0.0, 1.0);
  return min(polished(d, c, b, t.x), polished(d, c, b, t.y));
}

// Both lids at x: how far they are below the line between the corners.
vec2 lids(float x) {
  float t = 2.0 * x / (124.0 + sqrt(15376.0 + 24.0 * x)), top = -112.0 * uLid.x * t * (1.0 - t);
  if (x < 102.0) {
    t = 2.0 * x / (96.0 + sqrt(9216.0 + 24.0 * x));
    return vec2(top, uLid.y * (112.0 * t * (1.0 - t) + 58.0 * t * t));
  }
  t = 2.0 * (x - 102.0) / (52.0 + sqrt(max(0.0, 2704.0 - 96.0 * (x - 102.0))));
  return vec2(top, uLid.y * (58.0 * (1.0 - t) * (1.0 - t) + 70.0 * t * (1.0 - t)));
}

vec2 leaning(float x, float down) { return vec2(x, uEye.w * x + down); }

// Distance to the edge (inside is positive) and how thick the eye is here.
vec2 measured(vec2 e) {
  vec2 end = leaning(130.0, 0.0), low = leaning(102.0, 58.0 * uLid.y);
  float d = toCurve(e, end, leaning(62.0, -56.0 * uLid.x), vec2(0.0));
  d = min(d, toCurve(e, vec2(0.0), leaning(48.0, 56.0 * uLid.y), low));
  d = sqrt(min(d, toCurve(e, low, leaning(128.0, 35.0 * uLid.y), end)));
  vec2 l = lids(clamp(e.x, 0.0, 130.0)), wide = lids(clamp(e.x, 0.0, 116.0));   // further out the lid stands upright
  float y = e.y - uEye.w * e.x;
  bool isInside = e.x > 0.0 && e.x < 130.0 && (y - l.x) * (y - l.y) < 0.0;
  return vec2(isInside ? d : -d, abs(wide.y - wide.x) / sqrt(1.0 + uEye.w * uEye.w));
}

float band(float x, float from, float to, float s) { return sum((x - from) / s) - sum((x - to) / s); }

float twice(vec2 a) { return 1.0 - (1.0 - clamp(a.x, 0.0, 1.0)) * (1.0 - clamp(a.y, 0.0, 1.0)); }

float sharp(vec2 m, float s) {
  float thick = max(m.y, 2.0 * m.x);
  return twice(vec2(band(m.x, 0.0, thick, s), band(m.x, -2.5, thick + 2.5, s) - band(m.x, 2.5, max(2.5, thick - 2.5), s)));
}

void main() {
  vec3 core = mix(uGlow, vec3(1.0), 0.62);
  float wide = twice(vWide * uLid.z), near = twice(blurredPair(vPlace, 20.0));
  // The metal keeps the light inside. Without the helmet it is free.
  float a = both(wide, near) * mix(1.0, smoothstep(306.0, 268.0, abs(vPlace.x - 314.0)), uWindow.z);
  vec3 c = uGlow * a;
  vec2 e = inEye(vPlace);
  if (e.x > -24.0 && e.x < 154.0 && abs(e.y - uEye.w * 65.0) < 110.0) {
    // A blur of half a pixel more keeps the edge calm when he is small.
    float px = 0.5 * length(vec2(length(dFdx(vPlace)), length(dFdy(vPlace)))) * 0.62;
    vec2 m = measured(e);
    // Around its points an eye has light on one side only, and least when it is a thin line.
    vec2 point = e.x > 65.0 ? vec2(e.x - 130.0, e.y - uEye.w * 130.0) : -e;
    float past = smoothstep(0.0, 1.0, point.x / 16.0 + 0.55) * exp(-0.006 * point.y * point.y);
    float tip = 1.0 - mix(0.52, 0.36, min(1.0, abs(uLid.x + uLid.y))) * past;
    float mid = tip * sharp(m, sqrt(25.0 + px * px)), white = sharp(m, sqrt(1.44 + px * px));
    c = mix(mix(c, core, mid), vec3(1.0), white);
    a = both(both(a, mid), white);
  }
  // On the stone the brow throws its shadow on the eyes.
  float shade = 1.0 - texture2D(uCrisp, mapAt(vPlace)).a * stoneHere() * uWindow.z;
  gl_FragColor = vec4(mix(c, fine(c), min(1.0, a * 16.0)) * shade, a);
}
`;

export const hollowVertex = /* glsl */ `
${SPACE}
void main() { gl_Position = onScreen(turned(position), vec2(0.0)); }
`;
export const hollowFragment = /* glsl */ `
${PAINT}
void main() { gl_FragColor = vec4(0.0235, 0.0275, 0.0392, 1.0) * uWindow.z; }
`;

export const dropVertex = /* glsl */ `
uniform mat3 uSheet;    // from the outline of the drawing to the one that is seen now
varying vec2 vPlace;
${SPACE}
void main() {
  vPlace = inBox(position);
  gl_Position = onScreen(vec3((uSheet * vec3(position.xy, 1.0)).xy, 0.0), vec2(0.0));
}
`;
export const dropFragment = /* glsl */ `
uniform sampler2D uCrisp;
varying vec2 vPlace;
${PAINT}
void main() {
  vec2 rest = min(vPlace + 60.0, vec2(688.0, 828.0) - vPlace);     // runs out before the sheet ends
  float shade = texture2D(uCrisp, mapAt(vPlace)).a * smoothstep(0.0, 36.0, min(rest.x, rest.y));
  gl_FragColor = vec4(0.0, 0.0, 0.0, max(shade + noise(), 0.0) * stoneHere() * uWindow.z);
}
`;
