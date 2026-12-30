// The one canvas behind the page. One unit is one CSS pixel at the depth where the display and the face are.
import * as THREE from "three";

const FOV = 28, DISPLAY_MM = 289.6, STEPS = [2, 1.5, 1.25, 1];
/// Where his eyes sit from the middle of the display's top edge, as parts of its width.
const EYES = { x: -0.084, y: 0.0185, width: 0.03 };
const turn = Math.PI / 180;

export function createStage(canvas) {
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, powerPreference: "high-performance" });
  renderer.autoClear = false;
  const camera = new THREE.PerspectiveCamera(FOV, 1, 10, 20000);
  const desk = new THREE.Scene(), front = new THREE.Scene(), spot = new THREE.Vector3(), notch = { x: 0, y: 0, width: 0, z: 0 };
  const view = { width: 0, height: 0, dpr: 1 };
  let step = 0, slow = 0, quick = 0, pace = 1000 / 30, idleAt = 0, isIdle = true;

  // Before there is anything to draw, this is the pace of the browser itself. Safari halves it while a Mac saves power,
  // and fewer pixels would not change that.
  requestAnimationFrame(function idle(ms) {
    if (idleAt) pace = Math.min(pace, ms - idleAt);
    idleAt = ms;
    if (isIdle) requestAnimationFrame(idle);
  });

  function resize(width, height) {
    Object.assign(view, { width, height, dpr: Math.min(devicePixelRatio, STEPS[step]) });
    renderer.setPixelRatio(view.dpr);
    renderer.setSize(width, height, false);
    camera.aspect = width / height;
    camera.position.z = height / 2 / Math.tan((FOV / 2) * turn);
    camera.far = camera.position.z * 4;
    camera.updateProjectionMatrix();
  }

  /// Fewer pixels when a device cannot keep up. Never more again, because going back and forth can be seen.
  function watch(ms) {
    isIdle = false;
    if (ms > 100) return;
    slow = ms > Math.max(21, pace * 1.26) ? slow + 1 : Math.max(0, slow - 0.5);
    quick = ms < 40 ? quick + 1 : quick;
    if (slow > 24 && quick > 60 && step < STEPS.length - 1) { step += 1; slow = 0; resize(view.width, view.height); }
  }

  /// Puts the middle of the display's top edge at a place on the screen.
  function placeLaptop(laptop, pose) {
    const { object } = laptop, scale = pose.width / DISPLAY_MM;
    laptop.setLid(pose.lid);
    object.scale.setScalar(scale);
    object.rotation.set(18 * turn, pose.swing, 0);
    object.position.set(0, 0, 0);
    object.updateMatrixWorld(true);
    laptop.screenPoint(0.5, 0, spot);
    object.position.set(pose.x - view.width / 2 - spot.x, view.height / 2 - pose.y - spot.y, -spot.z);
    object.updateMatrixWorld(true);
  }

  /// Where a point of the display is seen on the screen, in CSS pixels.
  function findNotch(laptop, eyes, width) {
    laptop.screenPoint(eyes.u, eyes.v, spot).project(camera);
    notch.x = (spot.x * 0.5 + 0.5) * view.width;
    notch.y = (0.5 - spot.y * 0.5) * view.height;
    notch.width = eyes.width * width;
    return notch;
  }

  /// About the same place while the MacBook is still loading.
  function guessNotch({ x, y, width }) {
    return Object.assign(notch, { x: x + EYES.x * width, y: y + EYES.y * width, width: EYES.width * width });
  }

  function placeFace(face, pose, head) {
    const { object } = face, squash = head.dent;
    object.scale.set(pose.h * (1 + squash * 0.05), pose.h * (1 - squash * 0.07), pose.h);
    object.position.set(pose.x - view.width / 2, view.height / 2 - pose.y - squash * pose.h * 0.035, 0);
    face.turn.yaw = head.yaw + head.leanYaw;
    face.turn.pitch = head.pitch + head.leanPitch;
    face.turn.roll = head.leanRoll;
  }

  /// Nothing but the room is drawn below `floor`.
  function draw(room, hasLaptop, floor) {
    renderer.clear();
    renderer.render(room.scene, camera);
    if (floor < view.height) {
      renderer.setScissor(0, view.height - floor, view.width, Math.max(0, floor));
      renderer.setScissorTest(true);
    }
    if (hasLaptop) renderer.render(desk, camera);
    renderer.clearDepth();
    renderer.render(front, camera);
    renderer.setScissorTest(false);
  }

  return { renderer, camera, desk, front, view, resize, watch, placeLaptop, findNotch, guessNotch, placeFace, draw };
}
