// Draws the contact sheets: every pose of a character, and key frames of the movements between poses.
// Run: node tests/mascot/contact-sheet.mjs [folder] [scale]. Without arguments it refreshes docs/images.
import { mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { openPage } from './server.mjs';

const folder = process.argv[2] ?? fileURLToPath(new URL('../../docs/images', import.meta.url)), scale = Number(process.argv[3] ?? 1);
mkdirSync(folder, { recursive: true });

const AREAS = { neck: 'neck', trap: 'neck', tuck: 'neck', roll: 'shoulders', door: 'chest', wrist: 'wrists', seat: 'back', twist: 'back', look: 'eyes', walk: 'walk' };
const areaOf = pose => AREAS[Object.keys(AREAS).find(k => pose.startsWith(k))] ?? 'body';

// [from, to, seconds to get there, times to show]
const MOVES = [
  ['idle', 'neckRight', 1.6, [0.3, 0.6, 0.8, 1, 1.2, 1.8]], ['neckRight', 'neckLeft', 1.6, [0.4, 0.7, 0.9, 1.1, 1.3, 1.8]],
  ['tuckStart', 'tuckIn', 1, [0, 0.35, 0.5, 0.65, 0.8, 1.2]], ['doorStart', 'doorLean', 1.6, [0, 0.4, 0.7, 0.9, 1.1, 1.8]],
  ['idle', 'seatStart', 1.2, [0.3, 0.5, 0.65, 0.8, 1, 1.4]], ['seatStart', 'seatArch', 1.6, [0.3, 0.6, 0.8, 1, 1.2, 1.8]],
  ['idle', 'rollBack', 0, [0, 0.4, 0.8, 1.2, 1.6, 2]], ['idle', 'walk', 0, [0, 0.17, 0.35, 0.52, 0.69, 0.87]],
  ['idle', 'lookFar', 1, [0.2, 0.4, 0.5, 0.65, 0.8, 1.2]], ['idle', 'wave', 0, [0.25, 0.45, 0.82, 1.2, 2.9, 3.6]],
  ['idle', 'wristRight', 1.4, [0.4, 0.6, 0.8, 1, 1.2, 1.6]], ['trapRight', 'trapLeft', 1.6, [0, 0.5, 0.7, 0.9, 1.2, 1.8]],
  ['twistRight', 'twistLeft', 1.4, [0, 0.4, 0.6, 0.8, 1, 1.6]], ['idle', 'celebrate', 0, [0.12, 0.45, 0.8, 1.4, 1.9, 3.1]]
];

const sheets = [
  ...['toni', 'sammy'].flatMap(character => ['light', 'dark'].map(theme => ({ file: `${character}-${theme}`, kind: 'poses', character, theme, columns: 6 }))),
  ...['toni', 'sammy'].map(character => ({ file: `${character}-motion`, kind: 'moves', character, theme: 'light', columns: 12 }))
];

const { page, errors, close } = await openPage({ deviceScaleFactor: scale, viewport: { width: 1200, height: 800 } });
for (const sheet of sheets) {
  const names = await page.evaluate(async () => (await import('/mascot/mascot.js')).POSE_NAMES);
  const cells = sheet.kind === 'poses'
    ? names.map(pose => ({ pose, area: areaOf(pose) }))
    : MOVES.flatMap(([from, to, move, times]) => times.map(t => ({ from, pose: to, move, t, area: areaOf(to) })));
  await page.evaluate(async ({ sheet, cells, scale }) => {
    const { paint, STAGE } = await import('/mascot/mascot.js'), { track } = await import('/mascot/poses.js');
    const [width, height] = sheet.kind === 'poses' ? [184, 224] : [120, 146];
    document.body.innerHTML = `<main style="display:grid;gap:10px;padding:16px;width:max-content;grid-template-columns:repeat(${sheet.columns},${width}px);background:${sheet.theme === 'dark' ? '#211C1A' : '#FFFDFA'}"></main>`;
    for (const { from, pose, move, t, area } of cells) {
      const canvas = Object.assign(document.createElement('canvas'), { width: width * scale, height: height * scale });
      canvas.style.cssText = `width:${width}px;height:${height}px;border-radius:14px;background:${STAGE[sheet.theme][area]}`;
      document.querySelector('main').append(canvas);
      const shown = from ? track(track({}, { pose: from, move: 0 }).sample(from === 'idle' ? 0 : 1).pose, { pose, move }).sample(t) : track({}, { pose }, true).sample(0);
      paint(canvas.getContext('2d'), shown.pose, { character: sheet.character, theme: sheet.theme, width: width * scale, height: height * scale });
    }
  }, { sheet, cells, scale });
  await page.locator('main').screenshot({ path: `${folder}/mascot-${sheet.file}.jpg`, quality: 90 });
}
await close();
if (errors.length) throw new Error(errors.join('\n'));
