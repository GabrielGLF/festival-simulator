// Check the HTML-to-Wasm resume signal without starting a GPU or Bridge.
import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';

const html = readFileSync(new URL('../index.html', import.meta.url), 'utf8');
const script = [...html.matchAll(/<script>([\s\S]*?)<\/script>/g)]
  .find(m => m[1].includes('window.__readFestivalResumeEpoch'))?.[1];
assert(script);

function run(startHidden = false) {
  let now = 0;
  const events = new Map();
  const document = {
    hidden: startHidden,
    addEventListener: (name, fn) => { const list = events.get(name) || []; list.push(fn); events.set(name, list); },
  };
  const window = {};
  vm.runInNewContext(script, {
    window, document, URLSearchParams, location: { search: '' },
    performance: { now: () => now },
  });
  const tick = (ms, hidden) => {
    now += ms;
    document.hidden = hidden;
    for (const fn of events.get('visibilitychange') || []) fn();
    return window.__readFestivalResumeEpoch();
  };
  assert.equal(window.__readFestivalResumeEpoch(), 0);
  return tick;
}

const page = run();
assert.equal(page(500, false), 0, 'no hidden interval');
assert.equal(page(0, true), 0, 'hiding does not resync');
assert.equal(page(249, false), 0, 'brief focus change does not resync');
assert.equal(page(0, true), 0);
assert.equal(page(250, false), 1, 'resync after render may have stalled');
assert.equal(page(100, false), 1, 'visible event does not replay the same interval');
assert.equal(page(10, true), 1);
assert.equal(page(8_000, false), 2);
assert.equal(run(true)(1_000, false), 1, 'loaded in a background tab');
console.log('OK: tab-resume epoch only advances once per background interval >= 250 ms');
