// What he does to the things behind him: a soft shadow on the MacBook, and the light of his eyes around him.
import * as THREE from "three";

const vertex = "varying vec2 at; void main() { at = uv * 2. - 1.; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.); }";
const fragment = `varying vec2 at; uniform vec3 color; uniform float shade, light;
float noise(vec2 p) { return fract(52.9829189 * fract(dot(p, vec2(.06711056, .00583715)))) - .5; }
void main() {
  float far = length(at), fall = pow(max(1. - far, 0.), 2.), under = pow(max(1. - length(at - vec2(0., -.07)) * 1.18, 0.), 1.4);
  float dark = clamp(under * 1.5, 0., 1.) * shade;
  gl_FragColor = vec4(color * fall * light + noise(gl_FragCoord.xy) / 255. * step(far, 1.), dark);
}`;

export function createAura() {
  const uniforms = { color: { value: new THREE.Vector3() }, shade: { value: 0 }, light: { value: 0 } };
  const material = new THREE.ShaderMaterial({ vertexShader: vertex, fragmentShader: fragment, uniforms, transparent: true, premultipliedAlpha: true, depthTest: false, depthWrite: false, toneMapped: false });
  const mesh = new THREE.Mesh(new THREE.PlaneGeometry(2.3, 2.3), material);
  mesh.renderOrder = -1;
  mesh.frustumCulled = false;
  return {
    mesh,
    set(eyes, { x, y }, height, shade, light) {
      mesh.position.set(x, y, 0);
      mesh.scale.setScalar(height);
      uniforms.color.value.set(eyes.r / 255, eyes.g / 255, eyes.b / 255);
      uniforms.shade.value = shade;
      uniforms.light.value = light * eyes.lit;
      mesh.visible = shade > 0.002 || light > 0.002;
    },
  };
}
