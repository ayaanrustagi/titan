import { BufferAttribute, BufferGeometry, ShapeUtils, Vector2 } from "three";
import { inset } from "./outline.js";

// Skins the rings that `profile` gives at every station, always the same number of points, listed
// from the top of the part outwards and down: profile(station) -> [{ in, y, shade?, out?, up? }].
// `out` and `up` fix the normal; points without them get an averaged one. `at` replaces the
// station for one point; `bend` and `mid` come from edgeBevel.
export function loft(stations, profile) {
  const rings = stations.map((station) => profile(station).map((p) => {
    const s = p.at ?? station, turned = ({ out, up }) => [s.nx * out, up, s.nz * out];
    return {
      ...inset(s, p.in), y: p.y, shade: p.shade ?? 1,
      normal: p.out === undefined ? null : turned(p),
      bend: p.bend && [-s.nx * p.bend.in, p.bend.y, -s.nz * p.bend.in, p.bend.size],
      mid: p.mid && [...turned(p.mid), p.mid.shade],
    };
  }));
  const rows = rings[0].length, count = rings.length;
  const points = rings.flat(), index = [];
  for (let i = 0; i < count; i += 1) {
    const here = i * rows, next = ((i + 1) % count) * rows;
    for (let j = 0; j < rows - 1; j += 1) {
      index.push(here + j, next + j, here + j + 1, next + j, next + j + 1, here + j + 1);
    }
  }
  return finish(points, index);
}

const NONE = [0, 0, 0, 0];
const packed = (points, size, read) => new BufferAttribute(new Float32Array(points.flatMap(read)), size);

// Area-weighted normals keep the wide faces flat and put all the turning into the bevels.
function finish(points, index) {
  const geometry = new BufferGeometry();
  geometry.setAttribute("position", packed(points, 3, (p) => [p.x, p.y, p.z]));
  geometry.setAttribute("shade", packed(points, 1, (p) => p.shade ?? 1));
  geometry.setAttribute("bend", packed(points, 4, (p) => p.bend ?? NONE));
  geometry.setAttribute("mid", packed(points, 4, (p) => p.mid ?? NONE));
  geometry.setIndex(index);
  geometry.computeVertexNormals();
  points.forEach((p, i) => { if (p.normal) geometry.attributes.normal.setXYZ(i, ...p.normal); });
  return geometry;
}

const flat = (points) => points.map((p) => new Vector2(p.x, p.z));

// A flat face at height y, looking up (or down), with optional holes. Points are { x, z }.
export function face(outline, y, { holes = [], down = false, shade = 1 } = {}) {
  const all = [outline, ...holes].flat().map((p) => ({ x: p.x, y, z: p.z, shade, bend: p.bend }));
  const triangles = ShapeUtils.triangulateShape(flat(outline), holes.map(flat));
  return finish(all, triangles.flatMap(([a, b, c]) => {
    const [p, q, r] = [all[a], all[b], all[c]];
    const looksUp = (q.z - p.z) * (r.x - p.x) - (q.x - p.x) * (r.z - p.z) > 0;
    return looksUp !== down ? [a, b, c] : [a, c, b];
  }));
}

// A strip of rows, each { half, y, z }: two columns from -half to +half,
// facing down when the rows run towards the hinge.
export function strip(rows, shade = 1) {
  const points = rows.flatMap((r) => [{ x: -r.half, y: r.y, z: r.z, shade }, { x: r.half, y: r.y, z: r.z, shade }]);
  const index = rows.slice(1).flatMap((_, i) => {
    const a = i * 2;
    return [a, a + 2, a + 1, a + 1, a + 2, a + 3];
  });
  return finish(points, index);
}

const QUARTER = Math.PI / 2;
const facing = (out, up) => ({ out: out / Math.hypot(out, up), up: up / Math.hypot(out, up) });

// Quarter turn from "up" to "out": the edge of a top face. `from` is the inset of the wall below.
export function topRound(reach, rise, y, { from = 0, steps = 3 } = {}) {
  return Array.from({ length: steps + 1 }, (_, i) => {
    const a = i / steps * QUARTER;
    return { in: from + reach * (1 - Math.sin(a)), y: y - rise * (1 - Math.cos(a)), ...facing(Math.sin(a) * rise, Math.cos(a) * reach) };
  });
}

// Quarter turn from "out" to "down": the edge of an underside.
export function bottomRound(reach, rise, y, steps = 3) {
  return Array.from({ length: steps + 1 }, (_, i) => {
    const a = i / steps * QUARTER;
    return { in: reach * (1 - Math.cos(a)), y: y + rise * (1 - Math.sin(a)), ...facing(Math.cos(a) * rise, -Math.sin(a) * reach) };
  });
}

const unit = ({ out, up }) => facing(out, up);

// A small rounded edge around `corner`, from the face that leaves it along `a` to the one along `b`.
// Each side is { in, y, out, up }: the way the face runs and where it looks. Far away the shader
// keeps the edge a pixel or two wide (`bend`) and gives it one even colour (`mid`), because a
// bright line thinner than that breaks into dashes and sparkles when the machine moves.
export function edgeBevel(corner, size, a, b, { steps = 3, shade = () => 1, line, at } = {}) {
  const mid = unit({ out: unit(a).out + unit(b).out, up: unit(a).up + unit(b).up });
  const row = (t) => {
    const p = (1 - t) ** 2, q = t ** 2, bend = { in: a.in * p + b.in * q, y: a.y * p + b.y * q, size };
    return { in: corner.in + bend.in * size, y: corner.y + bend.y * size, bend, at };
  };
  const rows = Array.from({ length: steps + 1 }, (_, i) => {
    const t = i / steps, normal = unit({ out: a.out * (1 - t) + b.out * t, up: a.up * (1 - t) + b.up * t });
    return { ...row(t), ...normal, shade: shade(normal), mid: { ...mid, shade: line ?? shade(mid) } };
  });
  return { rows, before: { ...row(0), ...unit(a), shade: shade(unit(a)) }, after: { ...row(1), ...unit(b), shade: shade(unit(b)) } };
}

export const DECK = { in: 1, y: 0, out: 0, up: 1 };     // a flat top, running inwards
export const WALL = { in: 0, y: -1, out: 1, up: 0 };    // an upright side, running down

// The outline of a flat face that ends where such an edge begins. Negative sizes are for holes.
export const bevelled = (station, size, from = 0) => ({
  ...inset(station, from + size),
  bend: [-station.nx * Math.sign(size), 0, -station.nz * Math.sign(size), Math.abs(size)],
});

// The edge of a hole in a top face, listed from inside the hole outwards.
export function holeBevel(size, y, shade) {
  const { rows } = edgeBevel({ in: 0, y }, size, { ...WALL, out: -1 }, { ...DECK, in: -1 }, { shade });
  return rows;
}
