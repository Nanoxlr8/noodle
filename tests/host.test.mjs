// The page bridge (ui/host.js) against a pretend Tauri, fed with the engine's own examples from docs/protocol/.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

const example = name => JSON.parse(readFileSync(new URL(`../docs/protocol/${name}.json`, import.meta.url)));
const calls = [], answers = {}, listeners = {};
let beats;

globalThis.window = {
  addEventListener() {},
  __TAURI__: {
    core: { invoke: async (command, args) => { calls.push([command, args]); return answers[command]?.(); } },
    webviewWindow: { getCurrentWebviewWindow: () => ({ listen: async (event, run) => { listeners[event] = payload => run({ payload }); } }) }
  }
};
globalThis.requestAnimationFrame = run => setTimeout(run, 0);
globalThis.setInterval = run => { beats = run; };
const { connectCard, connectSettings, elapsed, phaseAt } = await import('../ui/host.js');

const commands = () => calls.splice(0).map(([command]) => command);

test('the card draws, reports and answers clicks', async () => {
  const drawn = [];
  // A newer state arrives while the first answer is still on its way.
  answers.card_connect = () => { listeners.snapshot(example('running')); return example('nudge'); };
  const act = await connectCard(snapshot => drawn.push(snapshot.state));
  assert.deepEqual(drawn, ['running'], 'an older snapshot must not replace a newer one');
  assert.deepEqual(commands(), ['card_connect', 'card_painted']);
  beats();
  assert.deepEqual(commands(), ['card_beat']);
  await act('snooze', { minutes: 5 });
  const { sessionId, stepId } = example('running');
  assert.deepEqual(calls.splice(0), [['card_intent', { intent: { sessionId, stepId, type: 'snooze', minutes: 5 } }]]);
});

test('a card that is no longer wanted stays silent', async () => {
  answers.card_connect = () => null;
  await connectCard(() => assert.fail('nothing to draw'));
  assert.deepEqual(commands(), ['card_connect']);
});

test('settings are shown before the window appears', async () => {
  answers.settings_get = () => example('settings');
  const host = await connectSettings(view => calls.push(['drawn', view.rev]));
  assert.deepEqual(commands(), ['settings_get', 'drawn', 'settings_painted']);
  await host.set({ intervalMin: 45 });
  await host.run('takeBreak');
  assert.deepEqual(calls.splice(0), [['settings_set', { patch: { intervalMin: 45 } }], ['settings_do', { task: 'takeBreak' }]]);
});

test('the timeline follows the host clock', () => {
  const { step } = example('paused');
  assert.equal(elapsed({ step, receivedAt: performance.now() - 5000 }), step.elapsedMs, 'a paused step stands still');
  const moving = { ...step, elapsedMs: 0, ticking: true };
  assert.ok(Math.abs(elapsed({ step: moving, receivedAt: performance.now() - 5000 }) - 5000) < 100);
  assert.equal(elapsed({ step: moving, receivedAt: -1e9 }), step.totalMs);
  const [first, second] = step.phases, start = first.moveMs + first.holdMs;
  assert.equal(phaseAt(step, start - 1).index, 0);
  assert.deepEqual(phaseAt(step, start), { phase: second, index: 1, passed: 0, left: second.moveMs + second.holdMs, moving: true });
  const last = step.phases.at(-1);
  assert.deepEqual(phaseAt(step, step.totalMs), { phase: last, index: step.phases.length - 1, passed: last.moveMs + last.holdMs, left: 0, moving: false });
});
