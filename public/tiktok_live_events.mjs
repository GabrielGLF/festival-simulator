import { screenComment } from './tiktok_screen_chat.mjs';

// Read-only adapter for TikFinity Desktop's documented local Event API:
// https://tikfinity.zerody.one/tiktok/dapi
// Cumulative gifts: https://ttlc.docs.isaackogan.com/events/gifts-and-goals/
export const TIKFINITY_ENDPOINT = 'ws://localhost:21213/';
const MAX_FRAME = 32768;
const REPLAY_WINDOW = 5 * 60 * 1000;
const MAX_IDS = 4096;
const WAIT_MIN = 1000;
const WAIT_MAX = 30000;
const OPEN_TIMEOUT = 8000;

function record(value) {
  return value && typeof value === 'object' && !Array.isArray(value) ? value : null;
}

function stableId(value) {
  if (typeof value === 'number') return Number.isSafeInteger(value) && value > 0 ? String(value) : '';
  if (typeof value !== 'string' || value.length > 128) return '';
  const id = value.trim();
  return /^[A-Za-z0-9][A-Za-z0-9._:-]{0,95}$/.test(id) && !/^0+$/.test(id) ? id : '';
}

function handle(value) {
  if (typeof value !== 'string' || value.length > 96) return '';
  const h = value.trim().replace(/^@/, '');
  return /^[A-Za-z0-9_][A-Za-z0-9_.]{0,47}$/.test(h) ? h : '';
}

function integer(value, max, fallback) {
  if (typeof value === 'string' && /^\d{1,12}$/.test(value)) value = Number(value);
  return typeof value === 'number' && Number.isSafeInteger(value) && value >= 0
    ? Math.min(value, max) : fallback;
}

function marker(value) {
  if (value === true || value === 1 || value === '1' || value === 'true') return 1;
  if (value === false || value === 0 || value === '0' || value === 'false') return 0;
  return null;
}

function parseEnvelope(envelope) {
  if (!record(envelope) || (envelope.event !== 'chat' && envelope.event !== 'gift')) return null;
  const data = record(envelope.data);
  if (!data) return null;
  const user = record(data.user) ?? {};
  const userHandle = handle(data.uniqueId) || handle(user.uniqueId) || handle(user.displayId) || handle(data.displayId);
  // Never coalesce people merely because they use the same display name.
  const userId = stableId(data.userId) || stableId(user.userId) || stableId(user.id) || stableId(user.idStr);
  if (!userHandle && !userId) return null;
  const kind = envelope.event;
  // A stream overlay only displays the canonical account handle. The
  // nickname/display name and room messages can be arbitrary user text.
  const name = userHandle ? '@' + userHandle : 'Visitante';
  const key = userId ? 'id:' + userId : 'handle:' + userHandle.toLowerCase();
  const common = record(data.common) ?? {};
  const messageId = stableId(data.msgId) || stableId(data.messageId) ||
    stableId(common.msgId) || stableId(common.msgIdStr) || stableId(envelope.id);
  const ids = messageId ? [kind + ':' + messageId] : [];

  if (kind === 'chat') {
    const screened = screenComment(data.comment);
    const event = {key, name, kind, strength: 1};
    if (screened) event.screenText = screened;
    return {event, ids};
  }
  const gift = record(data.gift) ?? {};
  const giftType = integer(data.giftType ?? gift.type, 100, null);
  const end = marker(data.repeatEnd);
  // TikTok emits incrementing repeatCount snapshots before the final gift.
  // If gift metadata is incomplete, affirmative end counts; unknown type
  // plus an explicit unfinished marker is never assumed to be a receipt.
  if ((giftType === 1 && end !== 1) || (giftType === null && end === 0)) return null;
  const giftId = stableId(data.giftId) || stableId(gift.id);
  if (!giftId && giftType === null && end !== 1 &&
      integer(data.diamondCount ?? gift.diamondCount, 1000, null) === null) return null;
  const group = end === 1
    ? stableId(data.groupId ?? data.groupIdStr)
    : '';
  if (group) ids.push('streak:' + JSON.stringify([key, giftId, group]));
  const count = Math.max(1, integer(data.repeatCount, 1000, 1));
  const diamonds = integer(data.diamondCount ?? gift.diamondCount, 1_000_000, null);
  // Keep missing/invalid values at the safe audience-only route. For a
  // completed streak repeatCount is cumulative, not a second receipt.
  const giftWeight = diamonds === null ? 0 : count * diamonds;
  const visualWeight = diamonds === null ? count : Math.max(1, giftWeight);
  const strength = visualWeight >= 32 ? 3 : visualWeight >= 4 ? 2 : 1;
  return {event: {key, name, kind, strength, giftWeight}, ids};
}

/** Pure one-event fixture helper. Does not open a socket or retain input. */
export function normalizeTikTokEvent(envelope) {
  return parseEnvelope(envelope)?.event ?? null;
}

function bucket(rate, burst) {
  let tokens = burst;
  let stamp = null;
  return now => {
    if (stamp !== null) tokens = Math.min(burst, tokens + Math.max(0, now - stamp) * rate / 1000);
    stamp = now;
    if (tokens < 1) return false;
    tokens -= 1;
    return true;
  };
}

/** Return a bounded decoder; use one per output stream for replay filtering. */
export function createTikTokEventDecoder() {
  const seen = new Map();
  const rawBudget = bucket(90, 140);
  const chatBudget = bucket(6, 8);
  const giftBudget = bucket(6, 8);
  return (text, now = Date.now()) => {
    if (typeof text !== 'string' || text.length > MAX_FRAME || !Number.isFinite(now) || !rawBudget(now)) return null;
    let envelope;
    try { envelope = JSON.parse(text); } catch { return null; }
    const parsed = parseEnvelope(envelope);
    if (!parsed) return null;
    for (const [id, stamp] of seen) {
      if (now - stamp < REPLAY_WINDOW) break;
      seen.delete(id);
    }
    if (parsed.ids.some(id => seen.has(id))) return null;
    for (const id of parsed.ids) seen.set(id, now);
    while (seen.size > MAX_IDS) seen.delete(seen.keys().next().value);
    if (!(parsed.event.kind === 'gift' ? giftBudget : chatBudget)(now)) return null;
    return parsed.event;
  };
}

/** Nothing connects until start() is explicitly called. Never sends data. */
export class TikTokLiveSource {
  #onEvent;
  #onStatus;
  #Socket;
  #setTimer;
  #clearTimer;
  #now;
  #running = false;
  #socket = null;
  #retryTimer = null;
  #openTimer = null;
  #backoff = WAIT_MIN;
  #decode = null;

  constructor({
    onEvent = () => {}, onStatus = () => {},
    WebSocketImpl = globalThis.WebSocket,
    setTimer = (fn, ms) => setTimeout(fn, ms),
    clearTimer = timer => clearTimeout(timer),
    now = () => globalThis.performance?.now() ?? Date.now(),
  } = {}) {
    this.#onEvent = onEvent;
    this.#onStatus = onStatus;
    this.#Socket = WebSocketImpl;
    this.#setTimer = setTimer;
    this.#clearTimer = clearTimer;
    this.#now = now;
  }

  start() {
    if (this.#running) return;
    this.#running = true;
    this.#decode = createTikTokEventDecoder();
    this.#backoff = WAIT_MIN;
    this.#connect();
  }

  stop() {
    if (!this.#running) return;
    this.#running = false;
    this.#cancelRetry();
    this.#cancelOpen();
    this.#close();
    this.#decode = null;
    this.#onStatus({state: 'stopped'});
  }

  #cancelRetry() {
    if (this.#retryTimer !== null) this.#clearTimer(this.#retryTimer);
    this.#retryTimer = null;
  }

  #cancelOpen() {
    if (this.#openTimer !== null) this.#clearTimer(this.#openTimer);
    this.#openTimer = null;
  }

  #close() {
    const socket = this.#socket;
    this.#socket = null;
    if (!socket) return;
    socket.onopen = socket.onmessage = socket.onclose = socket.onerror = null;
    try { socket.close(); } catch { /* browser already closed or blocked */ }
  }

  #retry() {
    if (!this.#running || this.#retryTimer !== null) return;
    const retryInMs = this.#backoff;
    this.#backoff = Math.min(WAIT_MAX, retryInMs * 2);
    this.#retryTimer = this.#setTimer(() => {
      this.#retryTimer = null;
      this.#connect();
    }, retryInMs);
    this.#onStatus({state: 'retrying', retryInMs});
  }

  #connect() {
    if (!this.#running) return;
    this.#onStatus({state: 'connecting'});
    if (!this.#running) return;
    let socket;
    try {
      socket = new this.#Socket(TIKFINITY_ENDPOINT);
    } catch {
      this.#retry();
      return;
    }
    this.#socket = socket;
    let openedAt = null;
    const lost = () => {
      if (this.#socket !== socket || !this.#running) return;
      this.#cancelOpen();
      this.#close();
      if (openedAt !== null && this.#now() - openedAt >= 5000) this.#backoff = WAIT_MIN;
      this.#retry();
    };
    this.#openTimer = this.#setTimer(lost, OPEN_TIMEOUT);
    socket.onopen = () => {
      if (this.#socket !== socket || !this.#running) return;
      this.#cancelOpen();
      openedAt = this.#now();
      this.#onStatus({state: 'connected'});
    };
    socket.onmessage = ({data}) => {
      if (this.#socket !== socket || !this.#running || openedAt === null) return;
      const event = this.#decode(data, this.#now());
      if (event) this.#onEvent(event);
    };
    socket.onerror = socket.onclose = lost;
  }
}
