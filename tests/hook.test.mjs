// The Claude Code hook: it must reach Noodle on the port from its settings, and never get in the way.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

const HOOK = fileURLToPath(new URL('../hooks/noodle_hook.js', import.meta.url));

function run(kind, appdata) {
  const started = performance.now();
  return new Promise(done => {
    const hook = spawn(process.execPath, [HOOK, kind], { env: { ...process.env, APPDATA: appdata } });
    let output = '';
    hook.stdout.on('data', text => { output += text; });
    hook.stderr.on('data', text => { output += text; });
    hook.on('close', code => done({ code, output, ms: performance.now() - started }));
  });
}

test('the hook calls the port from the settings and stays quiet', async t => {
  const appdata = mkdtempSync(join(tmpdir(), 'noodle-hook-')), calls = [];
  let answering = true;
  const server = createServer((request, response) => { calls.push(`${request.method} ${request.url}`); if (answering) response.end('ok'); });
  await new Promise(ready => server.listen(0, '127.0.0.1', ready));
  t.after(() => { server.close(); server.closeAllConnections(); rmSync(appdata, { recursive: true }); });
  mkdirSync(join(appdata, 'noodle'));
  writeFileSync(join(appdata, 'noodle', 'settings.json'), JSON.stringify({ api: { port: server.address().port } }));

  for (const kind of ['start', 'stop']) assert.deepEqual({ ...await run(kind, appdata), ms: 0 }, { code: 0, output: '', ms: 0 });
  assert.deepEqual(calls, ['POST /start', 'POST /stop']);

  answering = false;
  const slow = await run('start', appdata);
  assert.equal(slow.code, 0);
  assert.ok(slow.ms < 2000, `a hanging Noodle held it up for ${slow.ms} ms`);
  assert.deepEqual({ ...await run('start', join(appdata, 'missing')), ms: 0 }, { code: 0, output: '', ms: 0 });
});
