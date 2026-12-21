export const CAPACITY = 24;
export const CHAT_MS = 13_000;

export class TikTokCrowd {
  #slots = Array(CAPACITY).fill(null);
  #byKey = new Map();
  #dirty = false;
  #cursor = 0;
  #expiry = Infinity;
  #revision = 0;

  constructor(now = () => performance.now()) { this.now = now; }

  get slots() { return this.#slots; }
  get count() { return this.#byKey.size; }

  #remove(i) {
    const viewer = this.#slots[i];
    if (!viewer) return;
    this.#byKey.delete(viewer.key);
    this.#slots[i] = null;
    this.#dirty = true;
  }

  #expire(now) {
    if (now < this.#expiry) return;
    this.#expiry = Infinity;
    for (let i = 0; i < CAPACITY; i++) {
      const viewer = this.#slots[i];
      if (!viewer) continue;
      if (viewer.until <= now) this.#remove(i);
      else this.#expiry = Math.min(this.#expiry, viewer.until);
    }
  }

  clear() {
    for (let i = 0; i < CAPACITY; i++) this.#remove(i);
    this.#cursor = 0;
    this.#expiry = Infinity;
  }

  accept(event) {
    const { key, name, kind, strength } = event ?? {};
    if (typeof key !== 'string' || !key || key.length > 160 ||
        typeof name !== 'string' || !name || name.length > 80 ||
        (kind !== 'chat' && kind !== 'gift')) return -1;
    const now = this.now();
    this.#expire(now);
    const power = kind === 'chat' ? 1 : Math.max(1, Math.min(3, Math.round(Number(strength) || 1)));
    const until = now + (kind === 'gift' ? 19_000 + power * 3_000 : CHAT_MS);
    let i = this.#byKey.get(key);
    if (i !== undefined) {
      const old = this.#slots[i];
      if (old.kind === 'gift' && kind === 'chat') return i;
      if (old.kind === 'chat' && kind === 'chat' && now - old.at < 2200) return i;
      const powerNow = kind === 'gift' ? Math.max(power, old.strength) : power;
      this.#slots[i] = { key, name, kind, strength: powerNow, at: now, rev: ++this.#revision, until: Math.max(until, old.until) };
    } else {
      i = -1;
      for (let step = 0; step < CAPACITY; step++) {
        const k = (this.#cursor + step) % CAPACITY;
        if (!this.#slots[k]) { i = k; break; }
      }
      if (i < 0) {
        // A burst never replaces a fresh chat avatar on every message, and
        // chat cannot evict gifts. A gift can take the oldest chat slot.
        let earliest = Infinity;
        for (let k = 0; k < CAPACITY; k++) {
          const other = this.#slots[k];
          if (other.kind === 'gift' && (kind === 'chat' || other.strength > power || now - other.at < 3500)) continue;
          if (kind === 'chat' && now - other.at < 6000) continue;
          const weight = other.until + (other.kind === 'gift' ? 100_000 : 0);
          if (weight < earliest) { earliest = weight; i = k; }
        }
        if (i < 0) return -1;
        this.#remove(i);
      }
      this.#cursor = (i + 1) % CAPACITY;
      this.#byKey.set(key, i);
      this.#slots[i] = { key, name, kind, strength: power, at: now, rev: ++this.#revision, until };
    }
    this.#expiry = Math.min(this.#expiry, this.#slots[i].until);
    this.#dirty = true;
    return i;
  }

  // Called from Wasm, not an additional frame or timer loop.
  next() {
    this.#expire(this.now());
    if (!this.#dirty) return '';
    this.#dirty = false;
    return JSON.stringify(this.#slots.flatMap((v, slot) =>
      v ? [{ slot, kind: v.kind, strength: v.strength, rev: v.rev }] : []));
  }
}
