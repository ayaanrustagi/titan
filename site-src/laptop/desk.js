import { CustomBlending, Mesh, OneFactor, OneMinusSrcAlphaFactor, PlaneGeometry, ShaderMaterial } from "three";
import { BASE, BODY } from "./sizes.js";
import { FINISH, SCREEN_LIGHT } from "./light.glsl.js";

const SIZE = { width: 1500, depth: 1300 };
const MIDDLE_Z = (BASE.rear + BASE.front) / 2;

const VERTEX = /* glsl */ `
varying vec3 vWorld, vUp;
varying vec2 vAt;
void main() {
  vec4 world = modelMatrix * vec4(position, 1.0);
  vWorld = world.xyz;
  vUp = mat3(modelMatrix) * vec3(0.0, 1.0, 0.0);
  vAt = position.xz;
  gl_Position = projectionMatrix * viewMatrix * world;
}`;

// Light is added and shade is taken away in one premultiplied layer, both reaching nothing
// long before the plane ends, so the page behind shows no edge.
const FRAGMENT = /* glsl */ `
${SCREEN_LIGHT}
${FINISH}
uniform float uOpacity, uExposure;
uniform mat4 modelMatrix;
varying vec3 vWorld, vUp;
varying vec2 vAt;
const float PAGE_LEVEL = 9.0, UNDER = 0.9;
const vec2 HALF_BODY = vec2(${(BODY.width / 2).toFixed(2)}, ${(BODY.depth / 2).toFixed(2)});

float fromBody(vec2 p) {
  vec2 q = abs(p) - HALF_BODY + 14.0;
  return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - 14.0;
}

// How freely a mirrored ray from the desk passes over the base on its way to the display.
float clearOfBody(vec2 p, vec3 ray) {
  vec2 way = ray.xz + vec2(1e-5), a = (-HALF_BODY - p) / way, b = (HALF_BODY - p) / way;
  vec2 low = min(a, b), high = max(a, b);
  float enter = max(max(low.x, low.y), 0.0), crossing = min(high.x, high.y) - enter;
  return mix(1.0, smoothstep(2.0, 26.0, ray.y * enter), smoothstep(-10.0, 70.0, crossing));
}

void main() {
  vec2 p = vAt;
  float d = fromBody(p), out_ = max(d, 0.0);
  float reach = 1.0 - smoothstep(0.0, 1.0, length(p / vec2(620.0, 520.0)));
  float contact = exp(-out_ / 2.6), hollow = exp(-out_ / 15.0), wide = exp(-out_ / 52.0);
  float shade = 1.0 - (1.0 - 0.75 * contact) * (1.0 - 0.6 * hollow) * (1.0 - 0.35 * wide);

  vec3 n = normalize(vUp), toEye = normalize(cameraPosition - vWorld), ray = reflect(-toEye, n);
  float fresnel = 0.035 + 0.5 * pow(1.0 - clamp(dot(n, toEye), 0.0, 1.0), 5.0);
  float clear = clearOfBody(p, normalize(ray * mat3(modelMatrix)));
  vec3 land = landing(vWorld, ray);
  vec3 screen = uGlow * (0.011 * bathed(vWorld, n) + fresnel * 0.34 * clear * seen(land, 0.42, vec2(1.0)));
  vec3 studio = vec3(0.0052, 0.0056, 0.0064) * exp(-out_ / 120.0);
  vec3 light = (screen + studio) * uExposure * (1.0 - shade) * reach;

  // The page is only nine steps above black, so both layers need dither to hide their rings. It
  // stays just under half a step: where there is no light or shade the page is left untouched.
  float alpha = shade * reach, speck = dither(gl_FragCoord.yx + 17.0) * 255.0 / PAGE_LEVEL * UNDER;
  alpha = clamp(alpha + speck, 0.0, 1.0) * uOpacity;
  gl_FragColor = vec4(light, 1.0);
  #include <colorspace_fragment>
  gl_FragColor.rgb = max(gl_FragColor.rgb + dither(gl_FragCoord.xy) * UNDER, 0.0) * uOpacity;
  gl_FragColor.a = alpha;
}`;

export function deskMesh(shared) {
  const geometry = new PlaneGeometry(SIZE.width, SIZE.depth).rotateX(-Math.PI / 2);
  const material = new ShaderMaterial({
    vertexShader: VERTEX,
    fragmentShader: FRAGMENT,
    uniforms: { ...shared },
    transparent: true,
    toneMapped: false,
    depthWrite: false,
    blending: CustomBlending,
    blendSrc: OneFactor,
    blendDst: OneMinusSrcAlphaFactor,
    blendSrcAlpha: OneFactor,
    blendDstAlpha: OneMinusSrcAlphaFactor,
  });
  const mesh = new Mesh(geometry, material);
  mesh.position.z = MIDDLE_Z;
  return mesh;
}
