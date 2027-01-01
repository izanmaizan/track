import assert from 'node:assert/strict';
import test from 'node:test';
import { GET } from '../api/stats.js';

const serve = (status) => async (url) =>
  Response.json(url.endsWith('views') ? { count: 36, uniques: 6 } : { count: 1514, uniques: 165 }, { status });

test('the card shows GitHub numbers and never a broken one', async (t) => {
  delete process.env.GITHUB_TRAFFIC_TOKEN;
  assert.equal((await GET()).status, 503);
  process.env.GITHUB_TRAFFIC_TOKEN = 'token';
  t.mock.method(console, 'error', () => {});
  const fetch = t.mock.method(globalThis, 'fetch', serve(200));
  const svg = await (await GET()).text();
  for (const shown of ['>36<', '>6 unique<', '>1,514<', '>165 unique<']) assert.ok(svg.includes(shown), shown);
  fetch.mock.mockImplementation(serve(403));
  assert.equal((await GET()).status, 502);
});
