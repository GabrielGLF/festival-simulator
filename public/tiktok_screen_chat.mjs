// Never forward
// arbitrary chat: only known short reactions pass, after normalizing accents.
const PHRASES = new Set([
  'AMEI', 'ARRASOU', 'BORA', 'BORA DJ', 'BORA FESTIVAL', 'BOA NOITE', 'BOA TARDE', 'BOM DIA', 'BRABO', 'BRABO DEMAIS',
  'DA HORA', 'DANCA MUITO', 'E ISSO', 'EU TO AQUI', 'FESTIVAL LINDO', 'FICOU INSANO', 'FICOU TOP',
  'HOJE TEM', 'INSANO', 'ISSO AI', 'LINDA ESSA LIVE', 'LINDO DEMAIS', 'LIVE BOA', 'MANDA MAIS',
  'MELHOR FESTIVAL', 'MONSTRO', 'MUITO BOM', 'MUITO LINDO', 'O DROP VEIO', 'OI', 'OLA', 'PALCO LINDO',
  'PEDRADA', 'PERFEITO', 'QUE DROP', 'QUE FESTIVAL', 'QUE LIVE', 'QUE LUZES', 'QUE PEDRADA',
  'QUE SET', 'QUE TOP', 'QUE SHOW', 'QUE SOM', 'QUERO MAIS', 'SALVE', 'SALVE DJ', 'SHOW', 'SHOW DEMAIS',
  'SOM PESADO', 'TA BONITO', 'TA INSANO', 'TA LINDO', 'TA TOP', 'TO CURTINDO', 'TO DANCANDO', 'TO NA PISTA',
  'TOP', 'TOP DEMAIS', 'VAI DJ', 'VAMO', 'VAMO DJ', 'VAMOS', 'VEM DROP', 'VIBE BOA',
]);
const MAX_MESSAGE = 24;
export const COMMENT_CHANCE = .25;

export function screenComment(raw) {
  if (typeof raw !== 'string' || !raw || raw.length > 64 ||
      !/^[a-zà-ÿ .!?]+$/iu.test(raw)) return '';
  const val = raw.normalize('NFD').replace(/[\u0300-\u036f]/g, '').trim().toUpperCase()
    .replace(/ +/g, ' ').replace(/\s+([.!?])/g, '$1');
  const m = /^([A-Z ]+)([.!?]{0,3})$/.exec(val);
  if (!m || !PHRASES.has(m[1]) || val.length > MAX_MESSAGE) return '';
  return val;
}

export class ScreenChatSample {
  #pending = null;
  #viewers = new Map();

  constructor(now = () => performance.now(), random = Math.random) {
    this.now = now;
    this.random = random;
  }

  request(event, preview = false) {
    if (event?.kind !== 'chat' || typeof event.screenText !== 'string' ||
        !/^@[A-Za-z0-9_][A-Za-z0-9_.]{0,47}$/.test(event.name ?? '')) return false;
    const body = screenComment(event.screenText);
    if (!body) return false;
    const now = this.now();
    if (this.#pending && now < this.#pending.until) return false;
    const viewer = event.name.toLowerCase();
    if (!preview && ((this.#viewers.get(viewer) ?? -Infinity) + 45_000 > now ||
        this.random() >= COMMENT_CHANCE)) return false;
    this.#viewers.delete(viewer);
    this.#viewers.set(viewer, now);
    if (this.#viewers.size > 64) this.#viewers.delete(this.#viewers.keys().next().value);
    this.#pending = {text:'C|' + event.name.slice(0, 19) + '|' + body, until:now + 28_000};
    return true;
  }

  take() {
    const value = this.#pending;
    this.#pending = null;
    return value && value.until > this.now() ? value.text : '';
  }

  clear() { this.#pending = null; }
}
