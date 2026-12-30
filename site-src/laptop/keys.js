import { mergeGeometries } from "three/addons/utils/BufferGeometryUtils.js";
import { KEY, KEYBOARD, KEY_PITCH, WELL } from "./sizes.js";
import { LAYOUT } from "./layout.js";
import { roundedRect } from "./outline.js";
import { DECK, WALL, bevelled, edgeBevel, face, loft } from "./shape.js";
import { baseDark } from "./base.js";

const left = -WELL.width / 2 + KEYBOARD.border;
const back = WELL.rear + KEYBOARD.border;
const HALF_KEYS = { left: ["low"], right: ["low"], "up down": ["high", "low"] };

// Every key as { x, z, width, depth } in millimetres, centre and size of its cap.
function keyBoxes() {
  return LAYOUT.flatMap((row, r) => {
    let at = 0;
    return row.flatMap(([name, units]) => {
      const x = left + (at + units / 2) * KEY_PITCH, width = units * KEY_PITCH - KEY.gap;
      const z = back + (r + 0.5) * KEY_PITCH, depth = KEY_PITCH - KEY.gap;
      at += units;
      const halves = HALF_KEYS[name];
      if (!halves) return [{ x, z, width, depth }];
      const small = depth / 2 - 0.25;
      return halves.map((h) => ({ x, z: z + (h === "low" ? 1 : -1) * (depth - small) / 2, width, depth: small }));
    });
  });
}

function keyCap({ x, z, width, depth }) {
  const outline = roundedRect({ width, depth, corner: KEY.corner, centerZ: z, steps: 4 })
    .map((s) => ({ ...s, x: s.x + x }));
  const { rows, after } = edgeBevel({ in: 0, y: KEY.top }, KEY.bevel, DECK, WALL);
  const side = [...rows, after, { in: 0, y: KEY.bottom, shade: 0.25, out: 1, up: 0 }];
  return [
    face(outline.map((s) => bevelled(s, KEY.bevel)), KEY.top),
    loft(outline, () => side),
  ];
}

// Keys, well, ports and feet: one mesh, one material.
export const keyboard = () => mergeGeometries([...keyBoxes().flatMap(keyCap), ...baseDark()]);
