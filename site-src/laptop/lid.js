import { mergeGeometries } from "three/addons/utils/BufferGeometryUtils.js";
import { BODY, GASKET, GLASS_BOTTOM, GLASS_Y, LID, LID_EDGE } from "./sizes.js";
import { halfWidthAt, inset, roundedRect } from "./outline.js";
import { WALL, edgeBevel, face, loft, strip, topRound } from "./shape.js";
import { LOGO, LOGO_SIZE } from "./logo.js";

const STRIP_ROWS = 14;
const STRIP_BOTTOM = LID.rear + 0.9;
const STRIP_SINK = 1.5;         // how far the plastic curls back at the hinge
const SEAM = 0.18;              // dark line between the glass and the plastic under it
const LOGO_PROUD = 0.012;
const EDGE_LIFT = 0.9;         // the cut edge is polished brighter than the blasted faces

const FRONT = { in: 1, y: 0, out: 0, up: -1 };   // the side of the display, running inwards

const centerZ = (LID.rear + LID.front) / 2;
const outline = roundedRect({
  width: BODY.width, depth: LID.front - LID.rear, corner: BODY.corner, centerZ, steps: 22,
});
const ringAt = (by) => outline.map((s) => inset(s, by));

export function lidMetal() {
  const { bevel, rim, backInset, backRise } = LID_EDGE;
  const { rows, before, after } = edgeBevel({ in: 0, y: LID.face }, bevel, { ...WALL, y: 1 }, FRONT, { shade: ({ up }) => 1 - EDGE_LIFT * up });
  const edge = [
    ...topRound(backInset, backRise, LID.back, { steps: 7 }), before, ...rows, after,
    { in: rim + 0.1, y: LID.face, shade: 1 + EDGE_LIFT, out: 0, up: -1 },
  ];
  return mergeGeometries([loft(outline, () => edge), face(ringAt(backInset), LID.back)]);
}

function gasket() {
  const { inner, height } = GASKET, { rim } = LID_EDGE, middle = (rim + inner) / 2, half = (inner - rim) / 2;
  const rows = Array.from({ length: 6 }, (_, i) => {
    const a = i / 5 * Math.PI;
    return { in: middle - half * Math.cos(a), y: LID.face - height * Math.sin(a) };
  });
  return loft(outline, () => rows);
}

// The matte plastic between the glass and the hinge, curling back at the bottom.
function chin() {
  const rows = Array.from({ length: STRIP_ROWS }, (_, i) => {
    const t = i / (STRIP_ROWS - 1), z = GLASS_BOTTOM - SEAM + (STRIP_BOTTOM - GLASS_BOTTOM + SEAM) * t;
    return { half: halfWidthAt(outline, z, GASKET.inner), y: LID.face + 0.12 + STRIP_SINK * t ** 3, z };
  });
  return strip(rows);
}

export function lidDark() {
  const backing = face(ringAt(LID_EDGE.rim), LID.face + 0.3, { down: true, shade: 0.02 });
  return mergeGeometries([gasket(), chin(), backing]);
}

// Black border and display in one piece, so the camera notch in the picture has no seam.
export function glassPanel() {
  const upper = ringAt(GASKET.inner - 0.1).filter((p) => p.z > centerZ);
  const half = BODY.width / 2 - GASKET.inner + 0.1;
  const corners = [{ x: -half, z: GLASS_BOTTOM }, { x: half, z: GLASS_BOTTOM }];
  return face([...upper, ...corners], GLASS_Y, { down: true });
}

export function logoShape() {
  return mergeGeometries(LOGO.map((part) => face(
    part.map(([x, y]) => ({ x: -x * LOGO_SIZE, z: centerZ - y * LOGO_SIZE })), LID.back + LOGO_PROUD,
  )));
}
