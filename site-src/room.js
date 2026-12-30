// What is behind everything: night, and a light that comes on behind him and turns the room to white stone.
import * as THREE from "three";
import { clamp } from "./track.js";

/// How soft the edge of the light is, as a part of the window's diagonal. So wide that it is never seen as an edge.
const SOFT = 1.1;
const vertex = "varying vec2 at; uniform vec2 size; void main() { at = vec2(position.x * .5 + .5, .5 - position.y * .5) * size; gl_Position = vec4(position.xy, 1., 1.); }";
const fragment = `varying vec2 at; uniform vec2 size, lamp; uniform sampler2D grain; uniform float from, to, scroll, light;
float noise(vec2 p) { return fract(52.9829189 * fract(dot(p, vec2(.06711056, .00583715)))) - .5; }
void main() {
  vec3 night = vec3(9., 9., 10.) / 255., stone = vec3(texture2D(grain, vec2(at.x, at.y + scroll) / 420.).r);
  float near = clamp((light * (1. + ${SOFT}) - distance(at, lamp) / length(size)) / ${SOFT}, 0., 1.);
  float inside = near * near * (3. - 2. * near) * clamp(at.y - from + .5, 0., 1.) * clamp(to - at.y + .5, 0., 1.);
  gl_FragColor = vec4(mix(night, stone, inside) + noise(gl_FragCoord.xy) / 255., 1.);
}`;

export async function createRoom(art) {
  const grain = await new THREE.TextureLoader().loadAsync(`${art}grain.webp`);
  grain.wrapS = grain.wrapT = THREE.RepeatWrapping;
  const uniforms = {
    size: { value: new THREE.Vector2() }, lamp: { value: new THREE.Vector2() }, grain: { value: grain },
    from: { value: 0 }, to: { value: 0 }, scroll: { value: 0 }, light: { value: 0 },
  };
  const mesh = new THREE.Mesh(new THREE.PlaneGeometry(2, 2), new THREE.ShaderMaterial({ vertexShader: vertex, fragmentShader: fragment, uniforms, depthTest: false, depthWrite: false }));
  mesh.frustumCulled = false;
  const scene = new THREE.Scene();
  scene.add(mesh);
  return {
    scene,
    set(vw, vh, { from, to, light, x, y, scroll }) {
      uniforms.size.value.set(vw, vh);
      uniforms.lamp.value.set(x, y);
      uniforms.from.value = from;
      uniforms.to.value = to;
      uniforms.light.value = light;
      uniforms.scroll.value = scroll % 420;
    },
    /// How bright it is where he is. He is a little behind the light, so he comes out of the dark last.
    at(light) {
      const near = clamp((light * (1 + SOFT) - 0.1) / SOFT);
      return near * near * (3 - 2 * near);
    },
  };
}
