// Values that follow the scroll. A track goes through its keys without ever changing speed suddenly.
export const clamp = (v, low = 0, high = 1) => Math.min(high, Math.max(low, v));
export const mix = (a, b, t) => a + (b - a) * t;
/// Sizes are mixed by ratio. Mixed by difference, a thing that shrinks a lot seems to speed up at the end.
export const mixSize = (a, b, t) => a * (b / a) ** t;
export const damp = (now, goal, rate, dt) => goal + (now - goal) * Math.exp(-rate * dt);

/// Cubic curve through [place, value] keys that never overshoots and rests where two values are the same.
export function track(keys) {
  const x = keys.map((k) => k[0]), v = keys.map((k) => k[1]), last = keys.length - 1;
  const rise = x.slice(1).map((_, i) => (v[i + 1] - v[i]) / (x[i + 1] - x[i]));
  const slope = v.map((_, i) => {
    if (i === 0 || i === last || rise[i - 1] * rise[i] <= 0) return 0;
    const a = x[i] - x[i - 1], b = x[i + 1] - x[i];
    return (3 * (a + b)) / ((2 * b + a) / rise[i - 1] + (b + 2 * a) / rise[i]);
  });
  return (p) => {
    if (p <= x[0]) return v[0];
    if (p >= x[last]) return v[last];
    let i = 0;
    while (p > x[i + 1]) i += 1;
    const w = x[i + 1] - x[i], t = (p - x[i]) / w, t2 = t * t, t3 = t2 * t;
    return (2 * t3 - 3 * t2 + 1) * v[i] + (t3 - 2 * t2 + t) * w * slope[i] + (3 * t2 - 2 * t3) * v[i + 1] + (t3 - t2) * w * slope[i + 1];
  };
}
