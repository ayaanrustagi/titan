// Millimetres. x right, y up, z towards the viewer. Origin: hinge line, desk height.
export const BODY = { width: 304.1, depth: 215, corner: 11 };

export const FEET = 0.8;
export const BASE = { bottom: FEET, top: FEET + 7.4, rear: -2.85, front: 212.15 };
export const BASE_EDGE = { bevel: 0.48, bottomInset: 4.8, bottomRise: 3.9 };

// The lid turns about this axis, which sits just inside the rear top edge of the base.
export const AXIS_Y = BASE.top - 2.6;
export const LID_GAP = 0.25;

// Lid space: x right, y away from the display (up when closed), z from hinge to top edge.
export const LID = { face: 2.6 + LID_GAP, back: 2.6 + LID_GAP + 3.65, rear: BASE.rear, front: BASE.front };
export const LID_EDGE = { bevel: 0.3, rim: 0.72, backInset: 2.7, backRise: 2.2 };
export const GASKET = { inner: 1.4, height: 0.14 };

export const SCREEN = { width: 289.6, height: 188.3, top: LID.front - 7.25, corner: 5.6 };
export const GLASS_BOTTOM = SCREEN.top - SCREEN.height - 8.7;
export const GLASS_Y = LID.face + 0.02;

export const KEY_PITCH = 19;
export const KEY = { gap: 2.5, corner: 1.5, bevel: 0.28, top: BASE.top - 0.18, bottom: BASE.top - 1.35 };
export const KEYBOARD = { columns: 14.5, rows: 6, border: 0.75 };
export const WELL = {
  width: KEYBOARD.columns * KEY_PITCH + KEYBOARD.border * 2,
  depth: KEYBOARD.rows * KEY_PITCH + KEYBOARD.border * 2,
  rear: BASE.rear + 9.9, corner: 2.6, floor: BASE.top - 1.7,
};
export const TRACKPAD = { width: 120, depth: 79, gap: 0.24, corner: 4.2, front: BASE.front - 5.6, tone: 0.9 };

export const THUMB = { width: 55, flare: 4.4, depth: 3, height: 2.7 };
