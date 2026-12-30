// The outline of an eye, cut into upright slices. A blur of the whole eye is then a short sum that a shader can do anywhere.
export const SLICES = 6;
const LONG = 130, STROKE = 5;

/// How far a curve is below the line between both corners, `x` from the inner corner.
function above(x, arch) {
  const t = (2 * x) / (124 + Math.sqrt(15376 + 24 * x));
  return -112 * arch * t * (1 - t);
}
function below(x, low) {
  if (x <= 102) {
    const t = (2 * x) / (96 + Math.sqrt(9216 + 24 * x));
    return low * (112 * t * (1 - t) + 58 * t * t);
  }
  const t = (2 * (x - 102)) / (52 + Math.sqrt(Math.max(0, 2704 - 96 * (x - 102))));
  return low * (58 * (1 - t) ** 2 + 70 * t * (1 - t));
}

/// Length of a piece of a curve (above or below) that lies on a slope. No closures here, because this runs in every frame.
function lengthOf(curve, bend, slope, from, to) {
  const step = (to - from) / 4;
  let sum = 0, last = curve(from, bend);
  for (let i = 1; i <= 4; i += 1) {
    const next = curve(from + step * i, bend), rise = slope * step + next - last;
    sum += Math.sqrt(step * step + rise * rise);
    last = next;
  }
  return sum;
}

/// Fills the numbers for the shader from `face.eyes`. Same formulas as path() in the first version of the page.
export function setEyes(uniforms, e) {
  const open = e.open + e.voice * 0.35, arch = e.arch + e.voice * 0.4;
  const low = open * (1 - e.smile) - 0.16 * e.smile, slope = (2 * e.level - 56) / LONG;
  uniforms.uEye.value.set(314 + e.x * 13, 356 - e.level + e.y * 10, e.gap / 2, slope);
  uniforms.uLid.value.set(arch, low, 0.9 * Math.min(1, Math.max(0, e.open)));
  uniforms.uGlow.value.set(e.r / 255, e.g / 255, e.b / 255);
  const wide = LONG / SLICES, slices = uniforms.uSlice.value;
  for (let i = 0; i < SLICES; i += 1) {
    const from = i * wide, to = from + wide, x = from + wide / 2, a = slope * x + above(x, arch), b = slope * x + below(x, low), tall = Math.abs(b - a);
    const around = lengthOf(above, arch, slope, from, to) + lengthOf(below, low, slope, from, to);
    // Both strokes lie on each other while the eye is shut.
    const apart = Math.min(1, (STROKE + tall) / (2 * STROKE));
    slices[i * 4] = x;
    slices[i * 4 + 1] = Math.min(a, b);
    slices[i * 4 + 2] = Math.max(a, b);
    slices[i * 4 + 3] = (STROKE * apart * around) / (2 * wide);
  }
}
