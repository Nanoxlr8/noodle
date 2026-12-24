// Shared by the browser checks: serves ui/ as the program does, with the same security policy.
// "?mock" after a page puts a pretend host (mock.js) in front of it.
import { existsSync, readFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { extname } from 'node:path';
import { fileURLToPath } from 'node:url';

const { chromium } = createRequire(import.meta.url)('playwright');
const file = path => fileURLToPath(new URL(`../${path}`, import.meta.url));
const read = path => readFileSync(file(path), 'utf8');
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css' };
const CSP = JSON.parse(read('src-tauri/tauri.conf.json')).app.security.csp;

function answer(request, response) {
  const url = new URL(request.url, 'http://x'), name = url.pathname.slice(1);
  if (name === '') return response.setHeader('content-type', 'text/html').end('<!doctype html><meta charset="utf-8"><body style="margin:0">');
  if (name === 'mock.js') return response.setHeader('content-type', TYPES['.js']).end(read('tests/ui/mock.js'));
  if (name === 'mock.json') {
    const example = key => JSON.parse(read(`docs/protocol/${key}.json`));
    return response.setHeader('content-type', TYPES['.js']).end(JSON.stringify({ exercises: JSON.parse(read('exercises.json')), settings: example('settings'), history: example('history') }));
  }
  if (!existsSync(file(`ui/${name}`))) return response.writeHead(404).end();
  let text = read(`ui/${name}`);
  if (extname(name) === '.html') {
    response.setHeader('content-security-policy', `${CSP} 'self'`);
    if (url.searchParams.has('mock')) text = text.replace('<script type="module"', '<script type="module" src="mock.js"></script>\n<script type="module"');
  }
  response.setHeader('content-type', TYPES[extname(name)]).end(text);
}

export async function openPage(options) {
  const server = createServer(answer);
  await new Promise(ready => server.listen(0, '127.0.0.1', ready));
  const origin = `http://127.0.0.1:${server.address().port}/`;
  const browser = await chromium.launch(), page = await browser.newPage(options), errors = [];
  page.on('pageerror', error => errors.push(error.message));
  page.on('console', message => { if (message.type() === 'error') errors.push(message.text()); });
  await page.goto(origin);
  return { page, browser, origin, errors, close: async () => { await browser.close(); server.close(); } };
}
