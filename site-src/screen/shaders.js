// The layers of the display. They are mixed the way macOS mixes them: in the values of the screen, not in linear light.

/// Places a unit square on the panel, in pixels with y down. uIn is where its picture is, 0..1.
const PLACE = /* glsl */ `
uniform vec2 uPanel;
uniform vec4 uAt, uIn;
varying vec2 vUv, vAt;
void put(vec2 at, vec2 k) {
  vAt = at;
  vUv = mix(uIn.xy, uIn.zw, k);
  gl_Position = vec4(at.x / uPanel.x * 2.0 - 1.0, 1.0 - at.y / uPanel.y * 2.0, 0.0, 1.0);
}
`;

export const flat = `${PLACE}void main() { put(mix(uAt.xy, uAt.zw, position.xy), position.xy); }`;

/// The genie of the Dock: first the lower edge is drawn into a neck, then the window slides down through it.
export const genie = `${PLACE}
uniform vec3 uDock;
uniform float uOpen;
void main() {
  vec2 k = position.xy;
  float curve = 1.0 - smoothstep(0.40, 1.0, uOpen), slide = 1.0 - smoothstep(0.0, 0.74, uOpen);
  float low = mix(uAt.w, uDock.y, smoothstep(0.0, 0.72, curve));
  float y = mix(mix(uAt.y, uDock.y, slide), low, k.y);
  float along = clamp((y - uAt.y) / (uDock.y - uAt.y), 0.0, 1.0);
  float neck = smoothstep(0.0, 1.0, along) * curve;
  float middle = mix((uAt.x + uAt.z) * 0.5, uDock.x, neck), wide = mix(uAt.z - uAt.x, uDock.z, neck);
  put(vec2(middle + (k.x - 0.5) * wide, y), k);
}
`;

/// Day and night of the same piece. The night is a drop of glass that grows out of the pointer: inside it is dark,
/// its rim bends what is behind it and catches the light. uNight is its middle, its radius and the width of the rim.
const NIGHT = /* glsl */ `
uniform sampler2D uLight, uDark;
uniform vec4 uNight, uAt, uIn;
uniform float uGlass;
const float EDGE = 2.5, BEND = 0.42, SHADOW = 0.16;
/// 1 at the rim and outside, 0 where the glass is flat.
float curve() { return 1.0 - clamp((uNight.z - distance(vAt, uNight.xy)) / uNight.w, 0.0, 1.0); }
float night() { return clamp((uNight.z - distance(vAt, uNight.xy)) / EDGE + 0.5, 0.0, 1.0); }
vec2 bent() {
  float k = curve();
  vec2 away = (vAt - uNight.xy) / max(distance(vAt, uNight.xy), 1.0);
  vec2 uv = vUv + away * (k * k * k * BEND * uNight.w * uGlass) * (uIn.zw - uIn.xy) / (uAt.zw - uAt.xy);
  return clamp(uv, uIn.xy, uIn.zw);
}
/// Light on the rim, strongest at the upper left and the lower right, and a soft shadow around the drop.
/// Works on every layer by itself, because the mix of the layers then gets the same light as each of them.
vec4 glass(vec4 color) {
  if (uGlass <= 0.0) return color;
  float far = distance(vAt, uNight.xy), depth = uNight.z - far, k = curve(), dark = night();
  vec2 away = (vAt - uNight.xy) / max(far, 1.0);
  float side = 0.30 + 0.70 * pow(abs(dot(away, vec2(0.7071, 0.7071))), 1.5);
  float line = exp(-pow(max(depth, 0.0) / (EDGE * 0.9), 2.0)) * 0.62 * side + k * k * k * k * 0.13;
  float shade = exp(-max(-depth, 0.0) / (uNight.w * 0.38)) * SHADOW * (1.0 - dark);
  color.rgb *= 1.0 - shade * uGlass;
  color.rgb += (color.a - color.rgb) * line * dark * uGlass;
  return color;
}
`;

export const piece = /* glsl */ `
varying vec2 vUv, vAt;
uniform float uShow, uShade;
${NIGHT}
void main() {
  vec4 color = mix(texture2D(uLight, vUv), texture2D(uDark, bent()), night()) * uShow;
  color.rgb *= 1.0 - uShade;
  gl_FragColor = glass(color);
}
`;

/// The wallpaper with Dock and menu bar. A trace of noise hides the bands of a smooth sky.
export const desk = /* glsl */ `
varying vec2 vUv, vAt;
${NIGHT}
float grain(vec2 at) { return fract(52.9829189 * fract(dot(floor(at), vec2(0.06711056, 0.00583715)))); }
void main() {
  vec4 color = glass(vec4(mix(texture2D(uLight, vUv).rgb, texture2D(uDark, bent()).rgb, night()), 1.0));
  gl_FragColor = vec4(color.rgb + (grain(vAt) - 0.5) * 1.6 / 255.0, 1.0);
}
`;

/// The Dock once more, over the neck of the window that comes out of it.
export const dock = /* glsl */ `
varying vec2 vUv, vAt;
uniform float uShow, uCorner;
${NIGHT}
void main() {
  vec2 half_ = (uAt.zw - uAt.xy) * 0.5, q = abs(vAt - (uAt.xy + uAt.zw) * 0.5) - half_ + uCorner;
  float edge = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - uCorner;
  float show = uShow * clamp(0.5 - edge, 0.0, 1.0);
  gl_FragColor = vec4(mix(texture2D(uLight, vUv).rgb, texture2D(uDark, vUv).rgb, night()) * show, show);
}
`;

export const pointer = /* glsl */ `
varying vec2 vUv, vAt;
uniform sampler2D uMarks;
void main() { gl_FragColor = texture2D(uMarks, vUv); }
`;

/// His own pointer and its tags.
export const agent = /* glsl */ `
varying vec2 vUv, vAt;
uniform sampler2D uAgent;
uniform float uShow;
void main() { gl_FragColor = texture2D(uAgent, vUv) * uShow; }
`;

/// A thin ring that spreads from the tip with every click.
export const ring = /* glsl */ `
varying vec2 vUv, vAt;
uniform vec2 uTip;
uniform vec3 uRing;   // radius, width, light
void main() {
  float far = abs(length(vAt - uTip) - uRing.x), px = 1.2;
  float line = 1.0 - smoothstep(uRing.y * 0.5 - px, uRing.y * 0.5 + px, far), shade = exp(-far * far / (uRing.y * uRing.y * 3.0)) * 0.3;
  gl_FragColor = vec4(vec3(line), line + shade * (1.0 - line)) * uRing.z;
}
`;

/// The black island: straight at the top, curved out into the edge of the display, round below.
export const island = /* glsl */ `
varying vec2 vUv, vAt;
uniform sampler2D uMarks;
uniform vec4 uBody, uClick, uCheck;
uniform vec3 uShow, uBlue, uOrange, uGreen;
uniform vec2 uMiddle;
uniform float uUnit, uTap, uLevels[5];

float body(vec2 p) {
  float corner = uBody.z, flare = uBody.w;
  vec2 q = vec2(abs(p.x) - uBody.x + corner, p.y - uBody.y + corner);
  vec2 o = max(q, 0.0);
  // A power of 2.5 instead of 2 gives the smooth corners of the system.
  float round_ = pow(pow(o.x, 2.5) + pow(o.y, 2.5), 0.4) + min(max(q.x, q.y), 0.0) - corner;
  vec2 f = vec2(abs(p.x) - uBody.x - flare, p.y - flare);
  float wing = f.x < 0.0 && f.y < 0.0 && abs(p.x) > uBody.x - 1.0 ? flare - length(f) : 1e3;
  return min(round_, wing);
}

/// A symbol comes out of a blur while it grows, like the symbols of the system when one takes the place of another.
float mark(vec4 where_, vec2 p, float size, float show) {
  vec2 k = p / (size * mix(0.62, 1.0, show)) + 0.5;
  float inside = step(0.0, min(k.x, k.y)) * step(max(k.x, k.y), 1.0);
  return texture2D(uMarks, mix(where_.xy, where_.zw, clamp(k, 0.0, 1.0)), 3.2 * (1.0 - show)).a * inside * show;
}

float wave(vec2 p) {
  float most = 0.0;
  for (int i = 0; i < 5; i++) {
    float tall = (1.7 + 8.0 * uLevels[i] * uShow.x) * uUnit, thin = 1.7 * uUnit;
    vec2 q = vec2(p.x - (float(i) - 2.0) * 6.2 * uUnit, max(abs(p.y) - tall + thin, 0.0));
    most = max(most, clamp(0.5 - (length(q) - thin), 0.0, 1.0));
  }
  return most;
}

void main() {
  float inside = clamp(0.5 - body(vec2(vAt.x - uMiddle.x, vAt.y)), 0.0, 1.0);
  vec2 p = vAt - vec2(uMiddle.y, uBody.y * 0.5);
  float side = 33.0 * uUnit;
  vec3 light = uBlue * wave(p / mix(0.7, 1.0, uShow.x)) * uShow.x
    + uOrange * mark(uClick, p, side * (1.0 - 0.16 * uTap), uShow.y) + uGreen * mark(uCheck, p, side, uShow.z);
  gl_FragColor = vec4(light * inside, inside);
}
`;

/// The finished picture goes into an sRGB texture, which wants linear light and stores the same values again.
export const finish = /* glsl */ `
varying vec2 vUv;
uniform sampler2D uPicture;
void main() {
  vec3 c = texture2D(uPicture, vUv).rgb;
  gl_FragColor = vec4(mix(c / 12.92, pow((c + 0.055) / 1.055, vec3(2.4)), step(0.04045, c)), 1.0);
}
`;
export const cover = "varying vec2 vUv; void main() { vUv = position.xy; gl_Position = vec4(position.xy * 2.0 - 1.0, 0.0, 1.0); }";
