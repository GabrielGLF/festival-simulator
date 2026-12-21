import assert from 'node:assert/strict';
import test from 'node:test';
import {
  TIKFINITY_ENDPOINT, TikTokLiveSource, createTikTokEventDecoder, normalizeTikTokEvent,
} from '../public/tiktok_live_events.mjs';

const frame = (event, data) => JSON.stringify({event, data});
const chat = (data = {}) => frame('chat', {uniqueId: 'Gabi.Live', ...data});

test('legacy and nested identities, safe visible label, no chat body or avatar fields', () => {
  assert.deepEqual(normalizeTikTokEvent({
    event: 'chat', data: {userId: '12345678901234567', uniqueId: 'Gabi.Live',
      nickname: '  Gábi\u202E<script>  ', comment: 'só meu comentário', profilePictureUrl: 'https://example.com/img'},
  }), {key: 'id:12345678901234567', name: '@Gabi.Live', kind: 'chat', strength: 1});
  assert.deepEqual(normalizeTikTokEvent({
    event: 'chat', data: {user: {displayId: '@Dani.Live'}},
  }), {key: 'handle:dani.live', name: '@Dani.Live', kind: 'chat', strength: 1});
  assert.equal(normalizeTikTokEvent({event: 'chat', data: {nickname: 'Tourist'}}), null);
  assert.equal(normalizeTikTokEvent({event: 'chat', data: {userId: '912'}}).name, 'Visitante');
  assert.equal(normalizeTikTokEvent({event: 'chat', data: {userId: 99999999999999999}}), null);
  assert.equal(normalizeTikTokEvent({event:'chat', data: {
    userId:'912', uniqueId:'<disturbing text>', nickname:'Different name',
  }}).name, 'Visitante');
});

test('malformed, oversized, binary and out-of-scope input ignored', () => {
  const decode = createTikTokEventDecoder();
  for (const fixture of [{}, '{', '[]', 'null', new Uint8Array([123, 125]),
    chat({comment: 'A'.repeat(40000)}), frame('follow', {uniqueId: 'Gabi'}),
    frame('chat', []), frame('gift', {uniqueId: 'Gabi'}),
  ]) assert.equal(decode(fixture, 0), null);
});

test('gift streak updates do not emit, delivered final streak dedups group and message IDs', () => {
  const decode = createTikTokEventDecoder();
  const gift = data => frame('gift', {uniqueId: 'gabi', userId: '432', giftId: '202',
    giftType: 1, groupId: '8001', ...data});
  assert.equal(decode(gift({msgId: '1', repeatEnd: false, repeatCount: 1}), 0), null);
  assert.equal(decode(gift({msgId: '2', repeatEnd: 0, repeatCount: 20}), 20), null);
  const final = gift({msgId: '2', repeatEnd: '1', repeatCount: '30', diamondCount: 25});
  assert.deepEqual(decode(final, 31), {key: 'id:432', name: '@gabi', kind: 'gift', strength: 3, giftWeight: 750});
  assert.equal(decode(final, 32), null);
  assert.equal(decode(gift({msgId: '3', repeatEnd: true, repeatCount: 30}), 33), null);
  assert.equal(decode(gift({msgId: '4', repeatEnd: true, repeatCount: 1, groupId: '8002'}), 40).strength, 1);
});

test('nested gift metadata and valid non-streak receipts', () => {
  const decode = createTikTokEventDecoder();
  const base = {user: {id: '7', nickname: 'Pietra'}, gift: {id: 3, type: 2, diamondCount: 2}, repeatEnd: 0};
  assert.equal(decode(frame('gift', {...base, common: {msgId: '101'}}), 0).strength, 1);
  assert.equal(decode(frame('gift', {...base, common: {msgId: '101'}}), 0), null);
  const streak = {...base, gift: {id: 3, type: 1, diamondCount: 2}};
  assert.equal(decode(frame('gift', {...streak, repeatEnd: 0}), 0), null);
  assert.equal(decode(frame('gift', {...streak, repeatEnd: 1}), 0).strength, 1);
});

test('chat rate cap preserves gift headroom, IDs replay-filter and age out', () => {
  const decode = createTikTokEventDecoder();
  let accepted = 0;
  for (let i = 1; i <= 30; i++) if (decode(chat({msgId: i}), 0)) accepted++;
  assert.equal(accepted, 8);
  assert.equal(decode(frame('gift', {uniqueId: 'gabi', giftId: 3, msgId: 1}), 0).kind, 'gift');
  assert.equal(decode(chat({msgId: 1}), 180000), null);
  assert.equal(decode(chat({msgId: 1}), 301000)?.kind, 'chat');
  assert.equal(decode(chat({msgId: 31}), NaN), null);
});

function harness() {
  let tick = 0;
  let id = 0;
  const timers = new Map(), statuses = [], events = [], sockets = [];
  class Socket {
    constructor(endpoint) { this.endpoint = endpoint; sockets.push(this); }
    close() { this.closed = true; }
    send() { assert.fail('must never send a message'); }
  }
  const source = new TikTokLiveSource({
    onEvent: e => events.push(e), onStatus: s => statuses.push(s), WebSocketImpl: Socket,
    setTimer: (fn, ms) => { timers.set(++id, {fn, due: tick + ms}); return id; },
    clearTimer: id => timers.delete(id), now: () => tick,
  });
  function advance(ms) {
    const end = tick + ms;
    while (true) {
      const due = [...timers].filter(([, t]) => t.due <= end).sort((a, b) => a[1].due - b[1].due)[0];
      if (!due) break;
      const [id, t] = due;
      timers.delete(id);
      tick = t.due;
      t.fn();
    }
    tick = end;
  }
  return {source, sockets, statuses, events, advance, timers};
}

test('opt-in, automatic reconnect, duplicate IDs during reconnect, safe stop', () => {
  const {source, sockets, statuses, events, advance, timers} = harness();
  assert.equal(sockets.length, 0);
  source.start();
  source.start();
  assert.equal(sockets.length, 1);
  const first = sockets[0];
  assert.equal(first.endpoint, TIKFINITY_ENDPOINT);
  first.onmessage({data: chat({msgId: '15'})});  // not open yet
  assert.equal(events.length, 0);
  first.onopen();
  first.onmessage({data: chat({msgId: '15'})});
  assert.equal(events.length, 1);
  const stale = first.onmessage;
  const duplicateClose = first.onclose;
  first.onerror();
  duplicateClose();
  assert.equal(first.closed, true);
  assert.deepEqual(statuses.at(-1), {state:'retrying', retryInMs: 1000});
  advance(1000);
  assert.equal(sockets.length, 2);
  const second = sockets[1];
  second.onopen();
  second.onmessage({data: chat({msgId: '15'})});
  assert.equal(events.length, 1);
  source.stop();
  stale({data: chat({msgId: '16'})});
  assert.equal(events.length, 1);
  assert.equal(second.closed, true);
  assert.deepEqual(statuses.at(-1), {state:'stopped'});
  assert.equal(timers.size, 0);
});

test('hung handshakes time out; retries back off and stable connection resets delay', () => {
  const {source, sockets, statuses, advance} = harness();
  source.start();
  advance(8000);
  assert.equal(sockets[0].closed, true);
  assert.deepEqual(statuses.at(-1), {state:'retrying', retryInMs: 1000});
  advance(1000);
  sockets[1].onclose();
  assert.deepEqual(statuses.at(-1), {state:'retrying', retryInMs: 2000});
  advance(2000);
  sockets[2].onopen();
  advance(6000);
  sockets[2].onclose();
  assert.deepEqual(statuses.at(-1), {state:'retrying', retryInMs: 1000});
  source.stop();
  advance(30000);
  assert.equal(sockets.length, 3);
});
