// Checks the player in a real browser: how often it draws, and that it stops when it should. Run: node --test "tests/**/*.test.mjs"
import assert from 'node:assert/strict';
import { after, before, test } from 'node:test';
import { openPage } from '../server.mjs';

let view;
before(async () => {
  view = await openPage({ viewport: { width: 300, height: 300 }, deviceScaleFactor: 2 });
  await view.page.evaluate(async () => {
    Object.assign(window, await import('/mascot/mascot.js'));
    // Every picture starts with one clearRect.
    window.drawn = 0;
    const clear = CanvasRenderingContext2D.prototype.clearRect;
    CanvasRenderingContext2D.prototype.clearRect = function (...box) { window.drawn++; return clear.apply(this, box); };
    window.wait = ms => new Promise(done => setTimeout(done, ms));
    window.count = async ms => { const before = window.drawn; await window.wait(ms); return window.drawn - before; };
    window.pixels = () => canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height).data;
    // How much of the picture differs, from 0 to 1.
    window.changed = (a, b) => { let n = 0; for (let i = 0; i < a.length; i += 4) if ([0, 1, 2, 3].some(k => Math.abs(a[i + k] - b[i + k]) > 40)) n++; return n / (a.length / 4); };
    window.make = options => {
      window.mascot?.destroy();
      document.body.innerHTML = '<canvas style="width:152px;height:196px;display:block"></canvas>';
      window.canvas = document.querySelector('canvas');
      window.mascot = window.createMascot(window.canvas, options);
      return window.mascot;
    };
  });
});
after(() => view.close());
const run = (fn, arg) => view.page.evaluate(fn, arg);

test('moves at 30 frames a second at most', async () => {
  const frames = await run(async () => { make().play('walk'); await wait(200); return count(1000); });
  assert.ok(frames >= 15 && frames <= 31, `${frames} frames`);
});

test('draws nothing during a hold', async () => {
  const frames = await run(async () => { make().play({ pose: 'neckRight', move: 0.3, hold: 20, cue: { en: 'Hold' } }); await wait(700); return count(2500); });
  assert.equal(frames, 0);
});

test('blinks during a hold with open eyes, and no more than that', async () => {
  const frames = await run(async () => { make().play({ pose: 'doorStart', move: 0.3 }); await wait(700); return count(3000); });
  assert.ok(frames > 0 && frames < 10, `${frames} frames in 3 seconds`);
});

test('draws nothing while paused and goes on from the same place', async () => {
  const { paused, resumed } = await run(async () => {
    const mascot = make(); mascot.play('walk'); await wait(300); mascot.pause(); await wait(50);
    const paused = await count(400), before = canvas.toDataURL();
    mascot.pause(); const same = canvas.toDataURL() === before;
    mascot.resume(); return { paused: same ? paused : -1, resumed: await count(400) };
  });
  assert.equal(paused, 0);
  assert.ok(resumed > 4);
});

test('setTime gives the same picture every time and holds it', async () => {
  const [first, again, other, frames] = await run(async () => {
    const shot = ms => { mascot.setTime(ms); return canvas.toDataURL(); };
    make().play('walk'); const first = shot(730), other = shot(900), again = shot(730);
    return [first, again, other, await count(300)];
  });
  assert.equal(first, again);
  assert.notEqual(first, other);
  assert.equal(frames, 0);
});

test('a new phase starts from the picture on screen, even in the middle of a move', async () => {
  const jump = await run(() => {
    make().play({ pose: 'trapLeft', move: 1 });
    mascot.setTime(480); const before = pixels();
    mascot.play({ pose: 'twistRight', move: 1.2 }); mascot.setTime(0);
    return changed(before, pixels());
  });
  assert.ok(jump < 0.004, `${(jump * 100).toFixed(2)}% of the picture jumped`);
});

test('a loop that is asked for again carries on', async () => {
  const [carried, restarted] = await run(async () => {
    make().play({ pose: 'rollBack', move: 0 }); await wait(900);
    mascot.pause(); const before = pixels();
    mascot.play({ pose: 'rollBack', move: 0 }); mascot.pause(); const carried = changed(before, pixels());
    mascot.setTime(0); return [carried, changed(before, pixels())];
  });
  assert.ok(carried < 0.02 && restarted > 0.05, `carried on ${carried}, restarted ${restarted}`);
});

test('reduced motion shows one still picture', async () => {
  const frames = await run(async () => { make({ reducedMotion: true }).play('walk'); await wait(50); return count(500); });
  assert.equal(frames, 0);
});

test('follows its size and the options, and lets go when destroyed', async () => {
  const result = await run(async () => {
    make({ character: 'sammy' }); await wait(50); const size = [canvas.width, canvas.height], light = canvas.toDataURL();
    canvas.style.width = '100px'; await wait(100); const smaller = canvas.width;
    canvas.style.width = '152px'; mascot.set({ theme: 'dark', character: 'toni' }); await wait(100); const other = canvas.toDataURL() !== light;
    mascot.destroy(); return { size, smaller, other, frames: await count(300), left: canvas.width };
  });
  assert.deepEqual(result, { size: [304, 392], smaller: 200, other: true, frames: 0, left: 0 });
});

test('no errors in the page', () => assert.deepEqual(view.errors, []));
