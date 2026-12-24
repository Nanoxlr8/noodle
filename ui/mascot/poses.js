// Every pose, how one pose turns into the next, and the looping clips. Times are in seconds.
// Left and right are the viewer's: the mascot is your mirror, so "neckRight" tilts to your right.
import { REST, clamp, lerp, smooth } from './rig.js';
import { CONFETTI_TIME } from './props.js';

const TAU = Math.PI * 2;
const fromShoulder = (x, y, more) => ({ at: 'shoulder', x, y, ...more });
const inWorld = (x, y, more) => ({ at: 'world', x, y, ...more });
const onBody = (s, phi, more) => ({ at: 'body', s, phi, ...more });
const onHand = (x, y) => ({ at: 'hand', x, y });

const CALM = [4.8, 2.6, 2.6], SMILE = [6, 3.8, 3.8], GRIN = [7.6, 1.4, 10], OPEN = [6.4, 1.4, 7], BLOW = [2.7, -2.7, 2.7], EFFORT = [4.4, -0.8, -0.8];
const RELAXED = { eye: 0, mouth: CALM, brow: [1, 6] };

const SIDES = [['lh', 'rh'], ['le', 're'], ['lw', 'rw'], ['lAim', 'rAim'], ['lo', 'ro'], ['lt', 'rt'], ['lz', 'rz'], ['ls', 'rs'], ['lp', 'rp'], ['lg', 'rg'], ['lq', 'rq'], ['lf', 'rf'], ['ld', 'rd'], ['la', 'ra'], ['lk', 'rk']];
const NEGATE = new Set(['lean', 'b1', 'b2', 'b3', 'hx', 'yaw', 'twist', 'lx', 'sway']);

function mirrorHand(h) {
  if (h.at === 'world') return { ...h, x: 200 - h.x };
  if (h.at === 'body') return { ...h, phi: -h.phi, x: -(h.x ?? 0) };
  return { ...h, x: -h.x };
}

// The same pose seen in a mirror, for exercises done on both sides.
function mirror(pose) {
  const out = {};
  const swap = Object.fromEntries([...SIDES, ...SIDES.map(([l, r]) => [r, l])]);
  for (const [k, v] of Object.entries(pose)) {
    const key = swap[k] ?? k;
    if (k === 'x' || k === 'footX') out[k] = 200 - v;
    else if (k === 'lh' || k === 'rh') out[key] = mirrorHand(v);
    else if (k === 'lf' || k === 'rf') out[key] = [-v[0], v[1], v[2]];
    else if (k === 'lAim' || k === 'rAim') out[key] = [180 - v[0], v[1]];
    else if (k === 'ld' || k === 'rd' || k === 'lp' || k === 'rp') out[key] = -v;
    else if (k === 'g1' || k === 'g2') out[k] = [v[0], -v[1], v[2], v[3]];
    else out[key] = NEGATE.has(k) ? -v : v;
  }
  return out;
}

/* ---------- poses ---------- */

const STAND = { mouth: SMILE };

const neckR = {
  lean: -1.5, b1: -3, b2: 38, b3: 3, ...RELAXED,
  lh: fromShoulder(-8, 51), rh: fromShoulder(12, 43), ls: -2.5, rs: 1,
  g1: [0.44, -1.15, 21, 1], g2: [0.6, -1.25, 16, 0.7]
};

// Three-quarter view turned to the right, standing.
const TURNED = { yaw: 0.55, lf: [-9, 2, 0], rf: [9, -2, 0], ld: 0.95, rd: 0.95, lk: -0.9, rk: 0.9, lh: fromShoulder(-6, 43), rh: fromShoulder(7, 45), le: 0.7, re: -0.5, lt: -1, rz: 0 };
const PROFILE = { ...TURNED, yaw: 0.74, x: 90 };

// One finger on the chin guides the head straight back.
const chinOut = {
  ...PROFILE, hx: 0.42, b1: 3, b2: 7, b3: -4, len: 0.985, mouth: CALM, lx: 0.4,
  rh: onBody(0.56, 0.5, { x: 23, y: 4 }), re: -0.95, rAim: [184, 1], ro: 0, rq: 1, rt: 1
};
const chinIn = {
  ...chinOut, prop: 'arrow', hx: -0.3, b1: -2, b2: 1, b3: 1, len: 1.03, chin: 1, mouth: EFFORT, brow: [1.6, -4],
  g1: [0.46, -2.05, 20, 1]
};

const DOOR_L = 47, DOOR_R = 153;
const doorReady = {
  prop: 'door', mouth: SMILE, lh: inWorld(DOOR_L, 80), rh: inWorld(DOOR_R, 80), le: -1, re: -1, lo: 0.9, ro: 0.9, lt: -1, rt: -1,
  lf: [-12, 0, 0], rf: [12, 0, 0]
};
const doorLean = {
  ...doorReady, dy: 5, wid: 1.03, len: 0.97, persp: 0.13, tilt: 0.09, ...RELAXED,
  lf: [-13, -3, 0], rf: [12, 5, 0],
  g1: [0.3, -0.66, 20, 1], g2: [0.3, 0.66, 20, 1]
};

const SEATED = {
  prop: 'chair', x: 96, seat: 1, yaw: 0.5, lf: [23, 3, 0], rf: [35, -2, 0], ld: 0.95, rd: 0.95, lk: -1, rk: 1, mouth: SMILE,
  lh: fromShoulder(18, 38), rh: fromShoulder(12, 34), le: 0.7, re: -0.7, lt: -1, rz: 0
};
const seatTall = {
  ...SEATED, yaw: 0.42, lh: onBody(0.73, -2.63, { over: true }), rh: onBody(0.73, 1.79, { over: true }), le: -1, re: -1, lz: 0, rz: 0, mouth: CALM
};
const seatArch = {
  ...seatTall, lh: onBody(0.8, -2.63, { over: true }), rh: onBody(0.63, 1.79, { over: true }), b1: -20, b2: -24, b3: -2, len: 1.02, eye: 0, mouth: BLOW, brow: [2, 6], tilt: -0.03,
  g1: [0.4, 0.55, 24, 1]
};

const lookFar = {
  ...TURNED, prop: 'window', x: 70, yaw: 0.5, lean: 1.5, b1: 2, len: 1.015, lx: 0.8, ly: -0.35, mouth: SMILE, brow: [2.4, 4],
  rh: onBody(0.86, 0.7, { x: 10, y: 1 }), re: -0.95, rAim: [200, 1], ro: 0.8, rt: -1, rz: 1
};

const wristR = {
  ...PROFILE, prop: 'arrow', x: 76, footX: 79, yaw: 0.8, lean: -2, mouth: CALM, brow: [0.8, 4], eye: 0.92, lx: 0.5, ly: 0.35,
  lp: 0.75, lh: fromShoulder(45, 0), le: 0, lAim: [-100, 1], lo: 1, lt: 1, lg: 1,
  rh: onHand(17, -12), re: -1, rz: 2, rAim: [190, 1], ro: 0, rt: 1
};

const trapL = {
  lean: 1.5, b1: 2, b2: -34, b3: -4, ...RELAXED,
  lh: onBody(0.94, -0.42, { over: true }), le: -1, lo: 0.8, lt: -1, lw: 14, ls: 1,
  rh: fromShoulder(7, 52), rs: -3,
  g1: [0.44, 1.15, 21, 1], g2: [0.6, 1.25, 16, 0.7]
};

const twistStart = { ...SEATED, x: 100, yaw: 0.3, lh: fromShoulder(20, 36), rh: fromShoulder(10, 32) };
const twistLeft = {
  ...SEATED, x: 100, yaw: 0.5, twist: -1.05, b2: -4, mouth: CALM, eye: 0.95, lx: -0.6,
  lh: inWorld(64, 109), le: -0.9, lt: 1, lo: 0.3, lz: 0, lw: -20,
  rh: inWorld(129, 141), re: 0.4, rz: 1, rt: 1,
  g1: [0.3, 0.9, 20, 0.9], g2: [0.42, 0.3, 16, 0.5]
};

const cheer = {
  mouth: GRIN, joy: 1, brow: [3, 4], len: 1.03, wid: 0.99, prop: 'confetti',
  lh: fromShoulder(-25, -44), rh: fromShoulder(25, -44), le: -0.7, re: -0.7, lo: 1, ro: 1, lt: -1, rt: -1
};
const doze = {
  prop: 'sleep', lean: -2, b1: 3, b2: 13, b3: 6, len: 0.965, wid: 1.02, dy: 1.5, eye: 0, mouth: [2.6, 0.4, 3.8], brow: [-1, 8],
  lh: fromShoulder(-4, 47), rh: fromShoulder(6, 47), ls: -4, rs: -4, le: 0.5, re: 0.5
};
const LEDGE = 128;
const peekUp = {
  prop: 'ledge', dy: 26, mouth: SMILE, brow: [2, 3],
  lh: inWorld(63, LEDGE), rh: inWorld(137, LEDGE), le: -1, re: -1, lz: 3, rz: 3, lo: 0.2, ro: 0.2
};
const waveUp = {
  mouth: GRIN, brow: [2, 3], x: 97, footX: 100, lean: -2, b2: 5, rh: fromShoulder(17, -35), re: -1, ro: 1, rt: -1, rw: -4, lh: fromShoulder(-13, 47)
};

export const POSES = {
  neckRight: neckR, neckLeft: mirror(neckR),
  tuckStart: chinOut, tuckIn: chinIn,
  doorStart: doorReady, doorLean,
  seatStart: seatTall, seatArch,
  lookFar,
  wristRight: wristR, wristLeft: mirror(wristR),
  trapLeft: trapL, trapRight: mirror(trapL),
  twistStart, twistLeft, twistRight: mirror(twistLeft)
};

/* ---------- moving between poses ---------- */

// Anticipate, move, settle: a small dip back, a 4% overshoot, then stillness. Contacts use the plain ease.
const DIP = 0.035;
function travel(u) {
  if (u <= 0) return 0;
  if (u >= 1) return 1;
  if (u < 0.17) return -DIP * smooth(0, 0.17, u);
  if (u < 0.74) return lerp(-DIP, 1 + DIP, smooth(0.17, 0.74, u));
  return lerp(1 + DIP, 1, smooth(0.74, 1, u));
}

// Eyes lead, the body follows, the head and arms arrive last.
const WINDOW = {
  lx: [0, 0.4], ly: [0, 0.4], eye: [0.05, 0.4], joy: [0, 0.5], brow: [0, 0.5], mouth: [0.1, 0.6],
  b2: [0.06, 0.97], b3: [0.08, 1], hx: [0.04, 0.96], yaw: [0.02, 0.9], twist: [0.06, 1], chin: [0.45, 0.95],
  lh: [0.05, 0.96], rh: [0.05, 0.96], le: [0.05, 0.9], re: [0.05, 0.9], lw: [0.2, 1], rw: [0.2, 1], lAim: [0.2, 1], rAim: [0.2, 1], lo: [0.2, 0.9], ro: [0.2, 0.9], lq: [0.2, 0.7], rq: [0.2, 0.7],
  la: [0.08, 0.52], ra: [0.46, 0.9], lg: [0.55, 1], rg: [0.55, 1]
};
const SPRINGY = new Set(['x', 'dy', 'lean', 'b1', 'b2', 'b3', 'hx', 'yaw', 'twist', 'len', 'wid', 'persp', 'tilt', 'lw', 'rw']);

function mixValue(a, b, t) {
  return Array.isArray(a) ? a.map((v, i) => lerp(v, b[i], t)) : lerp(a, b, t);
}

function mixGlow(a, b, u) {
  // Warmth that moves elsewhere cools down first and comes up at the new place. It never slides across the body.
  if (a[3] > 0 && b[3] > 0 && Math.abs(a[1] - b[1]) < 0.5 && Math.abs(a[0] - b[0]) < 0.15) return mixValue(a, b, smooth(0, 1, u));
  const out = a[3] * (1 - smooth(0, 0.35, u));
  return out > 0 ? [a[0], a[1], a[2], out] : [b[0], b[1], b[2], b[3] * smooth(0.55, 1, u)];
}

const turnOf = pose => clamp((pose.yaw ?? 0) / 0.42, -1, 1);

export function propsOf(pose) {
  return pose.props ?? (pose.prop ? [{ name: pose.prop, show: 1, x: pose.x ?? REST.x, turn: turnOf(pose), clock: pose.clock ?? 0 }] : []);
}

// A swivel chair turns with its sitter. Everything else belongs to the side it is on and fades when the side changes.
const sameProp = (p, q) => p.name === q.name && (p.name === 'chair' || Math.sign(p.turn) === Math.sign(q.turn));

function mixProps(a, b, u, now) {
  const from = propsOf(a), to = propsOf(b);
  // The chair waits until its sitter is up.
  const leaving = from.filter(p => !to.some(q => sameProp(p, q))).map(p => ({ ...p, show: p.show * (1 - (p.name === 'chair' ? smooth(0.45, 0.85, u) : smooth(0, 0.4, u))) }));
  const arriving = to.map(q => {
    const before = from.find(p => sameProp(p, q));
    return before ? { ...q, show: lerp(before.show, q.show, smooth(0, 0.4, u)), x: now.x, turn: turnOf(now) } : { ...q, show: q.show * (q.name === 'arrow' ? smooth(0.4, 0.75, u) : smooth(0.05, 0.45, u)) };
  });
  return [...leaving, ...arriving].filter(p => p.show > 0.001);
}

// The pose at fraction u of the way from a to b.
export function between(a, b, u) {
  if (u >= 1) return b;
  const out = {}, seated = [a.seat ?? 0, b.seat ?? 0], sitting = seated[1] > seated[0], rising = seated[1] < seated[0];
  for (const key in REST) {
    const [start, end] = (rising && key === 'seat' ? [0.34, 1] : WINDOW[key]) ?? [0, 0.92], t = clamp((u - start) / (end - start), 0, 1);
    const from = a[key] ?? REST[key], to = b[key] ?? REST[key];
    if (key === 'lf' || key === 'rf') continue;
    if (key === 'lh' || key === 'rh') out[key] = { mix: true, a: from, b: to, t: smooth(0, 1, t) };
    else if (key === 'lAim' || key === 'rAim') out[key] = mixValue(from[1] ? from : [to[0], 0], to[1] ? to : [from[0], 0], smooth(0, 1, t));
    else if (key === 'g1' || key === 'g2') out[key] = mixGlow(from, to, u);
    else out[key] = mixValue(from, to, SPRINGY.has(key) ? travel(t) : smooth(0, 1, t));
  }
  // The knees give a little while the weight travels sideways.
  if (!sitting && !rising && !seated[0]) out.dy += Math.min(5, Math.abs((b.x ?? REST.x) - (a.x ?? REST.x)) * 0.11) * Math.sin(Math.PI * clamp(u, 0, 1));
  // Feet step, they never slide. Sitting down, the body goes first. Getting up, the feet go first.
  const [left, right] = sitting ? [[0.34, 0.78], [0.5, 0.94]] : rising ? [[0.02, 0.36], [0.18, 0.5]] : seated[0] ? [[0.06, 0.5], [0.2, 0.7]] : [[0.08, 0.52], [0.46, 0.9]];
  for (const [key, [start, end]] of [['lf', left], ['rf', right]]) {
    const t = smooth(start, end, u), from = a[key] ?? REST[key], to = b[key] ?? REST[key];
    const rootA = from[3] ?? a.footX ?? a.x ?? REST.x, rootB = to[3] ?? b.footX ?? b.x ?? REST.x;
    const far = Math.hypot(rootA + from[0] - rootB - to[0], from[1] - to[1]);
    out[key] = [lerp(from[0], to[0], t), lerp(from[1], to[1], t), lerp(from[2], to[2], t) + Math.sin(Math.PI * t) * Math.min(7, far * 0.8), lerp(rootA, rootB, t)];
  }
  out.props = mixProps(a, b, u, out);
  return out;
}

/* ---------- clips ---------- */

const pulse = x => (1 - Math.cos(TAU * x)) / 2;

const STEP = { cycle: 1.04, stride: 17, planted: 0.56 };
// How fast the ground passes under the walker, in design units per second before the character's stance factor.
export const GROUND_SPEED = (2 * STEP.stride) / (STEP.planted * STEP.cycle);
const ROLL = 2.4;

function walkFoot(phase) {
  // On the ground the foot travels back at the speed of the ground, heel first, then it swings through.
  const q = ((phase % 1) + 1) % 1, { stride, planted } = STEP;
  if (q < planted) {
    const k = q / planted;
    return { at: lerp(stride, -stride, k), lift: 0, pitch: k < 0.18 ? 20 * (1 - k / 0.18) : -34 * smooth(0.72, 1, k) };
  }
  const k = (q - planted) / (1 - planted);
  return { at: lerp(-stride, stride, smooth(0, 1, k)), lift: 9 * Math.sin(Math.PI * k) ** 1.2, pitch: lerp(-34, 20, smooth(0.1, 0.95, k)) };
}

function walk(t) {
  const c = t / STEP.cycle, near = walkFoot(c), far = walkFoot(c + 0.5);
  const swing = Math.cos(TAU * c), turn = Math.sin(TAU * c), bob = pulse(2 * c - 0.02);
  return {
    ...TURNED, prop: 'path', x: 98, yaw: 0.5 - 0.05 * swing, twist: 0.16 * swing, lean: 3.5, b2: -1.5 + 1.2 * turn, sway: 7 * turn,
    dy: 4.2 - 5 * bob, len: 0.99 + 0.02 * bob, wid: 1.005 - 0.01 * bob, mouth: OPEN, brow: [1.5, 3],
    lf: [near.at + 2, 2, near.lift], la: near.pitch, rf: [far.at + 2, -2, far.lift], ra: far.pitch,
    lh: fromShoulder(3 - 25 * swing, 34 - 7 * Math.abs(swing)), rh: fromShoulder(3 + 25 * swing, 34 - 7 * Math.abs(swing)),
    le: 0.85, re: -0.85, lo: 0.1, ro: 0.1
  };
}

function roll(t, way) {
  // The shoulders circle up, back and down, and the body rides along: tall at the top, settled at the bottom.
  const a = (TAU * t) / ROLL, up = (1 - Math.cos(a)) / 2, back = Math.sin(a) * way;
  return {
    prop: way > 0 ? 'arcsBack' : 'arcsForward', mouth: CALM, eye: 1 - smooth(0.35, 0.75, up), brow: [2.2 * up, 5 * up],
    ls: 11 * up - 2, rs: 11 * up - 2, lp: -0.3 * back, rp: 0.3 * back, len: 0.985 + 0.03 * up, wid: 1.012 - 0.03 * up + 0.012 * back, dy: 1.4 - 2.2 * up, tilt: 0.05 * back,
    lh: fromShoulder(-11 - 3 * back, 45 - 3 * up), rh: fromShoulder(11 + 3 * back, 45 - 3 * up),
    g1: [0.4, -0.95, 16, 0.55 + 0.35 * up], g2: [0.4, 0.95, 16, 0.55 + 0.35 * up]
  };
}

function wave(t) {
  // Wave three times, lower the arm, stand still for a while, repeat.
  const q = t % 7;
  if (q >= 3.4) return STAND;
  const up = smooth(0, 0.5, q) * (1 - smooth(2.7, 3.4, q));
  const k = pulse((q - 0.45) / 0.74) * smooth(0.35, 0.6, q) * (1 - smooth(2.5, 2.8, q));
  // The elbow stays put and the forearm swings around it.
  const swing = (-20 + 34 * k) * (Math.PI / 180);
  const raised = { ...waveUp, rh: fromShoulder(26.5 + 28 * Math.sin(swing), -9 - 28 * Math.cos(swing)), rw: -8 + 20 * k, b2: 5 - 7 * k };
  return between(STAND, raised, up);
}

function celebrate(t) {
  // Two hops under falling confetti, then a proud, still finish.
  const live = t < 1.9 ? 1 : 0, hop = t % 0.95, air = Math.sin(Math.PI * clamp((hop - 0.18) / 0.55, 0, 1)) * live;
  const crouch = live * (smooth(0, 0.16, hop) * (1 - smooth(0.18, 0.3, hop)) + 0.8 * smooth(0.7, 0.78, hop) * (1 - smooth(0.8, 0.95, hop)));
  return {
    ...cheer, jump: 15 * air, dy: 7 * crouch, len: 1.03 + 0.03 * air - 0.09 * crouch, wid: 0.99 + 0.06 * crouch - 0.02 * air,
    lh: fromShoulder(-25 - 3 * air, -44 + 18 * crouch), rh: fromShoulder(25 + 3 * air, -44 + 18 * crouch),
    lk: 0.2 + 0.8 * crouch, rk: 0.2 + 0.8 * crouch, la: -24 * air, ra: -24 * air
  };
}

function peek(t) {
  // Pop up behind the edge, look left, look right, settle.
  const up = travel(clamp(t / 0.7, 0, 1)), left = smooth(1.1, 1.4, t) - smooth(2.1, 2.5, t), right = smooth(2.1, 2.5, t) - smooth(3.3, 3.7, t);
  return { ...peekUp, dy: lerp(92, peekUp.dy, up), lx: right - left, yaw: 0.22 * (right - left), b2: 5 * (right - left) };
}

// Breathing is so slow that 15 pictures a second look the same as 30.
const SLOW = 1 / 15;

// at: the pose at a time. key: the frame that explains the clip on its own, for reduced motion.
// quiet: seconds until the next picture is needed (left out when the clip needs every frame).
export const CLIPS = {
  idle: { at: t => { const k = pulse(t / 3.8); return { ...STAND, len: 1 + 0.014 * k, wid: 1 - 0.007 * k, ls: 1.1 * k, rs: 1.1 * k }; }, key: 0, quiet: () => SLOW },
  wave: { at: wave, key: 0.82, quiet: t => (t % 7 >= 3.5 ? 7 - (t % 7) : 0) },
  walk: { at: walk, key: 0.06 },
  rollBack: { at: t => roll(t, 1), key: 0.9 },
  rollForward: { at: t => roll(t, -1), key: 0.9 },
  celebrate: { at: celebrate, key: 1.4, quiet: t => (t > CONFETTI_TIME ? Infinity : 0) },
  sleepy: { at: t => { const k = pulse(t / 4.6); return { ...doze, len: 0.955 + 0.02 * k, b2: 14 - 2.5 * k, wid: 1.02 - 0.008 * k }; }, key: 2.3, quiet: () => SLOW },
  peek: { at: peek, key: 0.9, quiet: t => (t > 3.8 ? Infinity : 0) }
};

export const POSE_NAMES = [...Object.keys(CLIPS), ...Object.keys(POSES)];

/* ---------- tracks ---------- */

// Blinks come every 4 to 7 seconds, from a fixed sequence so that the same time always gives the same picture.
const BLINK = 0.2;
const blinkStarts = [2.6];
function blinkAt(t) {
  for (let i = blinkStarts.length; blinkStarts[i - 1] <= t; i++) {
    const noise = Math.sin(i * 127.1) * 43758.5453;
    blinkStarts.push(blinkStarts[i - 1] + 4 + 3 * (noise - Math.floor(noise)));
  }
  const next = blinkStarts.findIndex(b => b + BLINK > t), k = t - blinkStarts[next];
  return { shut: k < 0 ? 0 : k < 0.07 ? k / 0.07 : k < 0.1 ? 1 : 1 - (k - 0.1) / (BLINK - 0.1), wait: Math.max(0, -k) };
}

// Where the top of the body is heading, used to let the leaves and loose strands trail behind.
const crown = p => (p.x ?? 100) + (p.hx ?? 0) * 29 + ((p.lean ?? 0) + (p.b1 ?? 0) + (p.b2 ?? 0) + (p.b3 ?? 0)) * 1.1;
const DRAG = 0.11;

/**
 * One phase as a function of time.
 * sample(t) gives the pose at t seconds and `rest`, the number of seconds until the picture changes again (0 while moving).
 */
export function track(from, { pose: name, move = 0.6 }, still = false) {
  const clip = CLIPS[name], fixed = POSES[name];
  if (!clip && !fixed) throw new Error(`Unknown pose "${name}"`);
  const target = t => (clip ? { ...clip.at(t), clock: t } : fixed);
  if (still) { const pose = target(clip?.key ?? 0); return { name, loops: Boolean(clip), sample: () => ({ pose, rest: Infinity }) }; }
  const raw = t => (move > 0 && t < move ? between(from, target(Math.max(0, t)), t / move) : target(t));
  return {
    name,
    loops: Boolean(clip),
    sample(t) {
      const rest = t < move + DRAG ? 0 : clip ? (clip.quiet?.(t) ?? 0) : Infinity;
      const pose = { ...raw(t) };
      if (rest === 0) pose.sway = clamp((pose.sway ?? 0) + (crown(raw(Math.max(0, t - DRAG))) - crown(pose)) * 0.9, -24, 24);
      const open = pose.eye ?? 1;
      if (open < 0.4 || pose.joy > 0.4) return { pose, rest };
      const blink = blinkAt(t);
      pose.eye = open * (1 - blink.shut);
      return { pose, rest: Math.min(rest, blink.wait) };
    }
  };
}
