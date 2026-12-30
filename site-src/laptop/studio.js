import { BackSide, Color, Mesh, PMREMGenerator, PlaneGeometry, Scene, ShaderMaterial, SphereGeometry } from "three";

// The dark photo studio the metal reflects. Directions: x right, y up, z towards the viewer.
const SOFTBOXES = [
  // large overhead box, slightly behind: the top faces and every upper edge
  { at: [0, 9, -2.5], size: [15, 7], color: [1.0, 1.01, 1.04], power: 4.8, soft: 0.5 },
  // dim canopy between the overhead box and the front light, so bevels turn without a dark gap
  { at: [0, 8, 6.5], size: [18, 8], color: [1.0, 1.0, 1.02], power: 1.8, soft: 1.0 },
  // broad low light in front, reaching below the desk line: gives the front wall its gradient
  { at: [0, -2.3, 8.7], size: [22, 11.5], color: [1.0, 1.0, 1.03], power: 1.75, soft: 1.0 },
  // broad side lights: the corners, the side walls, and the thin lines down the lid
  { at: [-10, 1.0, 0], size: [11, 11], color: [0.94, 0.98, 1.06], power: 3.4, soft: 0.8 },
  { at: [10, 1.0, 0], size: [10, 11], color: [1.02, 1.0, 0.98], power: 2.8, soft: 0.8 },
  // cool rim from behind
  { at: [0, 4.6, -10], size: [18, 2.2], color: [0.76, 0.88, 1.12], power: 2.6, soft: 0.6 },
];
const ROOM = { ceiling: [0.06, 0.064, 0.074], floor: [0.026, 0.028, 0.034] };
const BLUR = 0.012;
const NEAR = 0.1, FAR = 60;

const boxMaterial = ({ color, power, soft }) => new ShaderMaterial({
  uniforms: { uColor: { value: new Color(...color).multiplyScalar(power) }, uSoft: { value: soft } },
  vertexShader: "varying vec2 vUv; void main() { vUv = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }",
  fragmentShader: `uniform vec3 uColor; uniform float uSoft; varying vec2 vUv;
    void main() {
      vec2 edge = smoothstep(vec2(0.0), vec2(uSoft * 0.5), 0.5 - abs(vUv - 0.5));
      gl_FragColor = vec4(uColor * edge.x * edge.y, 1.0);
    }`,
  side: 2, transparent: true, blending: 2, depthWrite: false,
});

const roomMaterial = () => new ShaderMaterial({
  uniforms: { uCeiling: { value: new Color(...ROOM.ceiling) }, uFloor: { value: new Color(...ROOM.floor) } },
  vertexShader: "varying float vUp; void main() { vUp = normalize(position).y; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }",
  fragmentShader: `uniform vec3 uCeiling, uFloor; varying float vUp;
    void main() { gl_FragColor = vec4(mix(uFloor, uCeiling, smoothstep(-0.15, 0.7, vUp)), 1.0); }`,
  side: BackSide, depthWrite: false,
});

export function buildStudio(renderer) {
  const scene = new Scene();
  scene.add(new Mesh(new SphereGeometry(30, 32, 16), roomMaterial()));
  SOFTBOXES.forEach((box) => {
    const panel = new Mesh(new PlaneGeometry(...box.size), boxMaterial(box));
    panel.position.set(...box.at);
    panel.lookAt(0, 0, 0);
    scene.add(panel);
  });
  const generator = new PMREMGenerator(renderer);
  const target = generator.fromScene(scene, BLUR, NEAR, FAR);
  generator.dispose();
  scene.traverse((o) => { o.geometry?.dispose(); o.material?.dispose(); });
  return target;
}
