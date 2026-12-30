// Titan's face as a real head: a metal shell with thickness, the dark inside behind it, and the eyes on that.
// Looking straight ahead it is the drawing of the app (macos/Helmet.swift and Titan.swift), at any size.
import * as THREE from "three";
import { SLICES, setEyes } from "./curves.js";
import { dropFragment, dropVertex, eyesFragment, eyesVertex, hollowFragment, hollowVertex } from "./eyes.glsl.js";
import { loadMaps, loadShape, makeGeometries } from "./head.js";
import { createOutline } from "./outline.js";
import { metalFragment, metalVertex, veilFragment } from "./metal.glsl.js";

/// Turning this far, in radians, brings in the reflections of the studio.
const WAKES = 0.13;

function makeUniforms(maps) {
  const uniforms = {
    uTurn: { value: new THREE.Matrix3() }, uSheet: { value: new THREE.Matrix3() }, uTurned: { value: 0 }, uWindow: { value: new THREE.Vector4(1, 1, 1, 1) }, uStone: { value: new THREE.Vector3() },
    uEye: { value: new THREE.Vector4() }, uLid: { value: new THREE.Vector3() }, uSlice: { value: new Float32Array(SLICES * 4) },
    uGlow: { value: new THREE.Vector3() }, uLit: { value: 0 }, uSweep: { value: new THREE.Vector4(0, 0, 1, 0) }, uSweepColor: { value: new THREE.Vector3() },
  };
  for (const [name, value] of Object.entries(maps)) uniforms[name] = { value };
  return uniforms;
}

function makeMesh(geometry, uniforms, vertexShader, fragmentShader, options) {
  const material = new THREE.ShaderMaterial({ uniforms, vertexShader, fragmentShader, transparent: true, premultipliedAlpha: true, toneMapped: false, ...options });
  const mesh = new THREE.Mesh(geometry, material);
  mesh.frustumCulled = false;
  return mesh;
}

export async function createFace(renderer, { art }) {
  const shape = await loadShape(new URL("head.bin", new URL(art, document.baseURI)));
  const uniforms = makeUniforms(await loadMaps(renderer, new URL("maps.webp", new URL(art, document.baseURI)).href, shape));
  const geometries = makeGeometries(shape);
  const outline = createOutline(geometries.metal);
  const drop = makeMesh(geometries.drop, uniforms, dropVertex, dropFragment, { depthTest: false, depthWrite: false });
  const metal = makeMesh(geometries.metal, uniforms, metalVertex, metalFragment);
  const veil = makeMesh(geometries.metal, uniforms, metalVertex, veilFragment, { colorWrite: false });
  const hollow = makeMesh(geometries.hollow, uniforms, hollowVertex, hollowFragment);
  const eyes = makeMesh(geometries.pane, uniforms, eyesVertex, eyesFragment, { depthWrite: false });
  const object = new THREE.Group();
  object.add(drop, veil, hollow, eyes, metal);
  object.children.forEach((mesh, i) => { mesh.renderOrder = i; });

  const face = {
    object,
    eyes: { open: 0.05, arch: 0, level: 0, smile: 0, gap: 208, x: 0, y: 0, voice: 0, r: 26, g: 97, b: 255, lit: 0 },
    shell: 1,
    turn: { yaw: 0, pitch: 0, roll: 0 },
    stone: { from: 0, to: 0, amount: 1 },
    sweep: { x: 314, y: 384, radius: 1, strength: 0, r: 255, g: 255, b: 255 },
    update,
    dispose() {
      for (const mesh of object.children) { mesh.geometry.dispose(); mesh.material.dispose(); }
      for (const name of ["uRound", "uHaze", "uSoft", "uCrisp"]) uniforms[name].value.dispose();
    },
  };
  const matrix = new THREE.Matrix4(), angles = new THREE.Euler(0, 0, 0, "ZXY");

  /// The metal comes last, so its soft edges lie on the dark inside and on the eyes. While it fades, the veil keeps the dark
  /// inside from being seen through it, and only the eyes shine through.
  function setShell() {
    const shell = Math.min(1, Math.max(0, face.shell)), isSolid = shell > 0.999;
    metal.visible = hollow.visible = shell > 0.001;
    veil.visible = metal.visible && !isSolid;
    eyes.material.depthTest = isSolid;
    drop.visible = metal.visible && face.stone.to > face.stone.from && face.stone.amount > 0.002;
    return isSolid ? 1 : shell;
  }

  function update({ width, height, dpr }) {
    const { turn, sweep, stone } = face;
    if (!(width > 0 && height > 0 && dpr > 0)) return;
    uniforms.uWindow.value.set(height, dpr, setShell(), 768 / Math.max(1, Math.abs(object.scale.y) * dpr));
    uniforms.uStone.value.set(stone.from, stone.to, stone.amount);
    uniforms.uTurn.value.setFromMatrix4(matrix.makeRotationFromEuler(angles.set(turn.pitch, turn.yaw, -turn.roll)));
    if (drop.visible) outline.follow(uniforms.uSheet.value, uniforms.uTurn.value);
    uniforms.uTurned.value = 1 - Math.exp(-(turn.yaw * turn.yaw + turn.pitch * turn.pitch) / (WAKES * WAKES));
    uniforms.uLit.value = face.eyes.lit;
    uniforms.uSweep.value.set(sweep.x, sweep.y, sweep.radius, sweep.strength);
    uniforms.uSweepColor.value.set(sweep.r / 255, sweep.g / 255, sweep.b / 255);
    setEyes(uniforms, face.eyes);
  }
  return face;
}
