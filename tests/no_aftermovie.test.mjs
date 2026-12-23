import assert from 'node:assert/strict';
import test from 'node:test';
import {readFileSync, readdirSync} from 'node:fs';
const html = readFileSync(new URL('../index.html',import.meta.url),'utf8');
test('Aftermovie is removed from the festival entrypoint and shipped modules', () => {
  assert.doesNotMatch(html, /aftermovie|am-capture|am-toggle|__festivalLastHudAt/i);
  assert.ok(!readdirSync(new URL('../public/',import.meta.url)).some(f=>/^aftermovie/i.test(f)));
  assert.match(html, /(?:public|[a-f0-9]{40})\/tiktok_live_ui\.mjs/);
  assert.match(html, /show3d_webgpu\.js/);
  assert.match(html, /show3d\.js/);
});
