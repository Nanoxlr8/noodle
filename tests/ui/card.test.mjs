// The break card in Chromium against the pretend host. Time is driven by the test, so a whole break takes a moment.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test, { after, before } from 'node:test';
import { openPage } from '../server.mjs';

const exercises = JSON.parse(readFileSync(new URL('../../exercises.json', import.meta.url))).map(e => e.id);
let app, page;

before(async () => {
  app = await openPage();
  page = app.page;
  await page.clock.install();
  await page.addInitScript(() => {
    window.chimes = 0;
    window.paints = 0;
    const { createOscillator } = AudioContext.prototype, { clearRect } = CanvasRenderingContext2D.prototype;
    AudioContext.prototype.createOscillator = function () { window.chimes++; return createOscillator.call(this); };
    CanvasRenderingContext2D.prototype.clearRect = function (...box) { window.paints++; return clearRect.apply(this, box); };
  });
});
after(async () => {
  await app.close();
  assert.deepEqual(app.errors, []);
});

async function open(query, height = 216) {
  await page.setViewportSize({ width: 408, height });
  await page.goto(`${app.origin}card.html?mock&${query}`);
  await page.waitForFunction(() => document.documentElement.dataset.state);
  await page.clock.runFor(500);
}
const text = id => page.locator(`#${id}`).textContent();
const state = () => page.evaluate(() => document.documentElement.dataset.state);
const intents = () => page.evaluate(() => window.mock.calls.filter(([c, a]) => c === 'card_intent' && a.intent.type !== 'engage').map(([, a]) => a.intent));
const wait = ms => page.clock.runFor(ms);
// Two tones make one note.
const notes = async () => { const n = await page.evaluate(() => window.chimes); await page.evaluate(() => { window.chimes = 0; }); return n / 2; };

test('the stage has the colours of the mascot sheets', async () => {
  for (const theme of ['light', 'dark']) {
    await open(`state=done&theme=${theme}`);
    const [css, js] = await page.evaluate(async theme => {
      const { STAGE } = await import('./mascot/characters.js'), style = getComputedStyle(document.documentElement);
      return [Object.keys(STAGE[theme]).map(area => style.getPropertyValue(`--stage-${area}`)), Object.values(STAGE[theme])];
    }, theme);
    assert.deepEqual(css, js);
  }
});

test('a break from the question to the end', async () => {
  await open('state=nudge&only=neck_side', 104);
  assert.equal(await text('ask'), 'Time to unwind?');
  await wait(3000);
  assert.equal(await state(), 'nudge', 'nothing starts by itself');
  await page.getByRole('button', { name: 'Start', exact: true }).click();
  assert.equal(await text('cue'), 'Sit tall');
  await page.setViewportSize({ width: 408, height: 216 });
  await wait(100);
  assert.equal(await page.locator('#cue').getAttribute('class'), '', 'the text grows with the window');
  await wait(3800);
  assert.equal(await text('cue'), 'Hold, right side');
  assert.equal(await text('left'), '20', 'the countdown waits until the pose is reached');
  await wait(1600 + 5000);
  assert.equal(await text('left'), '15');
  assert.equal(await notes(), 0);
  await wait(15100);
  assert.deepEqual([await text('cue'), await notes()], ['Hold, left side', 1]);
  await wait(21700);
  assert.deepEqual([await state(), await text('praise'), await notes()], ['done', 'Nice work!', 3]);
});

test('repetitions are counted', async () => {
  await open('state=running&only=thoracic,eyes&at=4300');
  assert.deepEqual([await text('cue'), await text('left')], ['Arch back, exhale', '1/10']);
  await wait(4400);
  assert.equal(await text('left'), '2/10');
});

test('a double click skips one exercise', async () => {
  await open('state=running');
  await page.getByRole('button', { name: 'Skip this exercise' }).dblclick();
  assert.match(await text('place'), /^2 of 5/);
  await wait(500);
  await page.getByRole('button', { name: 'Previous exercise' }).click();
  assert.match(await text('place'), /^1 of 5/);
  const sent = await intents();
  assert.deepEqual(sent.map(i => i.type), ['next', 'next', 'previous']);
  assert.equal(sent[1].stepId, sent[2].stepId, 'every click names the exercise that was on screen');
  assert.equal(await page.locator('#routine .done').count(), 0);
});

test('a pause stands still and carries on where it was', async () => {
  await open('state=running&only=neck_side&at=10000');
  const left = await text('left');
  await page.getByRole('button', { name: 'Pause', exact: true }).click();
  await wait(300);
  await page.evaluate(() => { window.paints = 0; });
  await wait(60000);
  assert.deepEqual([await text('cue'), await text('left'), await page.evaluate(() => window.paints)], ['Paused', left, 0]);
  await page.getByRole('button', { name: 'Resume' }).click();
  await wait(100);
  assert.equal(await text('cue'), 'Hold, right side');
  assert.ok(Math.abs(Number(await text('left')) - Number(left)) <= 1);
});

test('snooze offers other times, and the instructions open inside the card', async () => {
  await open('state=nudge', 104);
  await page.getByRole('button', { name: 'Other snooze times' }).click();
  await page.getByRole('button', { name: '30 min' }).click();
  assert.deepEqual((await intents()).map(i => [i.type, i.minutes]), [['snooze', 30]]);
  await open('state=running');
  await page.getByRole('button', { name: 'How to do it' }).click();
  assert.equal(await page.locator('#how-to li:visible').count(), 4);
  await wait(500);
  await page.getByRole('button', { name: 'Skip this exercise' }).click();
  assert.equal(await page.locator('#how-to').isVisible(), false, 'the next exercise starts with its own text');
});

test('a hold costs almost nothing to draw', async () => {
  await open('state=running&only=neck_side&at=7000');
  await page.evaluate(() => { window.paints = 0; });
  await wait(10000);
  const paints = await page.evaluate(() => window.paints);
  assert.ok(paints < 20, `${paints} pictures in 10 s`);
});

test('reduced motion shows still pictures', async () => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await open('state=running&only=walk');
  await page.evaluate(() => { window.paints = 0; });
  await wait(5000);
  assert.deepEqual(await page.evaluate(() => [window.paints, document.getAnimations().length]), [0, 0]);
  await page.emulateMedia({ reducedMotion: 'no-preference' });
});

// What is cut off, sticks out, or lies on top of the controls.
const misplaced = () => {
  const box = element => element.getBoundingClientRect(), found = [];
  const shown = [...document.querySelectorAll('main h1, main p, main li, main button, #badges span, #left')].filter(e => e.checkVisibility() && e.textContent + e.ariaLabel);
  for (const element of shown) {
    const { left, right, top, bottom } = box(element), name = element.id || element.textContent;
    if (left < 0 || top < 0 || right > innerWidth + 0.5 || bottom > innerHeight) found.push(`${name} leaves the card`);
    if (element.scrollWidth > element.clientWidth + 1 || element.scrollHeight > element.clientHeight + 4) found.push(`${name} is cut off`);
  }
  const controls = document.querySelector('#controls'), help = document.querySelector('#help'), list = document.querySelector('#how-to');
  if (help.checkVisibility() && box(help).bottom > box(controls).top + 1) found.push('help lies on the controls');
  if (list.checkVisibility() && list.scrollHeight > list.clientHeight) found.push('the instructions need scrolling');
  return found;
};

for (const lang of ['en', 'ar']) {
  test(`nothing is cut off (${lang})`, async () => {
    for (const id of exercises) {
      await open(`state=running&lang=${lang}&only=${id}&at=5000`);
      assert.deepEqual(await page.evaluate(misplaced), [], id);
      await page.locator('#how').click();
      assert.deepEqual(await page.evaluate(misplaced), [], `${id}, instructions`);
    }
    const title = 'Neck and shoulder release with a slow turnaway';
    await open(`state=running&lang=${lang}&only=eyes&title=${title}&cue=Lean in and breathe slowly, right side`);
    assert.deepEqual(await page.evaluate(misplaced), [], 'long title');
    for (const [query, height] of [['state=paused', 216], ['state=paused&by=away', 216], ['state=done&today=12&streak=128', 216], ['state=nudge&screen=240', 104], ['state=nudge&only=walk&screen=0', 104]]) {
      await open(`lang=${lang}&${query}`, height);
      assert.deepEqual(await page.evaluate(misplaced), [], query);
    }
  });
}
