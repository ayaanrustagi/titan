import { ShaderMaterial, Texture } from "three";
import { FINISH } from "./light.glsl.js";
import { SCREEN } from "./sizes.js";

const CENTER_Z = SCREEN.top - SCREEN.height / 2;

const VERTEX = /* glsl */ `
centroid varying vec3 vWorld, vTurn;
centroid varying vec2 vAt;
void main() {
  vec4 world = modelMatrix * vec4(position, 1.0);
  vWorld = world.xyz;
  vTurn = mat3(modelMatrix) * vec3(0.0, -1.0, 0.0);
  vAt = vec2(position.x, position.z - ${CENTER_Z.toFixed(4)});
  gl_Position = projectionMatrix * viewMatrix * world;
}`;

// The picture goes out untouched; only a whisper of the studio is laid over the glass.
const FRAGMENT = /* glsl */ `
#include <common>
${FINISH}
uniform sampler2D uPicture;
uniform float uHasPicture, uOpacity;
uniform mat3 uToStudio;
centroid varying vec3 vWorld, vTurn;
centroid varying vec2 vAt;
const vec2 HALF_SIZE = vec2(${(SCREEN.width / 2).toFixed(4)}, ${(SCREEN.height / 2).toFixed(4)});

// Distance to the display's outline; only the top corners are round, with a soft Apple-like curve.
float edge(vec2 p) {
  float r = p.y > 0.0 ? ${(SCREEN.corner * 1.2).toFixed(3)} : 0.0;
  vec2 q = abs(p) - HALF_SIZE + r;
  vec2 m = max(q, 0.0);
  return min(max(q.x, q.y), 0.0) + pow(pow(m.x, 2.5) + pow(m.y, 2.5), 0.4) - r;
}

void main() {
  float d = edge(vAt), smooth_ = max(fwidth(d), 1e-4);
  float inside = clamp(0.5 - d / smooth_, 0.0, 1.0) * uHasPicture;
  vec3 picture = texture2D(uPicture, vAt / (HALF_SIZE * 2.0) + 0.5, -0.6).rgb;
  vec3 n = normalize(vTurn), toEye = normalize(cameraPosition - vWorld), ray = uToStudio * reflect(-toEye, n);
  float grazing = pow(1.0 - clamp(dot(n, toEye), 0.0, 1.0), 5.0);
  float box = smoothstep(0.1, 0.95, ray.y + ray.x * 0.22) * smoothstep(-0.5, 0.5, ray.z + 0.4);
  vec3 sheen = vec3(0.86, 0.93, 1.0) * (0.0005 + box * 0.0028) * (1.0 + grazing * 18.0);
  gl_FragColor = vec4(picture * inside + sheen, uOpacity);
  #include <colorspace_fragment>
  gl_FragColor.rgb += dither(gl_FragCoord.xy) * (1.0 - inside);
}`;

export function glassMaterial(shared) {
  return new ShaderMaterial({
    vertexShader: VERTEX,
    fragmentShader: FRAGMENT,
    uniforms: { uOpacity: shared.uOpacity, uPicture: { value: new Texture() }, uHasPicture: { value: 0 }, uToStudio: shared.uToStudio },
    transparent: true,
    toneMapped: false,
  });
}
