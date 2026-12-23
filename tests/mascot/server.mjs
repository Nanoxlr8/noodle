// Shared by the browser checks: serves ui/ on a local port and opens a blank page in Chromium.
import { readFileSync, existsSync } from 'node:fs';
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';

const { chromium } = createRequire(import.meta.url)('playwright');
const UI = fileURLToPath(new URL('../../ui/', import.meta.url));

export async function openPage(options) {
  const server = createServer((request, response) => {
    const file = UI + new URL(request.url, 'http://x').pathname.slice(1);
    if (request.url === '/') response.setHeader('content-type', 'text/html').end('<!doctype html><meta charset="utf-8"><body style="margin:0">');
    else if (existsSync(file)) response.setHeader('content-type', 'text/javascript').end(readFileSync(file));
    else response.writeHead(404).end();
  });
  await new Promise(ready => server.listen(0, '127.0.0.1', ready));
  const browser = await chromium.launch(), page = await browser.newPage(options), errors = [];
  page.on('pageerror', error => errors.push(error.message));
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  return { page, errors, close: async () => { await browser.close(); server.close(); } };
}
