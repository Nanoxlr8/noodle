// Checks the skeleton of every pose, clip and transition for both characters at 30 frames a second. Run: node --test "tests/**/*.test.mjs"
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { CHARACTERS } from '../../ui/mascot/characters.js';
import { VIEWS } from '../../ui/mascot/mascot.js';
import { CLIPS, GROUND_SPEED, POSES, POSE_NAMES, track } from '../../ui/mascot/poses.js';
import { GROUND, solve } from '../../ui/mascot/rig.js';

const FRAME = 1 / 30;
const exercises = JSON.parse(readFileSync(new URL('../../exercises.json', import.meta.url)));
const flatten = phases => phases.flatMap(p => (p.phases ? Array(p.reps).fill(flatten(p.phases)).flat() : [p]));

// Every phase of the shipped exercises, then every pose reached from idle and left again, then every clip on its own.
const ROUTES = [
  ...exercises.map(e => [e.id, flatten(e.phases)]),
  ...Object.keys(POSES).map(pose => [`idle to ${pose}`, [{ pose: 'idle', move: 0, hold: 0.4 }, { pose, move: 1.2, hold: 0.4 }, { pose: 'idle', move: 0.8, hold: 0.2 }]]),
  ['both wrists', ['wristRight', 'wristLeft', 'wristRight'].map(pose => ({ pose, move: 1.2, hold: 0.3 }))],
  ['both traps', ['trapRight', 'trapLeft', 'trapRight'].map(pose => ({ pose, move: 1.4, hold: 0.3 }))],
  ['both twists', ['twistStart', 'twistRight', 'twistLeft', 'twistStart'].map(pose => ({ pose, move: 1.4, hold: 0.3 }))],
  ...Object.keys(CLIPS).map(pose => [`${pose} clip`, [{ pose, move: 0, hold: 8 }]])
];

function* frames(phases) {
  let from = {}, previous = null, start = 0;
  for (const phase of phases) {
    const same = previous && previous.loops && previous.name === phase.pose, current = same ? previous : track(from, phase);
    if (!same) start = 0;
    // Holds are still pictures, so two seconds of each are enough.
    const length = phase.move + Math.min(phase.hold, 2);
    for (let t = 0; t <= length; t += FRAME) yield { t, phase, pose: current.sample(start + t).pose };
    start += length;
    from = current.sample(start).pose;
    previous = current;
  }
}

const numbers = (value, path, visit) => {
  if (typeof value === 'number') visit(value, path);
  else if (value && typeof value === 'object') for (const k in value) if (typeof value[k] !== 'function') numbers(value[k], `${path}.${k}`, visit);
};
const gap = (a, b) => Math.hypot(a.x - b.x, a.y - b.y, (a.z ?? 0) - (b.z ?? 0));

for (const [id, ch] of Object.entries(CHARACTERS)) {
  test(`${ch.name}: joints hold together in every movement`, () => {
    for (const [route, phases] of ROUTES) {
      for (const { t, phase, pose } of frames(phases)) {
        const sk = solve(pose, ch), where = `${id}, ${route}, ${phase.pose} at ${t.toFixed(2)} s`;
        numbers(sk, '', (v, path) => assert.ok(Number.isFinite(v), `${where}: ${path} is ${v}`));
        for (const [limbs, first, second] of [[sk.arms, ch.upperArm, ch.foreArm], [sk.legs, ch.thigh, ch.shin]]) {
          for (const limb of Object.values(limbs)) {
            const mid = limb.mid, root = { ...limb.root, z: 0 }, tip = { ...limb.tip, z: 0 };
            assert.ok(Math.abs(gap(root, mid) - first) < 0.5, `${where}: upper bone is ${gap(root, mid)}, not ${first}`);
            assert.ok(Math.abs(gap(mid, tip) - second) < 0.5, `${where}: lower bone is ${gap(mid, tip)}, not ${second}`);
            const inside = sk.spine.pts.some(q => Math.hypot(limb.root.x - q.x, limb.root.y - q.y) <= q.half + 1);
            assert.ok(inside, `${where}: a limb does not start on the body`);
          }
        }
      }
    }
  });

  test(`${ch.name}: feet never slide and hands stay where they hold on`, () => {
    for (const [route, phases] of ROUTES) {
      let anchors = {};
      for (const { t, phase, pose } of frames(phases)) {
        const sk = solve(pose, ch), where = `${id}, ${route}, ${phase.pose} at ${t.toFixed(2)} s`, now = {};
        const walking = phase.pose === 'walk', ground = walking ? pose.clock * GROUND_SPEED * ch.stance : 0;
        for (const side of ['l', 'r']) {
          const [, depth, lift] = pose[`${side}f`] ?? [0, 0, 0], foot = sk.legs[side].foot;
          // Not while hopping, while the first step joins the walk, or behind the ledge of the peek clip.
          if (lift < 0.01 && !(pose.jump > 0) && !(walking && t < phase.move) && !pose.props?.some(p => p.name === 'ledge') && pose.prop !== 'ledge') {
            now[`${side} foot`] = { x: foot.x + ground, y: foot.y };
            assert.ok(Math.abs(foot.y - GROUND - depth) < 0.5, `${where}: a standing foot hangs ${(GROUND + depth - foot.y).toFixed(2)} above the ground`);
          }
          const hand = pose[`${side}h`], arm = sk.arms[side], tip = arm.layer === 3 ? arm.target : arm.tip;
          const held = hand?.at === 'world' ? hand : hand?.mix && hand.a.at === 'world' && hand.b.at === 'world' && gap(hand.a, hand.b) < 0.01 ? hand.b : null;
          if (held) { now[`${side} hand`] = tip; assert.ok(gap(tip, held) < 0.5, `${where}: a hand let go of what it holds by ${gap(tip, held).toFixed(2)}`); }
        }
        const kept = {};
        for (const k in now) {
          kept[k] = anchors[k] ?? now[k];
          assert.ok(gap(now[k], kept[k]) < 0.5, `${where}: the ${k} slid ${gap(now[k], kept[k]).toFixed(2)}`);
        }
        anchors = kept;
      }
    }
  });

  test(`${ch.name}: nothing leaves the stage`, () => {
    const [x, y, w, h] = VIEWS.full;
    for (const [route, phases] of ROUTES) {
      for (const { t, phase, pose } of frames(phases)) {
        const sk = solve(pose, ch), where = `${id}, ${route}, ${phase.pose} at ${t.toFixed(2)} s`;
        for (const [name, { tip: wrist, hand }] of Object.entries({ left: sk.arms.l, right: sk.arms.r })) {
          const reach = wrist.x + Math.cos(hand.angle) * 19 * ch.hand;
          assert.ok(reach > x && reach < x + w, `${where}: the ${name} fingertips are off stage at ${reach.toFixed(1)}`);
        }
        const points = { 'left hand': sk.arms.l.tip, 'right hand': sk.arms.r.tip, 'left foot': sk.legs.l.foot, 'right foot': sk.legs.r.foot };
        // The leaves and the loose strands reach about 22 units past the end of the body.
        const top = sk.spine.pts.at(-1), tip = { x: top.x + Math.sin(top.th) * 22, y: top.y - Math.cos(top.th) * 22 };
        assert.ok(tip.x > x && tip.x < x + w && tip.y > y, `${where}: the top is off stage at ${tip.x.toFixed(1)}, ${tip.y.toFixed(1)}`);
        if (phase.pose === 'peek') continue;
        for (const [name, q] of Object.entries(points)) assert.ok(q.x > x + 8 && q.x < x + w - 8 && q.y > y + 8 && q.y < y + h, `${where}: the ${name} is off stage at ${q.x.toFixed(1)}, ${q.y.toFixed(1)}`);
      }
    }
  });
}

test('the same time always gives the same picture', () => {
  for (const pose of POSE_NAMES) assert.deepEqual(track({}, { pose, move: 1 }).sample(2.7), track({}, { pose, move: 1 }).sample(2.7));
});

test('a hold draws nothing except blinks', () => {
  for (const pose of Object.keys(POSES)) {
    const held = track({}, { pose, move: 1 });
    let t = 1.2, drawn = 0;
    while (t < 31.2) {
      const { rest } = held.sample(t);
      drawn++;
      t += Math.max(rest, FRAME);
    }
    assert.ok(drawn / 30 < 2, `${pose} draws ${(drawn / 30).toFixed(1)} frames per second`);
    if (POSES[pose].eye === 0) assert.equal(drawn, 1, `${pose} has closed eyes and should not draw at all`);
  }
});

test('reduced motion shows one still picture per phase', () => {
  for (const pose of POSE_NAMES) {
    const still = track({}, { pose, move: 1 }, true);
    assert.equal(still.sample(0).rest, Infinity);
    assert.deepEqual(still.sample(0), still.sample(9));
  }
});

test('an unknown pose is refused', () => assert.throws(() => track({}, { pose: 'fly' }), /Unknown pose "fly"/));

test('every pose of the shipped exercises exists', () => {
  for (const e of exercises) for (const p of flatten(e.phases)) assert.ok(POSE_NAMES.includes(p.pose), `${e.id} uses ${p.pose}`);
});
