// The Settings window in Chromium against the pretend host.
import assert from 'node:assert/strict';
import test, { after, before } from 'node:test';
import { openPage } from '../server.mjs';

const SECTIONS = ['Schedule', 'Exercises', 'Look and sound', 'Characters', 'History', 'About'];
let app, page;

before(async () => { app = await openPage({ viewport: { width: 780, height: 640 } }); page = app.page; });
after(async () => {
  await app.close();
  assert.deepEqual(app.errors, []);
});

const open = async (query = '', section = 0) => {
  await page.goto(`${app.origin}settings.html?mock&${query}`);
  await page.locator('#sections button').nth(section).click();
};
const settings = () => page.evaluate(() => window.mock.settings);
const order = () => page.evaluate(() => window.mock.settings.exerciseOrder);

test('the schedule can be changed', async () => {
  await open();
  await page.getByRole('switch', { name: 'Remind me to take breaks' }).click();
  const more = page.locator('#intervalMin').getByRole('button', { name: 'More' });
  await more.click();
  await more.click();
  await page.getByRole('radio', { name: '30 min' }).click();
  await page.waitForFunction(() => window.mock.settings.intervalMin === 40);
  await page.locator('#idleResetMin input').fill('900');
  await page.locator('#idleResetMin input').blur();
  await page.waitForFunction(() => window.mock.settings.idleResetMin === 60);
  const { reminders, snoozeMin } = await settings();
  assert.deepEqual([reminders, snoozeMin], [false, 30]);
});

test('impossible work hours are explained and undone', async () => {
  await open();
  assert.equal(await page.locator('#days').isVisible(), false);
  await page.getByRole('switch', { name: 'Only during work hours' }).click();
  await page.getByLabel('From').fill('18:00');
  await page.getByText('Pick two different times.').waitFor();
  assert.equal(await page.getByLabel('From').inputValue(), '09:00');
  for (const day of ['Sunday', 'Friday', 'Saturday', 'Monday', 'Tuesday', 'Wednesday']) await page.getByRole('checkbox', { name: day }).click();
  assert.deepEqual((await settings()).workHours.days, [4]);
  await page.getByRole('checkbox', { name: 'Thursday' }).click();
  await page.getByText('Keep at least one day.').waitFor();
  assert.equal(await page.getByRole('checkbox', { name: 'Thursday' }).isChecked(), true);
});

test('exercises are sorted with the keyboard and by dragging', async () => {
  await open('', 1);
  await page.getByRole('button', { name: 'Move Shoulder rolls' }).focus();
  await page.keyboard.press('ArrowUp');
  assert.deepEqual((await order()).slice(0, 2), ['shoulder_rolls', 'neck_side']);
  assert.equal(await page.evaluate(() => document.activeElement.ariaLabel), 'Move Shoulder rolls', 'the focus stays on the handle');
  const from = await page.getByRole('button', { name: 'Move Shoulder rolls' }).boundingBox();
  await page.mouse.move(from.x + 10, from.y + 10);
  await page.mouse.down();
  await page.mouse.move(from.x + 10, from.y + 80, { steps: 4 });
  await page.mouse.move(from.x + 10, from.y + 135, { steps: 4 });
  await page.mouse.up();
  assert.deepEqual((await order()).slice(0, 3), ['neck_side', 'thoracic', 'shoulder_rolls']);
  assert.equal(await page.locator('.held').count(), 0);
  await page.getByRole('switch', { name: 'Doorway stretch' }).click();
  assert.equal((await settings()).exercises.doorway, true);
});

test('the language changes everything and keeps the place', async () => {
  await open('', 2);
  await page.getByRole('radio', { name: 'العربية' }).check({ force: true });
  assert.equal(await page.evaluate(() => document.documentElement.dir), 'rtl');
  assert.equal(await page.locator('h1').textContent(), 'المظهر والصوت');
  await page.getByRole('radio', { name: 'داكن' }).check({ force: true });
  await page.getByRole('radio', { name: 'أعلى اليسار' }).check({ force: true });
  assert.deepEqual(await page.evaluate(() => [document.documentElement.dataset.theme, window.mock.settings.corner]), ['dark', 'topLeft']);
});

test('characters, history and data', async () => {
  await open('days=full', 3);
  await page.getByRole('radio', { name: 'Sammy' }).check({ force: true });
  assert.equal((await settings()).mascot, 'sammy');
  await page.getByRole('button', { name: 'Hooray' }).click();
  assert.equal(await page.locator('[aria-pressed=true]').textContent(), 'Hooray');
  await page.getByRole('button', { name: 'History' }).click();
  assert.equal(await page.locator('.chart li').count(), 7);
  await page.getByRole('button', { name: 'About' }).click();
  await page.getByRole('button', { name: 'Restore' }).click();
  await page.getByRole('button', { name: 'Yes, restore' }).click();
  assert.deepEqual(await page.evaluate(() => window.mock.calls.filter(([c]) => c === 'settings_do').map(([, a]) => a.task)), ['restoreExercises']);
});

test('text from the outside stays text', async () => {
  await open(`notices=${encodeURIComponent(JSON.stringify([{ type: 'exercisesSkipped', problems: [{ entry: '<img src=x>', reason: 'no "phases"' }] }]))}`);
  assert.match(await page.locator('.notice').textContent(), /<img src=x>: no "phases"/);
  assert.equal(await page.locator('.notice img').count(), 0);
});

for (const lang of ['en', 'ar']) {
  test(`every section fits and every control has a name (${lang})`, async () => {
    for (const width of [560, 780]) {
      await page.setViewportSize({ width, height: 480 });
      for (const [i, name] of SECTIONS.entries()) {
        await open(`lang=${lang}&days=full&first`, i);
        await page.waitForTimeout(260);
        const found = await page.evaluate(() => {
          const content = document.querySelector('#content'), edge = content.getBoundingClientRect(), wrong = [];
          if (content.scrollWidth > content.clientWidth) wrong.push('scrolls sideways');
          for (const e of content.querySelectorAll('button, input, select, b, small, h1, h2, span')) {
            if (!e.checkVisibility()) continue;
            const box = e.getBoundingClientRect();
            if (box.left < edge.left || box.right > edge.right) wrong.push(`${e.textContent || e.id} sticks out`);
            const named = e.textContent.trim() || e.ariaLabel || e.labels?.[0]?.textContent || document.getElementById(e.getAttribute('aria-labelledby'))?.textContent;
            if (e.matches('button, input, select') && !named) wrong.push(`no name: ${e.outerHTML}`);
          }
          return wrong;
        });
        assert.deepEqual(found, [], `${name} at ${width}`);
      }
    }
    await page.setViewportSize({ width: 780, height: 640 });
  });
}
