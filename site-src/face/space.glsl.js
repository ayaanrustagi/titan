// Shared by all parts of the head. Lengths are units of the drawing (box of 628 by 768); in space y goes up.
export const SPACE = /* glsl */ `
uniform mat3 uTurn;
const float LENS = 2200.0;
const vec3 PIVOT = vec3(0.0, -20.0, -50.0);

vec3 turned(vec3 p) { return uTurn * (p - PIVOT) + PIVOT; }

// The head has a camera of its own, straight in front of it. So he looks the same wherever he is in the window.
vec2 seen(vec3 p) { return p.xy / (1.0 - p.z / LENS); }

// The push moves the point on the screen, in units of the drawing.
vec4 onScreen(vec3 p, vec2 push) {
  vec2 s = (seen(p) + push) / 768.0;
  vec4 spot = projectionMatrix * modelViewMatrix * vec4(s, 0.0, 1.0);
  vec4 deep = projectionMatrix * modelViewMatrix * vec4(s, p.z / 768.0, 1.0);
  spot.z = deep.z / deep.w * spot.w;
  return spot;
}

vec2 inBox(vec3 rest) { return vec2(314.0, 384.0) + seen(rest) * vec2(1.0, -1.0); }

vec3 seenNormal(vec3 p, vec3 n) {
  float w = 1.0 / (1.0 - p.z / LENS);
  return normalize(vec3(n.xy / w, n.z - dot(p.xy, n.xy) * w / LENS));
}
`;

export const WINDOW = /* glsl */ `
uniform vec4 uWindow;   // height in CSS pixels, device pixels for one of them, opacity of the helmet, units in a device pixel
`;

export const PAINT = /* glsl */ `
${WINDOW}
uniform vec3 uStone;    // from, to, how much

vec2 mapAt(vec2 p) { return (p + 60.0) / vec2(748.0, 888.0); }

// How much he is stone here. The edge is one device pixel wide.
float stoneHere() {
  float y = uWindow.x - gl_FragCoord.y / uWindow.y;
  return clamp((y - uStone.x) * uWindow.y + 0.5, 0.0, 1.0) * clamp((uStone.y - y) * uWindow.y + 0.5, 0.0, 1.0) * uStone.z;
}

// Hides the steps between close greys.
float noise() { return (fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715)))) - 0.5) / 255.0; }

vec3 fine(vec3 c) { return c + noise(); }
`;
