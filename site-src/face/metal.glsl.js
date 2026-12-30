import { PAINT, SPACE, WINDOW } from "./space.glsl.js";

export const metalVertex = /* glsl */ `
attribute vec3 aNormal;
attribute vec3 aPlain;
attribute float aDeep;
attribute vec2 aPlace;       // in the drawing, from its middle
// The rest of the wall behind this point, how far the opening is (-1 on the wall itself, 99 when it is not near), and how
// free the point is to move (-1: it stays where it is and is solid).
attribute vec4 aBeyond;
varying vec2 vPlace;
varying vec2 vRound;
varying vec3 vNormal;
varying vec3 vRest;
varying float vDeep;
varying float vFront;
centroid varying float vBeyond;
centroid varying float vFacing;
varying float vStrip;
${WINDOW}
${SPACE}
const float EDGE = 9.0;    // as in make/shape.py

// Drop of the rounded edge, so far from the cut. The same curve as in make/shape.py.
float drop(float far) {
  float e = clamp(1.0 - far / EDGE, 0.0, 0.995);
  return 0.5 * EDGE * (asin(e) - e * sqrt(1.0 - e * e));
}

// Edges end softly in the fragment shader. For that they need one more device pixel, which is added here.
// Returns the way to go. vBeyond becomes what is seen between here and the opening, less what has been added.
// n is the direction without the keel, so both halves of the head stay together.
vec2 push(vec3 n) {
  bool isWall = aBeyond.z < -0.5;
  vStrip = 1.0 - step(50.0, aBeyond.z);
  if (aBeyond.w < -0.5) {
    vBeyond = 99.0;
    return vec2(0.0);
  }
  if (vStrip < 0.5) {
    float add = aBeyond.w * (1.0 - smoothstep(0.0, 0.5, abs(n.z)));
    vBeyond = -add;
    return n.xy / max(length(n.xy), 1e-5) * add * uWindow.w;
  }
  vec2 way = isWall ? aNormal.xy : aBeyond.xy / max(length(aBeyond.xy), 1e-4), seenWay = (uTurn * vec3(way, 0.0)).xy;
  float far = max(aBeyond.z, 0.0), lean = dot(uTurn[2].xy, way), beyond = max(0.0, -dot(uTurn[2].xy, aBeyond.xy));
  float add = aBeyond.w * (1.0 - smoothstep(0.0, 3.0 * uWindow.w, beyond)), wall = beyond / uWindow.w;
  if (!isWall) {
    // When it turns away, the round edge hides its own last bit.
    float slope = -dot(aPlain.xy, way) / max(aPlain.z, 0.05), flat_ = length(seenWay) + lean * slope, last = 0.0;
    if (lean > 1e-3) {
      float s = max(flat_, 0.0) / lean;
      last = EDGE * (1.0 - sqrt(clamp(0.5 * s * (sqrt(s * s + 4.0) - s), 0.0, 1.0)));
    }
    beyond += sign(far - last) * abs((far - last) * flat_ + lean * (drop(far) - drop(last)));
  }
  vBeyond = beyond / uWindow.w - add;
  // The light stays where it is: what has been pushed over the cut is lit like the wall, if that is seen.
  float over = max(add - far * length(seenWay) / uWindow.w, 0.0), isWallSeen = smoothstep(0.0, 1.5, wall);
  vPlace += vec2(way.x, -way.y) * (add - over * isWallSeen) * uWindow.w;
  vDeep += (1.0 - vDeep) * min(over * isWallSeen / max(wall, 1.0), 1.0);
  return seenWay * add * uWindow.w;
}

void main() {
  vec3 p = turned(position);
  vPlace = aPlace + vec2(314.0, 384.0);
  vNormal = seenNormal(p, uTurn * aNormal);
  vRest = seenNormal(position, aNormal);
  vFacing = vNormal.z;
  // Where the light of this direction is in the round maps.
  vec3 plain = seenNormal(p, uTurn * aPlain);
  float tilt = acos(clamp(plain.z, -1.0, 1.0)) / 1.5707963;
  vRound = plain.xy / max(length(plain.xy), 1e-5) * vec2(1.0, -1.0) * min(tilt, 1.0) / 2.1 + 0.5;
  vDeep = aDeep;
  vFront = seenNormal(position, aPlain).z;
  gl_Position = onScreen(p, push(plain));
}
`;

const COVER = /* glsl */ `
varying vec3 vNormal;
centroid varying float vBeyond;   // device pixels of the wall between here and the dark inside, as seen now
centroid varying float vFacing;   // 0 at the outline. Where many small triangles meet, both have to be measured inside of them
varying float vStrip;       // 1 beside the opening

// Device pixels to the outline. The square of the normal's z shrinks evenly towards it.
float toOutline() {
  return 0.5 * vFacing / max(length(vec2(dFdx(vNormal.z), dFdy(vNormal.z))), 1e-5);
}

// How much of this pixel is metal. Multisampling alone leaves four steps, and they crawl along the edges when he moves.
float covered(float outline) {
  return clamp(vBeyond + 0.5 + outline * max(1.0 - vStrip, 0.0), 0.0, 1.0);
}
`;

export const metalFragment = /* glsl */ `
uniform sampler2D uRound;   // light at the outline, by direction: deep, rim, chalk, under
uniform sampler2D uHaze;    // the same for the wide light
uniform sampler2D uSoft;    // light at the opening, by place: deep, under, haze, lit
uniform sampler2D uCrisp;   // rim, chalk, grain
uniform vec3 uGlow;
uniform float uLit;
uniform float uTurned;      // 0 while he looks straight ahead, then 1
uniform vec4 uSweep;        // x, y, radius, strength
uniform vec3 uSweepColor;
varying vec2 vPlace;
varying vec2 vRound;
varying vec3 vRest;
varying float vDeep;
varying float vFront;
${COVER}
${PAINT}
const vec3 KEY = vec3(-0.36, 0.62, 0.70);

float both(float a, float b) { return a + (1.0 - a) * b; }

// A soft box above and a tall strip on each side, as the metal mirrors them.
float studio(vec3 n) {
  float side = atan(n.x, max(n.z, 0.05)), off = (abs(side) - 0.66) / 0.14;
  float strip = exp(-off * off) * (side < 0.0 ? 1.0 : 0.6) * smoothstep(-0.55, 0.10, n.y) * smoothstep(0.95, 0.35, n.y);
  return strip + 0.5 * smoothstep(0.18, 0.62, n.y) * smoothstep(0.6, 0.0, abs(n.x));
}

vec3 metal(float deep, float rim, float haze, vec3 n) {
  float y = clamp(vPlace.y / 768.0, 0.0, 1.0);
  vec3 c = y < 0.34 ? mix(vec3(0.3020, 0.3216, 0.3608), vec3(0.1725, 0.1804, 0.2118), y / 0.34)
    : mix(vec3(0.1725, 0.1804, 0.2118), vec3(0.0706, 0.0745, 0.0902), (y - 0.34) / 0.66);
  c *= 1.0 - 0.75 * deep;
  c = mix(c, vec3(1.0), 0.5 * rim);
  c = mix(c, vec3(1.0), 0.1 * haze);
  c *= max(0.35, 1.0 + 1.1 * (dot(n, KEY) - dot(normalize(vRest), KEY)));
  float edge = pow(1.0 - clamp(n.z, 0.0, 1.0), 3.0);
  return c + uTurned * vec3(0.80, 0.88, 1.0) * (0.085 * studio(n) + 0.10 * edge * (0.45 + 0.55 * n.y));
}

vec3 stone(float chalk, float under, float grain, vec3 n) {
  float c = mix(0.8675, 1.0, 0.95 * chalk) * (1.0 - 0.30 * under) + (grain - 0.502) / 3.0;
  c *= 1.0 + 0.16 * (dot(n, KEY) - dot(normalize(vRest), KEY));
  return vec3(c);
}

float keel() {
  float px = max(length(vec2(dFdx(vPlace.x), dFdy(vPlace.x))), 1e-4), x = abs(vPlace.x - 314.0);
  float line = clamp((x + 0.75) / px + 0.5, 0.0, 1.0) - clamp((x - 0.75) / px + 0.5, 0.0, 1.0);
  return line * 0.32 * clamp(vPlace.y / 384.0, 0.0, 1.0) * clamp((350.0 - vPlace.y) / px + 0.5, 0.0, 1.0);
}

void main() {
  // The pixel that has been added at the outline must not pull the light outwards.
  float outline = toOutline(), back = mix(sqrt(clamp(1.0 + vBeyond / max(outline, 1e-3), 0.0, 1.0)), 1.0, clamp(vStrip, 0.0, 1.0));
  vec2 at = mapAt(vPlace), way = vRound - 0.5;
  float tilt = max(length(way) * 2.1, 1e-4);
  vec2 round_ = way * (1.0 - (1.0 - tilt) * back) / tilt + 0.5;
  vec4 turning = texture2D(uRound, round_), soft = texture2D(uSoft, at), crisp = texture2D(uCrisp, at);
  // Behind the outline the drawing has nothing to give.
  crisp = mix(vec4(0.0, 0.0, 0.502, 0.0), crisp, smoothstep(0.02, 0.22, vFront));
  crisp.b = mix(crisp.b, 0.502, smoothstep(0.0, 0.05, vDeep));
  vec3 n = normalize(vec3(vNormal.xy, vNormal.z * back));
  // On the thickness of the metal only its edge catches the light from outside. Further in it is dark and lit by the eyes.
  float isStone = stoneHere(), wall = smoothstep(0.0, 1.0, vDeep), edge = 1.0 - 0.9 * smoothstep(0.0, 0.35, vDeep);
  vec3 dark = mix(metal(both(turning.r, soft.r), both(turning.g, crisp.r) * edge, both(texture2D(uHaze, round_).r, soft.b) * edge, n), vec3(1.0), keel());
  vec3 light = stone(both(turning.b, crisp.g) * edge, both(turning.a, soft.g), crisp.b, n);
  dark *= 1.0 - 0.6 * wall;
  light *= 1.0 - 0.62 * wall;
  vec3 c = mix(dark, light, isStone);
  // The thickness is lit by the eyes, so it gets darker towards the chin.
  float eye = length(vec2(abs(vPlace.x - 314.0) - 170.0, vPlace.y - 330.0)) / 190.0;
  c = mix(c, uGlow, clamp(0.36 * uLit * soft.a * (1.0 + wall * (1.6 / (1.0 + eye * eye) - 0.55)), 0.0, 1.0));
  float far = distance(vPlace, uSweep.xy) / max(uSweep.z, 1e-3);
  float ring = smoothstep(0.45, 0.82, far) * smoothstep(1.0, 0.82, far) * uSweep.w;
  c = mix(c, uSweepColor, clamp(ring * (0.75 + 0.6 * pow(1.0 - clamp(n.z, 0.0, 1.0), 2.0)), 0.0, 1.0));
  gl_FragColor = vec4(fine(c), 1.0) * uWindow.z * covered(outline);
}
`;

/// Keeps the dark inside from being seen through the metal while that fades, but not from lying under its soft edges.
export const veilFragment = /* glsl */ `
${COVER}
void main() {
  if (covered(toOutline()) < 0.99) discard;
  gl_FragColor = vec4(0.0);
}
`;
