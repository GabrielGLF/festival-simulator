// Routes the provider's gift metadata, not a conversion to money.
export const GIFT_SCREEN_MIN = 100;
export const GIFT_DRONE_MIN = 1000;
const LIMIT = 1_000_000_000;
const expires = { screen: 40_000, drone: 55_000 };
const cooldown = { screen: 14_000, drone: 50_000 };
const GAP = 6000;

export function giftVenue(weight) {
  if (!Number.isSafeInteger(weight) || weight < GIFT_SCREEN_MIN || weight > LIMIT) return 'crowd';
  return weight >= GIFT_DRONE_MIN ? 'drone' : 'screen';
}

export class TikTokGiftCues {
  #waiting = { screen: null, drone: null };
  #cool = { screen: 0, drone: 0 };
  #gap = 0;
  #commentCool = 0;

  constructor(now = () => performance.now()) { this.now = now; }

  request(event) {
    if (event?.kind !== 'gift') return 'ignore';
    const venue = giftVenue(event.giftWeight);
    if (venue === 'crowd' || typeof event.name !== 'string' ||
        !/^@[A-Za-z0-9_][A-Za-z0-9_.]{0,47}$/.test(event.name)) return 'crowd';
    const at = this.now();
    const held = this.#waiting[venue];
    // Exactly one pending request per effect. Prefer a stronger gift and
    // don't light an effect ages after the viewer sent it.
    if (!held || held.until <= at || held.weight <= event.giftWeight) {
      this.#waiting[venue] = { text: event.name.slice(0, 19), weight: event.giftWeight, until: at + expires[venue] };
    }
    return venue;
  }

  take(venue) {
    if (venue !== 'screen' && venue !== 'drone') return '';
    const at = this.now();
    const held = this.#waiting[venue];
    if (!held) return '';
    if (held.until <= at) {
      this.#waiting[venue] = null;
      return '';
    }
    if (at < this.#gap || at < this.#cool[venue]) return '';
    this.#waiting[venue] = null;
    this.#cool[venue] = at + cooldown[venue];
    this.#gap = at + GAP;
    return held.text;
  }

  takeScreenComment(getSafeText) {
    const at = this.now();
    if (this.#waiting.screen?.until > at || at < this.#gap || at < this.#cool.screen || at < this.#commentCool) return '';
    const safeText = getSafeText();
    if (!safeText) return '';
    this.#commentCool = at + 23_000;
    this.#gap = at + GAP;
    return safeText;
  }

  clear(resetCooldowns = false) {
    this.#waiting.screen = this.#waiting.drone = null;
    if (resetCooldowns) {
      this.#cool.screen = this.#cool.drone = this.#gap = this.#commentCool = 0;
    }
  }
}
