// Paints a solved skeleton on a 2D canvas. Outlines are stroked first and covered by the fill, so joined parts share one contour.
import { GROUND, clamp, lerp, smooth } from './rig.js';

const TAU = Math.PI * 2;
const DEG = Math.PI / 180;

const trace = (path, pts) => pts.forEach((q, i) => (i ? path.lineTo(q.x, q.y) : path.moveTo(q.x, q.y)));

// Offsetting a bent curve makes the inner side loop back on itself. Cutting the loop leaves a clean fold.
function cutLoops(pts) {
  const out = pts.slice();
  for (let i = 0; i < out.length - 3; i++) {
    for (let j = out.length - 2; j > i + 1; j--) {
      const a = out[i], b = out[i + 1], c = out[j], d = out[j + 1];
      const den = (b.x - a.x) * (d.y - c.y) - (b.y - a.y) * (d.x - c.x);
      if (Math.abs(den) < 1e-6) continue;
      const t = ((c.x - a.x) * (d.y - c.y) - (c.y - a.y) * (d.x - c.x)) / den;
      const u = ((c.x - a.x) * (b.y - a.y) - (c.y - a.y) * (b.x - a.x)) / den;
      if (t < 0 || t > 1 || u < 0 || u > 1) continue;
      out.splice(i + 1, j - i, { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t });
      break;
    }
  }
  return out;
}

const offsetLine = (pts, u) => pts.map(q => ({ x: q.x + Math.cos(q.th) * q.half * u, y: q.y + Math.sin(q.th) * q.half * u }));

function edgeLine(sk, sign) {
  const { chin, yaw } = sk.pose;
  return sk.spine.pts.map(q => {
    // The tucked chin pushes a soft roll out on the side the face looks at.
    const roll = sign * yaw > 0 && chin > 0 ? chin * (4.2 * Math.exp(-(((q.s - 0.47) / 0.045) ** 2)) - 2.6 * Math.exp(-(((q.s - 0.555) / 0.03) ** 2))) : 0;
    const u = (q.half + roll) * sign;
    return { x: q.x + Math.cos(q.th) * u, y: q.y + Math.sin(q.th) * u };
  });
}

export function drawFigure(c, sk, theme) {
  const { pose: p, legs, arms } = sk;
  c.save();
  c.lineCap = c.lineJoin = 'round';
  drawShadow(c, sk, theme);
  const seated = p.seat > 0.5;
  const [backLeg, frontLeg] = p.yaw < 0 ? [legs.l, legs.r] : [legs.r, legs.l];
  drawLeg(c, sk, backLeg, false);
  if (!seated) drawLeg(c, sk, frontLeg, false);
  const order = p.yaw < 0 ? [arms.l, arms.r] : [arms.r, arms.l];
  for (const a of order) if (a.layer === 0 || a.layer === 2) drawArm(c, sk, a);
  drawBody(c, sk);
  if (seated) drawLeg(c, sk, frontLeg, true);
  for (const a of order) if (a.layer === 1) drawArm(c, sk, a);
  for (const a of order) if (a.layer === 2) drawHand(c, sk, a);
  c.restore();
}

// Hands that hold on to an edge in front of the body: seen from the back, fingers over the edge.
export function drawGrip(c, sk) {
  const { ch } = sk, C = ch.colors;
  for (const { layer, target } of [sk.arms.l, sk.arms.r]) {
    if (layer !== 3) continue;
    c.save();
    c.translate(target.x, target.y);
    c.scale(ch.hand, ch.hand);
    const hand = new Path2D();
    hand.roundRect(-8.5, -8.5, 17, 15, [7, 7, 5.5, 5.5]);
    c.strokeStyle = C.ink; c.lineWidth = ch.outline * 2; c.stroke(hand);
    c.fillStyle = C.glove; c.fill(hand);
    c.lineWidth = 1.8; c.lineCap = 'round';
    c.beginPath();
    for (const x of [-2.9, 2.9]) { c.moveTo(x, 0.6); c.lineTo(x, 5.4); }
    c.stroke();
    c.restore();
  }
}

function drawShadow(c, sk, theme) {
  const { l, r } = sk.legs, lift = sk.pose.jump * sk.ch.hop, k = 1 / (1 + lift / 26);
  const mid = lerp((l.foot.x + r.foot.x) / 2, sk.pose.x, 0.35);
  const half = (Math.abs(r.foot.x - l.foot.x) / 2 + sk.ch.radius * 0.95) * k;
  c.fillStyle = theme === 'dark' ? `rgba(0,0,0,${0.3 * k})` : `rgba(82,48,22,${0.16 * k})`;
  c.beginPath();
  c.ellipse(mid, GROUND + 2.5, half, 5 * k, 0, 0, TAU);
  c.fill();
}

/* ---------- limbs ---------- */

function limbPath(limb, bend) {
  const { root, mid, tip } = limb, path = new Path2D();
  const ax = root.x - mid.x, ay = root.y - mid.y, bx = tip.x - mid.x, by = tip.y - mid.y;
  const la = Math.hypot(ax, ay), lb = Math.hypot(bx, by);
  path.moveTo(root.x, root.y);
  if (la > 2 && lb > 2) {
    // A small fixed radius keeps the joint a joint. It shrinks when a bone points at the viewer.
    const half = Math.acos(clamp((ax * bx + ay * by) / (la * lb), -1, 1)) / 2;
    path.arcTo(mid.x, mid.y, tip.x, tip.y, Math.min(bend, Math.min(la, lb) * 0.7 * Math.tan(half)));
  } else path.lineTo(mid.x, mid.y);
  path.lineTo(tip.x, tip.y);
  return path;
}

// open: the root blends into the body instead of closing with an outline.
function drawLimb(c, sk, limb, width, bend, open) {
  const C = sk.ch.colors, path = limbPath(limb, bend), o = sk.ch.outline;
  c.strokeStyle = C.ink;
  c.lineWidth = width + o * 2;
  c.lineCap = open ? 'butt' : 'round';
  c.stroke(path);
  c.lineCap = 'round';
  if (open) {
    // Round the far end, and the two contour lines where they run out on the body.
    const dx = limb.mid.x - limb.root.x, dy = limb.mid.y - limb.root.y, d = Math.hypot(dx, dy) || 1, r = (width + o) / 2;
    c.fillStyle = C.ink;
    c.beginPath(); c.arc(limb.tip.x, limb.tip.y, width / 2 + o, 0, TAU); c.fill();
    for (const s of [-1, 1]) { c.beginPath(); c.arc(limb.root.x - (dy / d) * r * s, limb.root.y + (dx / d) * r * s, o / 2, 0, TAU); c.fill(); }
  }
  c.lineWidth = width;
  c.strokeStyle = C.shade;
  c.stroke(path);
  c.save();
  c.translate(-width * 0.13, -width * 0.12);
  c.lineWidth = width * 0.7;
  c.strokeStyle = C.body;
  c.stroke(path);
  c.restore();
  return path;
}

function drawLeg(c, sk, leg, open) {
  drawLimb(c, sk, leg, sk.ch.legWidth, 8, open);
  drawShoe(c, sk, leg);
}

function drawShoe(c, sk, leg) {
  const { ch } = sk, C = ch.colors, f = leg.foot, d = Math.abs(f.dir), sign = Math.sign(f.dir) || 1;
  const back = 7 + d * 0.8, front = 7 + d * 8, top = 10.5;
  c.save();
  c.translate(f.x + f.pivot, f.y);
  c.rotate(f.a);
  c.translate(-f.pivot, 0);
  c.scale(ch.shoe * sign, ch.shoe);
  const shoe = new Path2D();
  shoe.moveTo(-back, -1.5);
  shoe.bezierCurveTo(-back - 1, -7, -back + 1, -top, -2 * d - 1.5, -top);
  shoe.bezierCurveTo(3, -top - 0.4, 3.5 + d, -8.6, front - 5.5, -8);
  shoe.bezierCurveTo(front - 1, -7.2, front + 0.6, -4.5, front, -1.5);
  shoe.quadraticCurveTo(front, 0, front - 2, 0);
  shoe.lineTo(-back + 2, 0);
  shoe.quadraticCurveTo(-back, 0, -back, -1.5);
  shoe.closePath();
  c.strokeStyle = C.ink;
  c.lineWidth = ch.outline * 2;
  c.stroke(shoe);
  c.fillStyle = C.shoe;
  c.fill(shoe);
  if (!leg.near) {
    c.globalAlpha = smooth(0.05, 0.45, Math.abs(sk.pose.yaw));
    c.fillStyle = C.shoeShade;
    c.fill(shoe);
    c.globalAlpha = 1;
  }
  c.save();
  c.clip(shoe);
  c.fillStyle = C.sole;
  c.fillRect(-back - 2, -2.9, front + back + 4, 4);
  c.fillStyle = 'rgba(255,255,255,.28)';
  c.beginPath();
  c.ellipse(front - 6.5, -6, 3.4, 1.4, 0.25, 0, TAU);
  c.fill();
  c.restore();
  c.restore();
}

function drawArm(c, sk, arm) {
  const { ch } = sk, C = ch.colors;
  const path = drawLimb(c, sk, arm, ch.armWidth, 12, arm.layer === 1);
  if (arm.glow > 0.01) {
    const g = c.createLinearGradient(arm.mid.x, arm.mid.y, arm.tip.x, arm.tip.y);
    g.addColorStop(0, 'rgba(244,120,70,0)');
    g.addColorStop(0.7, `rgba(238,74,46,${0.85 * arm.glow})`);
    g.addColorStop(1, `rgba(238,74,46,${0.95 * arm.glow})`);
    c.strokeStyle = g;
    c.lineCap = 'butt';
    c.lineWidth = ch.armWidth;
    c.stroke(path);
    c.lineCap = 'round';
  }
  drawHand(c, sk, arm);
}

function drawHand(c, sk, arm) {
  const { ch } = sk, C = ch.colors, { angle, open, thumb, point } = arm.hand, o = ch.outline;
  c.save();
  c.translate(arm.tip.x, arm.tip.y);
  c.rotate(angle);
  c.scale(ch.hand, ch.hand);
  const L = 12.5 + 4.5 * open, W = 6 - 0.6 * open;
  const palm = new Path2D();
  palm.moveTo(-1.8, -4.7);
  palm.bezierCurveTo(1, -W - 0.4, L * 0.4, -W - 0.8, L * 0.66, -W + 0.2);
  palm.bezierCurveTo(L + 1.4, -W + 1.4, L + 1.4, W - 1.4, L * 0.66, W - 0.2);
  palm.bezierCurveTo(L * 0.4, W + 0.8, 1, W + 0.4, -1.8, 4.7);
  palm.closePath();
  const spread = lerp(0.35, 0.95, open), reach = 4.2 + 2.6 * open, ty = thumb * (W - 1.2);
  const digits = new Path2D();
  digits.moveTo(2.2, ty);
  digits.lineTo(2.2 + Math.cos(spread) * reach, ty + Math.sin(spread) * reach * thumb);
  if (point > 0.02) { digits.moveTo(L * 0.6, ty * 0.35); digits.lineTo(L * 0.6 + 9.5 * point, ty * 0.35); }
  c.strokeStyle = C.ink;
  c.lineWidth = 4.2 + o * 2;
  c.stroke(digits);
  c.lineWidth = o * 2;
  c.stroke(palm);
  c.fillStyle = c.strokeStyle = C.glove;
  c.lineWidth = 4.2;
  c.stroke(digits);
  c.fill(palm);
  // Cuff line and a soft shade under it.
  c.strokeStyle = C.gloveShade;
  c.lineWidth = 2;
  c.beginPath();
  c.moveTo(1.4, -4);
  c.quadraticCurveTo(2.6, 0, 1.4, 4);
  c.stroke();
  c.restore();
}

/* ---------- body ---------- */

function bodyShape(sk) {
  const { spine, ch, pose } = sk, base = spine.pts[0], top = spine.pts[spine.pts.length - 1];
  const l = cutLoops(edgeLine(sk, -1)), r = cutLoops(edgeLine(sk, 1));
  const drop = base.half * ch.rim, path = new Path2D();
  const foot = (u, v) => ({ x: base.x + Math.cos(base.th) * base.half * u - Math.sin(base.th) * drop * v, y: base.y + Math.sin(base.th) * base.half * u + Math.cos(base.th) * drop * v });
  path.moveTo(l[2].x, l[2].y);
  // Rounded lower rim: the near half of the end ellipse, softened at the corners.
  const a = foot(-1, 0.6), b = foot(-0.6, 1.1), d = foot(0.6, 1.1), e = foot(1, 0.6), m = foot(0, 1.1);
  path.bezierCurveTo(a.x, a.y, b.x, b.y, m.x, m.y);
  path.bezierCurveTo(d.x, d.y, e.x, e.y, r[2].x, r[2].y);
  for (const q of r.slice(3)) path.lineTo(q.x, q.y);
  if (ch.crown === 'tube') path.ellipse(top.x, top.y, top.half, top.half * (ch.rim + pose.tilt), top.th, 0, Math.PI, true);
  else {
    const cap = { x: top.x + Math.sin(top.th) * 3, y: top.y - Math.cos(top.th) * 3 };
    path.lineTo(cap.x + Math.cos(top.th) * top.half * 0.9, cap.y + Math.sin(top.th) * top.half * 0.9);
    path.lineTo(cap.x - Math.cos(top.th) * top.half * 0.9, cap.y - Math.sin(top.th) * top.half * 0.9);
  }
  for (const q of l.slice(2).reverse()) path.lineTo(q.x, q.y);
  path.closePath();
  return path;
}

function strandCrown(sk) {
  // Loose ends: each strand leaves the bundle where its groove ends and leans out a little further than its neighbour.
  const { spine, ch, pose } = sk, top = spine.pts[spine.pts.length - 1];
  const spec = [[-0.87, 9, -32], [-0.62, 15, -20], [-0.37, 12, -10], [-0.12, 19, -4], [0.13, 14, 5], [0.38, 19, 12], [0.62, 12, 22], [0.87, 9, 34]];
  return spec.map(([u, len, splay]) => {
    const a = top.th + splay * DEG, bend = a + (splay * 0.9 + pose.sway * 1.5) * DEG;
    const x = top.x + Math.cos(top.th) * top.half * u, y = top.y + Math.sin(top.th) * top.half * u;
    const inX = x - Math.sin(top.th) * 5, inY = y + Math.cos(top.th) * 5;
    const cx = x + Math.sin(a) * len * 0.55, cy = y - Math.cos(a) * len * 0.55;
    const path = new Path2D();
    path.moveTo(inX, inY);
    path.quadraticCurveTo(cx, cy, cx + Math.sin(bend) * len * 0.5, cy - Math.cos(bend) * len * 0.5);
    return path;
  });
}

function drawBody(c, sk) {
  const { spine, ch, pose: p } = sk, C = ch.colors, o = ch.outline;
  const path = bodyShape(sk), top = spine.pts[spine.pts.length - 1];
  const hair = ch.crown === 'strands' ? strandCrown(sk) : [], strand = 4.6;
  c.strokeStyle = C.ink;
  c.lineWidth = strand + o * 1.7;
  for (const h of hair) c.stroke(h);
  c.lineWidth = o * 2;
  c.stroke(path);
  c.fillStyle = C.body;
  c.fill(path);

  c.save();
  c.clip(path);
  const band = (a, b, color) => {
    const area = new Path2D(), base = spine.pts[0], low = { ...base, x: base.x - Math.sin(base.th) * base.half * 0.4, y: base.y + Math.cos(base.th) * base.half * 0.4 };
    const line = [low, ...spine.pts];
    trace(area, [...cutLoops(offsetLine(line, a)), ...cutLoops(offsetLine(line, b)).reverse()]);
    c.fillStyle = color;
    c.fill(area);
  };
  c.globalAlpha = 0.45;
  band(0.4, 1.3, C.shade);
  c.globalAlpha = 1;
  band(0.6, 1.3, C.shade);
  band(-0.88, -0.66, C.light);
  drawRibs(c, sk);
  drawGlow(c, sk, p.g1);
  drawGlow(c, sk, p.g2);
  c.restore();

  if (hair.length) {
    hair.forEach((h, i) => {
      c.strokeStyle = C.rib; c.lineWidth = strand + 1; c.stroke(h);
      c.strokeStyle = i > 5 ? C.shade : i % 3 === 0 ? C.light : C.body; c.lineWidth = strand - 0.6; c.stroke(h);
    });
  } else drawRim(c, sk, top);

  c.save();
  c.clip(path);
  drawFace(c, sk);
  c.restore();
  if (ch.crown === 'strands') drawTie(c, sk);
}

function drawRibs(c, sk) {
  const { spine, ch } = sk, C = ch.colors, gap = TAU / ch.ribs;
  const width = ch.crown === 'tube' ? 2.3 : 1.5;
  for (let i = 0; i < ch.ribs; i++) {
    const phi = -Math.PI + (i + 0.5) * gap;
    for (const [shift, color, w] of [[0, C.rib, width], [0.085, C.ribLight, width * 0.55]]) {
      let run = [], face = 0;
      const flush = () => {
        if (run.length > 2) {
          const line = new Path2D();
          trace(line, cutLoops(run));
          c.strokeStyle = color;
          c.lineWidth = w * (face / run.length);
          c.stroke(line);
        }
        run = []; face = 0;
      };
      for (const q of spine.pts) {
        const a = phi + shift + q.yaw, k = Math.cos(a);
        if (k < 0.16) { flush(); continue; }
        const u = q.half * Math.sin(a);
        // Follow the round lower rim at the very bottom.
        const down = q.s === 0 ? q.half * ch.rim * k : 0;
        run.push({ x: q.x + Math.cos(q.th) * u - Math.sin(q.th) * down, y: q.y + Math.sin(q.th) * u + Math.cos(q.th) * down });
        face += k;
      }
      flush();
    }
  }
}

function drawGlow(c, sk, [s, phi, r, strength]) {
  if (strength < 0.01) return;
  const q = sk.spine.surface(s, phi), g = c.createRadialGradient(q.x, q.y, 0, q.x, q.y, r);
  g.addColorStop(0, `rgba(238,74,46,${0.9 * strength})`);
  g.addColorStop(0.45, `rgba(240,92,54,${0.55 * strength})`);
  g.addColorStop(1, 'rgba(244,120,70,0)');
  c.fillStyle = g;
  c.fillRect(q.x - r, q.y - r, r * 2, r * 2);
}

function drawRim(c, sk, top) {
  const { ch, pose: p } = sk, C = ch.colors, k = ch.rim + p.tilt, R = top.half;
  c.save();
  c.translate(top.x, top.y);
  c.rotate(top.th);
  const ring = new Path2D();
  ring.ellipse(0, 0, R, R * k, 0, 0, TAU);
  c.fillStyle = C.rim;
  c.fill(ring);
  c.strokeStyle = C.rimEdge;
  c.lineWidth = 1.6;
  c.beginPath();
  c.ellipse(0, 0, R * 0.985, R * k * 0.985, 0, 0.05 * Math.PI, 0.95 * Math.PI);
  c.stroke();
  const hole = new Path2D();
  hole.ellipse(0, 0.2, R * 0.74, R * 0.74 * k, 0, 0, TAU);
  const deep = c.createLinearGradient(0, -R * k * 0.74, 0, R * k * 0.74);
  deep.addColorStop(0, C.holeTop);
  deep.addColorStop(0.75, C.holeDeep);
  c.fillStyle = deep;
  c.fill(hole);
  c.strokeStyle = C.ink;
  c.lineWidth = 2.2;
  c.stroke(hole);
  drawSprig(c, C, p.sway - (p.lean + p.b1 + p.b2 + p.b3) * 0.35);
  c.restore();
}

function drawSprig(c, C, sway) {
  const leaf = (x, y, angle, len, wide) => {
    c.save();
    c.translate(x, y);
    c.rotate((angle + sway) * DEG);
    const blade = new Path2D();
    blade.moveTo(0, 2);
    blade.bezierCurveTo(-wide, -len * 0.25, -wide * 0.8, -len * 0.8, 0, -len);
    blade.bezierCurveTo(wide * 0.8, -len * 0.8, wide, -len * 0.25, 0, 2);
    c.strokeStyle = C.ink; c.lineWidth = 4.4; c.stroke(blade);
    c.fillStyle = C.leaf; c.fill(blade);
    c.strokeStyle = C.leafDark; c.lineWidth = 1.5;
    c.beginPath(); c.moveTo(0, 0); c.quadraticCurveTo(0.8, -len * 0.4, 0, -len * 0.72); c.stroke();
    c.restore();
  };
  leaf(2, 2, 34, 14, 6.4);
  leaf(-1, 2.5, -20, 19, 8.4);
}

function drawTie(c, sk) {
  // Butcher's string around the bundle: it marks the neck, so bends read clearly.
  const { spine, ch } = sk, C = ch.colors, q = spine.at(0.45), R = q.half, a = 0.42 + q.yaw;
  c.save();
  c.translate(q.x, q.y);
  c.rotate(q.th);
  const band = new Path2D();
  band.moveTo(-R - 0.6, -2);
  band.quadraticCurveTo(0, 5.4, R + 0.6, -2);
  c.strokeStyle = C.ink; c.lineWidth = 4 + ch.outline * 1.8; c.lineCap = 'butt'; c.stroke(band);
  c.strokeStyle = C.tie; c.lineWidth = 4; c.stroke(band);
  c.lineCap = 'round';
  if (Math.cos(a) > 0.1) {
    c.translate(R * Math.sin(a), 1.6 * Math.cos(a) + 0.6);
    c.scale(Math.max(0.5, Math.cos(a)), 1);
    const bow = new Path2D();
    for (const s of [-1, 1]) {
      bow.moveTo(0, 0);
      bow.bezierCurveTo(s * 3, -6, s * 10, -6.5, s * 9.6, -1);
      bow.bezierCurveTo(s * 9.4, 3.6, s * 3, 3.4, 0, 0);
    }
    const tails = new Path2D();
    tails.moveTo(-0.6, 1); tails.quadraticCurveTo(-2.4, 5, -4.6, 8.6);
    tails.moveTo(0.6, 1); tails.quadraticCurveTo(3, 4.6, 4, 9.4);
    c.strokeStyle = C.ink; c.lineWidth = 2.6 + ch.outline * 1.7; c.stroke(tails);
    c.lineWidth = ch.outline * 1.8; c.stroke(bow);
    c.strokeStyle = C.tieShade; c.lineWidth = 2.6; c.stroke(tails);
    c.fillStyle = C.tie; c.fill(bow);
    c.fillStyle = C.tieShade;
    c.beginPath(); c.ellipse(0, -0.4, 2.3, 2.7, 0, 0, TAU); c.fill();
  }
  c.restore();
}

/* ---------- face ---------- */

function drawFace(c, sk) {
  const { spine, ch, pose: p } = sk, C = ch.colors;
  // Features ride on the tube: turning moves them around it and squeezes them near the edge.
  const feature = (phi, dy, paint) => {
    const f = spine.at(ch.faceAt - dy / spine.length), a = phi + f.yaw, k = Math.cos(a);
    if (k < 0.1) return;
    const u = f.half * 0.93 * Math.sin(a);
    c.save();
    c.translate(f.x + Math.cos(f.th) * u, f.y + Math.sin(f.th) * u);
    c.rotate(f.th);
    c.scale(Math.max(0.42, 0.3 + 0.7 * k), 1);
    paint(k);
    c.restore();
  };
  const cheek = smooth(4, 12, p.mouth[2]) * 1.2 + p.joy;
  for (const s of [-1, 1]) {
    feature(s * ch.cheekGap, 8.8 - cheek, () => {
      c.fillStyle = C.blush;
      c.globalAlpha = 0.62;
      c.beginPath(); c.ellipse(0, 0, 5.4, 3.7, 0, 0, TAU); c.fill();
    });
    feature(s * ch.eyeGap, 0, () => drawEye(c, p, ch, s));
    feature(s * ch.eyeGap, -ch.eyeH - 5.2 - p.brow[0], () => {
      c.rotate(s * p.brow[1] * DEG);
      c.strokeStyle = C.ink; c.lineWidth = 2.4;
      c.beginPath(); c.moveTo(-3.8, 0.9); c.quadraticCurveTo(0, -1.7, 3.8, 0.9); c.stroke();
    });
  }
  feature(0, 9.5, () => {
    c.scale(ch.mouthScale, ch.mouthScale);
    drawMouth(c, C, p.mouth);
    if (p.chin > 0.05) {
      c.globalAlpha = p.chin; c.strokeStyle = C.rimEdge ?? C.rib; c.lineWidth = 2;
      c.beginPath(); c.moveTo(-8, 7); c.quadraticCurveTo(0, 13, 8, 7); c.stroke();
    }
  });
}

function drawEye(c, p, ch, side) {
  const C = ch.colors, w = ch.eyeW, h = ch.eyeH, open = clamp(p.eye, 0, 1), joy = clamp(p.joy, 0, 1);
  // Two lids meet in a curve: down for a blink, up for a happy squint.
  const upper = lerp(lerp(h * 0.42, -h, open), -h * 0.62, joy), lower = lerp(lerp(h * 0.5, h, open), -h * 0.42, joy);
  const wide = lerp(w, w * 1.12, Math.max(1 - open, joy));
  c.translate(p.lx * 2.2, p.ly * 2.2);
  const eye = new Path2D();
  eye.moveTo(-wide, 0);
  eye.bezierCurveTo(-wide, upper * 1.33, wide, upper * 1.33, wide, 0);
  eye.bezierCurveTo(wide, lower * 1.33, -wide, lower * 1.33, -wide, 0);
  eye.closePath();
  c.fillStyle = c.strokeStyle = C.ink;
  c.lineWidth = lerp(0.8, 2.5, Math.max(1 - open, joy));
  c.fill(eye); c.stroke(eye);
  if (open > 0.45 && joy < 0.5) {
    c.save(); c.clip(eye);
    c.fillStyle = '#fff';
    c.beginPath(); c.arc(-1.4 + p.lx * 0.9, -h * 0.36 + p.ly * 0.8, w * 0.4, 0, TAU); c.fill();
    c.globalAlpha = 0.75;
    c.beginPath(); c.arc(1.7 + p.lx * 0.5, h * 0.42, w * 0.19, 0, TAU); c.fill();
    c.restore();
  }
}

function drawMouth(c, C, [w, upper, lower]) {
  c.strokeStyle = C.ink;
  c.lineWidth = 2.5;
  if (lower - upper < 1) {
    c.beginPath(); c.moveTo(-w, 0); c.bezierCurveTo(-w * 0.55, upper * 1.33, w * 0.55, upper * 1.33, w, 0); c.stroke();
    return;
  }
  const lips = new Path2D();
  lips.moveTo(-w, 0);
  lips.bezierCurveTo(-w * 0.7, upper * 1.33, w * 0.7, upper * 1.33, w, 0);
  lips.bezierCurveTo(w * 0.96, lower * 1.33, -w * 0.96, lower * 1.33, -w, 0);
  lips.closePath();
  c.fillStyle = C.mouth;
  c.fill(lips);
  c.save(); c.clip(lips);
  c.fillStyle = C.tongue;
  c.beginPath(); c.ellipse(0, lower + 0.6, w * 0.66, Math.max(1, (lower - upper) * 0.42), 0, 0, TAU); c.fill();
  c.restore();
  c.stroke(lips);
}
