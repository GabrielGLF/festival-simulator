import test from 'node:test';
import assert from 'node:assert/strict';
import { TikTokCrowd, CAPACITY, CHAT_MS } from '../public/tiktok_crowd_slots.mjs';

const evt = (i, kind='chat', strength=1) => ({key:String(i), name:'@viewer'+i, kind, strength});

test('one stable slot per viewer; no raw names or payload sent to Rust', () => {
  let t = 10;
  const m = new TikTokCrowd(() => t);
  assert.equal(m.next(), '');
  const slot = m.accept({...evt(1), comment:'not sent'});
  const first = JSON.parse(m.next());
  assert.deepEqual(first, [{slot,kind:'chat',strength:1,rev:1}]);
  assert.equal(m.accept(evt(1)),slot);
  assert.equal(m.next(),'');
  t += 2400;
  assert.equal(m.accept(evt(1,'gift',9000)),slot);
  assert.deepEqual(JSON.parse(m.next()), [{slot,kind:'gift',strength:3,rev:2}]);
  assert.equal(m.accept(evt(1)),slot);
  assert.equal(m.next(),'');
});

test('finite crowd and expiry even when no more events arrive', () => {
  let t = 0;
  const m = new TikTokCrowd(() => t);
  for (let i = 0; i < 3000; i++) m.accept(evt(i));
  assert.equal(m.count,CAPACITY);
  assert.equal(new Set(JSON.parse(m.next()).map(s=>s.slot)).size,CAPACITY);
  t += CHAT_MS;
  assert.equal(m.next(),'[]');
  assert.equal(m.next(),'');
  assert.equal(m.count,0);
});

test('gifts can take a chat seat but chat cannot evict gifts', () => {
  let t = 0;
  const m = new TikTokCrowd(() => t);
  for (let i=0; i<CAPACITY; i++) m.accept(evt(i));
  for (let i=0; i<CAPACITY; i++) m.accept(evt(i+CAPACITY,'gift',2));
  assert.equal(m.count,CAPACITY);
  assert.ok(m.slots.every(s => s.kind === 'gift'));
  t += 7000;
  assert.equal(m.accept(evt(99)),-1);
  assert.equal(m.accept(evt(99,'gift',1)),-1);
  m.clear();
  assert.equal(m.next(),'[]');
});
