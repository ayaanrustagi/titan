// Rounded rectangles seen from above, with the curvature-continuous corners Apple uses.
// A station is { x, z, nx, nz }: a point on the outline and its outward direction.

const SMOOTHING = 1.22;   // how much further than a plain arc the corner reaches
const RAMP = 0.34;        // share of the corner spent easing the curvature in, and out again
const FINE = 24;          // integration steps per output step

function turned(t) {
  const area = 1 - RAMP;
  if (t < RAMP) return (t * t) / (2 * RAMP) / area;
  if (t > 1 - RAMP) return 1 - ((1 - t) * (1 - t)) / (2 * RAMP) / area;
  return (t - RAMP / 2) / area;
}

function unitCorner(steps) {
  const points = [{ x: 0, z: 0, angle: 0 }];
  let x = 0, z = 0;
  for (let i = 0; i < steps * FINE; i += 1) {
    const angle = turned((i + 0.5) / (steps * FINE)) * Math.PI / 2;
    x -= Math.sin(angle);
    z += Math.cos(angle);
    if ((i + 1) % FINE === 0) points.push({ x, z, angle: turned((i + 1) / (steps * FINE)) * Math.PI / 2 });
  }
  return points.map((p) => ({ x: p.x / z, z: p.z / z - 1, angle: p.angle }));
}

export function roundedRect({ width, depth, corner, centerZ = 0, steps = 9, frontStops = [] }) {
  const reach = corner * SMOOTHING, unit = unitCorner(steps);
  const vertices = [[1, 1], [-1, 1], [-1, -1], [1, -1]];
  return vertices.flatMap(([sx, sz], quarter) => {
    const c = Math.round(Math.cos(quarter * Math.PI / 2)), s = Math.round(Math.sin(quarter * Math.PI / 2));
    const stations = unit.map((p) => ({
      x: sx * width / 2 + (p.x * c - p.z * s) * reach,
      z: centerZ + sz * depth / 2 + (p.x * s + p.z * c) * reach,
      nx: Math.cos(p.angle + quarter * Math.PI / 2),
      nz: Math.sin(p.angle + quarter * Math.PI / 2),
    }));
    if (quarter !== 0) return stations;
    const stops = frontStops.map((x) => ({ x, z: centerZ + depth / 2, nx: 0, nz: 1 }));
    return [...stations, ...stops];
  });
}

export const inset = (station, by) => ({ x: station.x - station.nx * by, z: station.z - station.nz * by });

// Half the width of the outline at a given z, for parts that follow its rounded ends.
export function halfWidthAt(stations, z, by) {
  const right = stations.map((s) => inset(s, by)).filter((p) => p.x > 0);
  let best = 0;
  right.forEach((a, i) => {
    const b = right[(i + 1) % right.length];
    if ((a.z - z) * (b.z - z) > 0 || a.z === b.z) return;
    best = Math.max(best, a.x + (b.x - a.x) * (z - a.z) / (b.z - a.z));
  });
  return best;
}
