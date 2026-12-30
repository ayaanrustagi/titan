// The shadow of the stone is one flat picture, made for a head that looks straight ahead. When he turns, his outline changes
// a little. This finds the sheet (stretched, slanted and moved) that fits the outline that is seen now.
const LENS = 2200, PIVOT = [0, -20, -50];           // as in space.glsl.js
const WAYS = 24, EVERY = 3;

const ways = Array.from({ length: WAYS }, (_, i) => [Math.cos((2 * Math.PI * i) / WAYS), Math.sin((2 * Math.PI * i) / WAYS)]);

/// Points close to the outline. Others cannot get there by turning.
function closePoints(metal) {
  const at = metal.getAttribute("position"), plain = metal.getAttribute("aPlain"), out = [];
  for (let i = 0; i < at.count; i += EVERY) if (plain.getZ(i) < 0.62) out.push(at.getX(i) - PIVOT[0], at.getY(i) - PIVOT[1], at.getZ(i) - PIVOT[2]);
  return Float64Array.from(out);
}

/// The furthest seen point in every direction, for a turned head.
function reach(points, m, far, spots) {
  far.fill(-Infinity);
  for (let i = 0; i < points.length; i += 3) {
    const x = points[i], y = points[i + 1], z = points[i + 2];
    const w = 1 / (1 - (m[2] * x + m[5] * y + m[8] * z + PIVOT[2]) / LENS);
    const sx = (m[0] * x + m[3] * y + m[6] * z + PIVOT[0]) * w, sy = (m[1] * x + m[4] * y + m[7] * z + PIVOT[1]) * w;
    for (let k = 0; k < WAYS; k += 1) {
      const d = sx * ways[k][0] + sy * ways[k][1];
      if (d > far[k]) { far[k] = d; if (spots) spots[k] = [sx, sy]; }
    }
  }
}

/// Solves A x = b for a small square A by elimination. `b` may have many columns.
function solve(A, b) {
  const n = A.length, rows = A.map((row, i) => [...row, ...b[i]]);
  for (let i = 0; i < n; i += 1) {
    let best = i;
    for (let j = i + 1; j < n; j += 1) if (Math.abs(rows[j][i]) > Math.abs(rows[best][i])) best = j;
    [rows[i], rows[best]] = [rows[best], rows[i]];
    for (let j = 0; j < n; j += 1) {
      if (j === i) continue;
      const f = rows[j][i] / rows[i][i];
      for (let k = i; k < rows[j].length; k += 1) rows[j][k] -= f * rows[i][k];
    }
  }
  return rows.map((row, i) => row.slice(n).map((v) => v / row[i]));
}

export function createOutline(metal) {
  const points = closePoints(metal), rest = new Float64Array(WAYS), now = new Float64Array(WAYS), spots = [];
  reach(points, [1, 0, 0, 0, 1, 0, 0, 0, 1], rest, spots);
  // Six numbers of the sheet, as small changes, from how far the outline has moved in every direction. Solved once.
  const moves = ways.map(([nx, ny], k) => { const x = spots[k][0] / 384, y = spots[k][1] / 384; return [nx * x, nx * y, nx, ny * x, ny * y, ny]; });
  const square = moves[0].map((_, i) => moves[0].map((_, j) => moves.reduce((sum, m) => sum + m[i] * m[j], i === j ? 0.02 : 0)));
  const fit = solve(square, moves[0].map((_, i) => moves.map((m) => m[i]))), v = new Float64Array(fit.length);

  return {
    /// Runs in every frame on stone, so it makes nothing new.
    follow(sheet, turn) {
      reach(points, turn.elements, now);
      for (let i = 0; i < v.length; i += 1) {
        v[i] = 0;
        for (let k = 0; k < WAYS; k += 1) v[i] += fit[i][k] * (now[k] - rest[k]);
      }
      sheet.set(1 + v[0] / 384, v[1] / 384, v[2], v[3] / 384, 1 + v[4] / 384, v[5], 0, 0, 1);
    },
  };
}
