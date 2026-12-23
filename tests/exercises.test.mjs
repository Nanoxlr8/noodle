// The exercise data, the engine and the mascot must know the same poses and body areas, and only pages may ship.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import test from 'node:test';
import { POSE_NAMES, STAGE } from '../ui/mascot/mascot.js';

const read = path => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');
const exercises = JSON.parse(read('exercises.json')), engine = read('crates/noodle-core/src/exercise.rs');

test('the engine and the mascot know the same poses', () => {
  const list = engine.match(/pub const POSES[^=]*= \[([^\]]*)\]/)[1];
  assert.deepEqual([...list.matchAll(/"(\w+)"/g)].map(([, pose]) => pose).sort(), [...POSE_NAMES].sort());
});

test('every body area has a stage colour in both themes', () => {
  const areas = engine.match(/pub enum Area \{([^}]*)\}/)[1].match(/\b[A-Z]\w*(?=,)/g).map(area => area.toLowerCase());
  for (const theme of ['light', 'dark']) assert.deepEqual(Object.keys(STAGE[theme]).sort(), [...areas].sort());
  for (const { id, area } of exercises) assert.ok(areas.includes(area), `${id}: ${area}`);
});

test('ui/ holds only files that belong in the program', () => {
  const files = readdirSync(new URL('../ui', import.meta.url), { recursive: true, withFileTypes: true }).filter(file => file.isFile());
  for (const { name } of files) assert.match(name, /^[\w-]+\.(html|css|js|svg|png|woff2)$/, `${name} would be packed into noodle.exe`);
});
