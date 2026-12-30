// Unpacks what make/bake.py has made: the shape of the head (art/head.bin) and its light and shade (art/maps.webp).
import * as THREE from "three";

const TYPES = { int16: Int16Array, uint16: Uint16Array };

async function fetched(url) {
  const answer = await fetch(url);
  if (!answer.ok) throw new Error(`${url}: ${answer.status}`);
  return answer;
}

export async function loadShape(url) {
  const file = await (await fetched(url)).arrayBuffer(), size = new DataView(file).getUint32(0, true);
  const info = JSON.parse(new TextDecoder().decode(new Uint8Array(file, 4, size)));
  const parts = Object.fromEntries(Object.entries(info.parts).map(([name, [from, count, type]]) => [name, new TYPES[type](file, 4 + size + from, count)]));
  return { ...info, parts };
}

const scaled = (from, by) => Float32Array.from(from, (v) => v / by);

/// Adds the left half. Both halves keep their own points in the middle, so the keel stays a sharp edge.
function doubled(from, width, flips) {
  const out = new Float32Array(from.length * 2);
  out.set(from);
  for (let i = 0; i < from.length; i += 1) out[from.length + i] = flips && i % width === 0 ? -from[i] : from[i];
  return out;
}

function mirrored(index, points) {
  const out = new Uint16Array(index.length * 2);
  out.set(index);
  for (let i = 0; i < index.length; i += 3) out.set([index[i] + points, index[i + 2] + points, index[i + 1] + points], index.length + i);
  return out;
}

function joined(a, b) {
  const out = new Uint16Array(a.length + b.length);
  out.set(a);
  out.set(b, a.length);
  return out;
}

function geometry(attributes, index) {
  const g = new THREE.BufferGeometry();
  for (const [name, [data, width]] of Object.entries(attributes)) g.setAttribute(name, new THREE.BufferAttribute(data, width));
  g.setIndex(new THREE.BufferAttribute(index, 1));
  return g;
}

export function makeGeometries({ parts, unit, wall }) {
  const points = parts.metal.length / 3, half = (name, width, by) => [doubled(scaled(parts[name], by), width, width > 1), width];
  return {
    metal: geometry({
      position: half("metal", 3, unit), aNormal: half("metalNormal", 3, 32767), aPlain: half("metalPlain", 3, 32767), aDeep: half("metalDeep", 1, 255), aPlace: half("metalPlace", 2, unit), aBeyond: half("metalBeyond", 4, unit),
    }, joined(mirrored(parts.metalIndex.subarray(0, wall), points), mirrored(parts.metalIndex.subarray(wall), points))),
    hollow: geometry({ position: half("hollow", 3, unit) }, mirrored(parts.hollowIndex, parts.hollow.length / 3)),
    pane: geometry({ position: [scaled(parts.pane, unit), 3] }, parts.paneIndex),
    drop: new THREE.PlaneGeometry(748, 888),
  };
}

const packVertex = "varying vec2 vAt; void main() { vAt = uv; gl_Position = vec4(position.xy, 0.0, 1.0); }";
const packFragment = `
uniform sampler2D uSheet;
uniform vec4 uParts[4];
varying vec2 vAt;
float part(vec4 r) { return texture2D(uSheet, r.xy + clamp(vAt * r.zw, vec2(0.0005), r.zw - 0.0005)).r; }
void main() { gl_FragColor = vec4(part(uParts[0]), part(uParts[1]), part(uParts[2]), part(uParts[3])); }`;

/// One grey picture holds all masks. This sorts them into the channels of a few textures, each with its own mipmaps.
export async function loadMaps(renderer, url, { maps, sheet }) {
  const image = new Image();
  image.src = url;
  image.crossOrigin = "anonymous";
  await image.decode();
  const source = new THREE.Texture(image);
  Object.assign(source, { flipY: false, generateMipmaps: false, minFilter: THREE.LinearFilter, needsUpdate: true });
  const uniforms = { uSheet: { value: source }, uParts: { value: [0, 1, 2, 3].map(() => new THREE.Vector4()) } };
  const material = new THREE.ShaderMaterial({ uniforms, vertexShader: packVertex, fragmentShader: packFragment, depthTest: false, depthWrite: false, blending: THREE.NoBlending });
  const quad = new THREE.Mesh(new THREE.PlaneGeometry(2, 2), material), camera = new THREE.Camera(), scene = new THREE.Scene();
  quad.frustumCulled = false;
  scene.add(quad);
  const pack = (width, height, names) => {
    const target = new THREE.WebGLRenderTarget(width, height, { depthBuffer: false, generateMipmaps: true, minFilter: THREE.LinearMipmapLinearFilter, anisotropy: Math.min(8, renderer.capabilities.getMaxAnisotropy()) });
    names.forEach((name, i) => { const [x, y, w, h] = maps[name]; uniforms.uParts.value[i].set(x / sheet[0], y / sheet[1], w / sheet[0], h / sheet[1]); });
    const before = renderer.getRenderTarget();
    renderer.setRenderTarget(target);
    renderer.render(scene, camera);
    renderer.setRenderTarget(before);
    return target.texture;
  };
  const packed = {
    uRound: pack(400, 400, ["deep round", "rim round", "chalk round", "under round"]),
    uHaze: pack(260, 260, ["haze round", "haze round", "haze round", "haze round"]),
    uSoft: pack(374, 444, ["deep", "under", "haze", "lit"]),
    uCrisp: pack(1272, 1510, ["rim", "chalk", "grain", "drop"]),
  };
  for (const thing of [source, material, quad.geometry]) thing.dispose();
  return packed;
}
