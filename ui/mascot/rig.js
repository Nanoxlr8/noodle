// The mascot rig. A pose is a flat set of numbers; solve() turns it into a skeleton and draw.js paints it.
// Every part is derived from the spine curve or from a two-bone solve, so a hand cannot leave its arm or a leg its hip.

export const GROUND = 180;
export const SEAT = 152;

const TAU = Math.PI * 2;
const DEG = Math.PI / 180;
const STEPS = 32;

export const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
export const lerp = (a, b, t) => a + (b - a) * t;
export const smooth = (a, b, x) => { const t = clamp((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); };

// Neutral standing pose. Poses only list what differs from it.
export const REST = {
  // Body: position, crouch, sitting amount, spine bends in degrees, head slide, turn and twist in radians, squash.
  x: 100, dy: 0, seat: 0, jump: 0, lean: 0, b1: 0, b2: 0, b3: 0, hx: 0, yaw: 0, twist: 0,
  len: 1, wid: 1, persp: 0, tilt: 0, sway: 0,
  // Face: lids, gaze, brows [height, angle], mouth [half width, upper lip, lower lip].
  eye: 1, joy: 0, lx: 0, ly: 0, brow: [0, 0], mouth: [6, 3.6, 3.6], chin: 0,
  // Arms: hand target, elbow swivel, wrist angle from the forearm, wrist angle in the picture [degrees, weight],
  // openness, thumb side, layer, shrug, shoulder swing, forearm glow, pointing finger.
  // Layers: 0 behind the body, 1 in front of it, 2 behind it with the hand on top of everything, 3 only a hand gripping the scenery.
  lh: { at: 'shoulder', x: -10, y: 45 }, rh: { at: 'shoulder', x: 10, y: 45 },
  le: 0.5, re: 0.5, lw: 0, rw: 0, lAim: [0, 0], rAim: [0, 0], lo: 0.35, ro: 0.35, lt: 1, rt: 1, lz: 1, rz: 1,
  ls: 0, rs: 0, lp: 0, rp: 0, lg: 0, rg: 0, lq: 0, rq: 0,
  // Legs: foot [offset, depth, lift, centre (the body unless given)], toe direction, foot pitch, knee swivel.
  lf: [-13, 0, 0], rf: [13, 0, 0], ld: -0.45, rd: 0.45, la: 0, ra: 0, lk: 0.2, rk: 0.2,
  // Muscle glow: two spots [spine position, angle around the body, radius, strength].
  g1: [0.45, 0, 20, 0], g2: [0.45, 0, 20, 0]
};

/* ---------- solving ---------- */

// Two-bone solve. swivel runs from -1 to 1: at the ends the joint bends flat in the picture, at 0 it points at the viewer.
function solveLimb(root, target, l1, l2, swivel) {
  let dx = target.x - root.x, dy = target.y - root.y;
  let d = Math.hypot(dx, dy) || 0.001;
  const reach = Math.min(1, ((l1 + l2) * 0.999) / d);
  dx *= reach; dy *= reach; d *= reach;
  const along = (l1 * l1 - l2 * l2 + d * d) / (2 * d);
  const height = Math.sqrt(Math.max(0, l1 * l1 - along * along));
  const ux = dx / d, uy = dy / d, k = clamp(swivel, -1, 1);
  return {
    root,
    mid: { x: root.x + ux * along - uy * height * k, y: root.y + uy * along + ux * height * k, z: height * Math.sqrt(1 - k * k) },
    tip: { x: root.x + dx, y: root.y + dy }
  };
}

function solveSpine(p, ch) {
  const length = ch.length * p.len, step = length / STEPS;
  const pts = [];
  let x = p.x;
  let y = lerp(GROUND - ch.stand + p.dy, SEAT - ch.radius * ch.rim, p.seat) - p.jump * ch.hop;
  for (let i = 0; i <= STEPS; i++) {
    const s = i / STEPS;
    const th = (p.lean + ch.flex * (p.b1 * smooth(0.04, 0.36, s) + p.b2 * smooth(0.3, 0.52, s) + p.b3 * smooth(0.54, 0.78, s))) * DEG;
    const slide = p.hx * ch.radius * smooth(0.34, 0.52, s);
    pts.push({
      x: x + Math.cos(th) * slide, y: y + Math.sin(th) * slide, th, s,
      yaw: p.yaw + p.twist * smooth(0.1, 0.62, s),
      half: ch.radius * p.wid * (1 + ch.taper * (0.5 - s)) * (1 + p.persp * s)
    });
    x += Math.sin(th) * step;
    y -= Math.cos(th) * step;
  }
  const at = s => {
    const f = clamp(s, 0, 1) * STEPS, i = Math.min(STEPS - 1, Math.floor(f)), t = f - i, a = pts[i], b = pts[i + 1];
    const o = {};
    for (const k in a) o[k] = lerp(a[k], b[k], t);
    return o;
  };
  // A point on the tube: s along it, phi around it (0 = front, positive = screen right).
  const surface = (s, phi, out = 1) => {
    const f = at(s), a = phi + f.yaw, u = f.half * out * Math.sin(a);
    return { x: f.x + Math.cos(f.th) * u, y: f.y + Math.sin(f.th) * u };
  };
  return { pts, at, surface, length };
}

function footFrame(p, ch, spec, dir, pitch) {
  const x = (spec[3] ?? p.footX ?? p.x) + spec[0] * ch.stance, y = GROUND + spec[1] - spec[2] - p.jump * ch.hop;
  const d = Math.sign(dir) || 1, a = -pitch * d * DEG, size = ch.shoe;
  // Pitch turns around the heel when the toe is up and around the ball of the foot when the heel is up.
  const pivot = (pitch > 0 ? -7 : 8) * d * Math.abs(dir) * size;
  const rot = (lx, ly) => ({ x: x + pivot + (lx - pivot) * Math.cos(a) - ly * Math.sin(a), y: y + (lx - pivot) * Math.sin(a) + ly * Math.cos(a) });
  return { x, y, dir, a, pivot, ankle: rot(-1.5 * dir * size, -9 * size) };
}

// Where a hand wants to be. `partner` is the other hand's target, for a hand that holds the other one.
function handPoint(spec, partner, side, body) {
  const root = body.shoulders[side];
  if (spec.mix) {
    const a = handPoint(spec.a, partner?.a, side, body), b = handPoint(spec.b, partner?.b, side, body);
    if (spec.t <= 0) return a;
    if (spec.t >= 1) return b;
    // Swing around the shoulder instead of cutting straight through the body.
    const polar = q => ({ r: Math.hypot(q.x - root.x, q.y - root.y), th: Math.atan2(side * (q.x - root.x), q.y - root.y) });
    const A = polar(a), B = polar(b);
    // Hands that end above or behind the head travel round the outside.
    if (spec.a.over || spec.b.over) for (const q of [A, B]) if (q.th < -1.8) q.th += TAU;
    // Arms fold on a long swing and open again on arrival.
    const fold = 1 - 0.54 * Math.sin(Math.PI * spec.t) * smooth(0.6, 2.4, Math.abs(B.th - A.th));
    const r = lerp(A.r, B.r, spec.t) * fold, th = lerp(A.th, B.th, spec.t);
    return { x: root.x + side * Math.sin(th) * r, y: root.y + Math.cos(th) * r };
  }
  if (spec.at === 'world') return { x: spec.x, y: spec.y };
  if (spec.at === 'body') { const q = body.spine.surface(spec.s, spec.phi); return { x: q.x + (spec.x ?? 0), y: q.y + (spec.y ?? 0) }; }
  if (spec.at === 'hand') {
    const other = body.shoulders[-side], q = handPoint(partner, null, -side, body);
    const reach = Math.min(1, body.reach / Math.hypot(q.x - other.x, q.y - other.y));
    return { x: other.x + (q.x - other.x) * reach + spec.x, y: other.y + (q.y - other.y) * reach + spec.y };
  }
  return { x: root.x + spec.x, y: root.y + spec.y };
}

export function solve(pose, ch) {
  const p = { ...REST, ...pose };
  const spine = solveSpine(p, ch);

  const shoulder = side => {
    const k = side < 0 ? 'l' : 'r', s = ch.shoulder + p[k + 's'] / spine.length;
    const phi = side * Math.asin(ch.shoulderU) + p[k + 'p'];
    // A shoulder that turns to the far side sinks into the body, so it never pokes out behind the contour.
    return spine.surface(s, phi, 1 - 0.24 * (1 - smooth(0.15, 0.48, Math.cos(phi + spine.at(s).yaw))));
  };
  const body = { spine, shoulders: { [-1]: shoulder(-1), 1: shoulder(1) }, reach: ch.upperArm + ch.foreArm };

  const arm = side => {
    const k = side < 0 ? 'l' : 'r', root = body.shoulders[side];
    const target = handPoint(p[k + 'h'], p[side < 0 ? 'rh' : 'lh'], side, body);
    // Swivel is positive when the elbow points away from the body.
    const limb = solveLimb(root, target, ch.upperArm, ch.foreArm, -side * p[k + 'e']);
    const fx = limb.tip.x - limb.mid.x, fy = limb.tip.y - limb.mid.y;
    const angle = (Math.hypot(fx, fy) > 3 ? Math.atan2(fy, fx) : Math.atan2(limb.tip.y - root.y, limb.tip.x - root.x)) + side * p[k + 'w'] * DEG;
    const [aim, weight] = p[k + 'Aim'], off = aim * DEG - angle, turn = Math.atan2(Math.sin(off), Math.cos(off)) * weight;
    return { ...limb, target, layer: Math.round(p[k + 'z']), glow: p[k + 'g'], hand: { angle: angle + turn, open: p[k + 'o'], point: p[k + 'q'], thumb: side * p[k + 't'] } };
  };
  const arms = { l: arm(-1), r: arm(1) };

  const leg = side => {
    const k = side < 0 ? 'l' : 'r', f = spine.at(0.03);
    const u = ch.radius * p.wid * (side * ch.hipU * Math.cos(clamp(p.yaw * 1.6, -1.4, 1.4)) + p.seat * 0.42 * Math.sin(clamp(p.yaw * 2.4, -1.57, 1.57)));
    const root = { x: f.x + Math.cos(f.th) * u, y: f.y + Math.sin(f.th) * u };
    const foot = footFrame(p, ch, p[k + 'f'], p[k + 'd'], p[k + 'a']);
    const limb = solveLimb(root, foot.ankle, ch.thigh, ch.shin, -side * p[k + 'k']);
    // The shoe always sits on the end of the leg, even if a step asks for more than the leg can give.
    foot.x += limb.tip.x - foot.ankle.x;
    foot.y += limb.tip.y - foot.ankle.y;
    return { ...limb, foot, near: side * p.yaw < 0 };
  };
  const legs = { l: leg(-1), r: leg(1) };
  return { pose: p, ch, spine, arms, legs };
}
