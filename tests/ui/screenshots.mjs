// Makes the pictures of the README in docs/images from the real pages. Needs ffmpeg for the moving one.
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { openPage } from '../server.mjs';

const images = fileURLToPath(new URL('../../docs/images/', import.meta.url));
const work = mkdtempSync(join(tmpdir(), 'noodle-'));
mkdirSync(images, { recursive: true });

const { page, origin, errors, close } = await openPage({ deviceScaleFactor: 2 });

async function shot(url, [width, height], prepare) {
  await page.setViewportSize({ width, height });
  await page.goto(origin + url);
  await page.waitForTimeout(400);
  await prepare?.();
  await page.waitForTimeout(850);
  return { width, height, data: (await page.screenshot()).toString('base64') };
}

async function sheet(name, columns, background, shots, scale = 1) {
  await page.goto('about:blank');
  await page.setContent(`<body style="margin:0"><main style="display:grid;grid-template-columns:repeat(${columns},max-content);gap:20px;padding:26px;width:max-content;align-items:start;background:${background}">${
    shots.map(s => `<img src="data:image/png;base64,${s.data}" style="width:${s.width * scale}px;height:${s.height * scale}px;border-radius:9px;box-shadow:0 8px 26px #2a18102e">`).join('')}</main>`);
  const file = join(work, `${name}.png`);
  await page.locator('main').screenshot({ path: file });
  execFileSync('ffmpeg', ['-v', 'error', '-y', '-i', file, '-c:v', 'libwebp', '-quality', '90', `${images}${name}.webp`]);
}

const NUDGE = [408, 104], CARD = [408, 216], WINDOW = [780, 640], BACKDROP = 'linear-gradient(135deg,#F3DFC9,#E7C7B8)';

const cards = [];
for (const [query, size] of [['state=nudge', NUDGE], ['state=running&only=wrist,neck_side,eyes,chin_tuck&index=1&at=9000', CARD], ['state=running&index=2&at=26200', CARD], ['state=done', CARD]]) {
  for (const look of ['lang=en&mascot=toni', 'lang=ar&theme=dark&mascot=sammy']) cards.push(await shot(`card.html?mock&${look}&${query}`, size));
}
await sheet('cards', 2, BACKDROP, cards);

const section = n => () => page.locator('#sections button').nth(n).click();
await sheet('settings', 2, BACKDROP, [
  await shot('settings.html?mock', WINDOW),
  await shot('settings.html?mock&theme=dark&mascot=sammy', WINDOW, section(1)),
  await shot('settings.html?mock&days=full', WINDOW, section(4)),
  await shot('settings.html?mock&lang=ar', WINDOW, section(3))
], 0.62);

// The film: a card on a desk, one frame every 1/15 s of the page's own time.
const FPS = 15;
let frames = 0;
await page.clock.install();
await page.setViewportSize({ width: 472, height: 280 });
await page.goto(origin);
await page.evaluate(background => {
  document.body.style.cssText = `margin:0;height:100vh;background:${background}`;
  const frame = Object.assign(document.createElement('iframe'), { src: 'card.html?mock&state=nudge&only=neck_side,thoracic,eyes&streak=4' });
  frame.style.cssText = 'position:absolute;right:32px;bottom:32px;width:408px;height:104px;border:0;border-radius:9px;box-shadow:0 8px 26px #2a181038';
  document.body.append(frame);
}, BACKDROP);
await page.waitForTimeout(400);
const card = page.frames()[1];
async function film(seconds) {
  for (let i = 0; i < seconds * FPS; i++) {
    await page.clock.runFor(1000 / FPS);
    writeFileSync(join(work, `${String(frames++).padStart(4, '0')}.png`), await page.screenshot());
  }
}
const grow = () => page.evaluate(() => { document.querySelector('iframe').style.height = '216px'; });
await film(2.6);
await card.getByRole('button', { name: 'Start', exact: true }).click();
await grow();
await film(0.8);
await card.evaluate(() => window.mock.change({ passed: 3700, since: performance.now() }));
await film(4);
await card.evaluate(() => window.mock.goTo(1, 'done'));
await film(0.5);
await card.evaluate(() => window.mock.change({ passed: 4100, since: performance.now() }));
await film(4.2);
await card.evaluate(() => { window.mock.routine[2].mark = 'done'; window.mock.goTo(3, 'done'); });
await film(3);
await close();
execFileSync('ffmpeg', ['-v', 'error', '-y', '-framerate', String(FPS), '-i', join(work, '%04d.png'), '-c:v', 'libwebp_anim', '-loop', '0', '-quality', '80', '-compression_level', '6', `${images}break.webp`]);
rmSync(work, { recursive: true });
if (errors.length) throw new Error(errors.join('\n'));
