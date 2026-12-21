import { TikTokLiveSource } from './tiktok_live_events.mjs';
import { TikTokCrowd, CAPACITY } from './tiktok_crowd_slots.mjs';

const $ = id => document.getElementById(id);
const crowd = new TikTokCrowd();
const toggle = $('tt-toggle');
const panel = $('tt-panel');
const status = $('tt-status');
const connect = $('tt-connect');
const demo = $('tt-demo');
const names = $('tt-names');
const count = $('tt-count');
let active = false;
let realEvent = false;
let demoGeneration = 0;
let demoHandles = [];
let countFrame = 0;
let latest = [];
const labels = Array.from({length: CAPACITY}, () => {
  const el = document.createElement('span');
  el.className = 'tt-tag';
  el.hidden = true;
  $('tt-labels').append(el);
  return el;
});

const hide = () => { for (const el of labels) if (!el.hidden) el.hidden = true; };
const updateCount = () => {
  if (countFrame) return;
  countFrame = requestAnimationFrame(() => {
    countFrame = 0;
    const n = crowd.count;
    count.textContent = n ? n + (n === 1 ? ' pessoa na plateia' : ' pessoas na plateia') : 'Ninguém na plateia da live ainda';
  });
};
const present = event => {
  const slot = crowd.accept(event);
  if (slot < 0) return;
  const viewer = crowd.slots[slot];
  const el = labels[slot];
  const label = (viewer.kind === 'gift' ? '✦ ' : '') + viewer.name;
  // Never render comments, remote images or HTML from livestream traffic.
  if (el.textContent !== label) el.textContent = label;
  if (el.dataset.kind !== viewer.kind) el.dataset.kind = viewer.kind;
  updateCount();
};
const setState = (state, line) => {
  if (toggle.dataset.state !== state) toggle.dataset.state = state;
  if (status.textContent !== line) status.textContent = line;
};
const clearCrowd = () => {
  crowd.clear();
  latest = [];
  hide();
  updateCount();
};
const stopDemo = () => {
  demoGeneration++;
  for (const timer of demoHandles) clearTimeout(timer);
  demoHandles = [];
};
const source = new TikTokLiveSource({
  onEvent(event) {
    if (!active) return;
    if (!realEvent) {
      realEvent = true;
      setState('live', 'Recebendo chat e presentes da live.');
    }
    present(event);
  },
  onStatus({state}) {
    if (!active) return;
    if (state === 'connected') {
      realEvent = false;
      setState('connected', 'TikFinity conectado. Aguardando chat ou presente da live.');
    } else if (state === 'retrying') {
      setState('retrying', 'Sem conexão com o TikFinity. Abra o app e, se o navegador pedir, permita o acesso ao seu PC. Tentando de novo…');
    } else if (state === 'connecting') {
      setState('connecting', 'Procurando TikFinity neste PC…');
    }
  }
});
function setPanel(show) {
  panel.hidden = !show;
  toggle.setAttribute('aria-expanded', String(show));
  if (show) $('tt-close').focus({preventScroll: true});
  else toggle.focus({preventScroll: true});
}
toggle.addEventListener('click', () => setPanel(panel.hidden));
$('tt-close').addEventListener('click', () => setPanel(false));
panel.addEventListener('keydown', event => {
  if (event.key === 'Escape') { event.preventDefault(); setPanel(false); }
});
function setActive(next) {
  if (active === next) return;
  active = next;
  try { sessionStorage.setItem('festivalTikTokEnabled', active ? '1' : '0'); } catch (_) {}
  if (active) {
    stopDemo();
    clearCrowd();
    connect.textContent = 'Desconectar';
    demo.disabled = true;
    setState('connecting', 'Procurando TikFinity neste PC…');
    source.start();
  } else {
    source.stop();
    clearCrowd();
    connect.textContent = 'Conectar ao TikFinity';
    demo.disabled = false;
    setState('off', 'Desconectado. O show continua normalmente.');
  }
}
connect.addEventListener('click', () => setActive(!active));
const sample = [
  {key:'preview1', name:'@demo_lua', kind:'chat', strength:1},
  {key:'preview2', name:'@demo_nova', kind:'gift', strength:3},
  {key:'preview3', name:'@demo_orbita', kind:'chat', strength:1},
  {key:'preview4', name:'@demo_solar', kind:'gift', strength:1},
  {key:'preview5', name:'@demo_astra', kind:'chat', strength:1},
  {key:'preview6', name:'@demo_aurora', kind:'chat', strength:1}
];
demo.addEventListener('click', () => {
  if (active) return;
  stopDemo();
  clearCrowd();
  setState('demo', 'Prévia local: nomes fictícios. Nenhuma live foi conectada.');
  const generation = demoGeneration;
  sample.forEach((event, i) => {
    demoHandles.push(setTimeout(() => {
      if (generation === demoGeneration && !active) present(event);
    }, i * 220));
  });
  demoHandles.push(setTimeout(() => {
    if (generation === demoGeneration && !active) {
      clearCrowd();
      setState('off', 'Prévia encerrada. Conecte ao TikFinity quando quiser.');
    }
  }, 30_000));
  setPanel(false);
});

function paint() {
  if (!names.checked || document.hidden || !crowd.count) { hide(); return; }
  const points = latest.filter(p => p && p.visible && Number.isInteger(p.slot) &&
    p.slot >= 0 && p.slot < CAPACITY && crowd.slots[p.slot] &&
    Number.isFinite(p.x) && p.x > 0.04 && p.x < 0.96 &&
    Number.isFinite(p.y) && p.y > 0.07 && p.y < 0.94);
  points.sort((a,b) => Number(crowd.slots[b.slot].kind === 'gift') -
    Number(crowd.slots[a.slot].kind === 'gift') || b.y - a.y);
  const shown = [], selected = new Set();
  const dx = Math.max(.072, Math.min(.25, 122 / window.innerWidth));
  const dy = Math.max(.039, Math.min(.14, 32 / window.innerHeight));
  for (const point of points) {
    if (shown.length >= (window.innerWidth < 650 ? 5 : 9)) break;
    if (selected.has(point.slot) || shown.some(p => Math.abs(p.x-point.x)<dx && Math.abs(p.y-point.y)<dy)) continue;
    shown.push(point);
    selected.add(point.slot);
    const el = labels[point.slot];
    const left = (point.x * 100).toFixed(2) + '%';
    const top = (point.y * 100).toFixed(2) + '%';
    if (el.style.left !== left) el.style.left = left;
    if (el.style.top !== top) el.style.top = top;
    if (el.hidden) el.hidden = false;
  }
  for (let i=0; i<CAPACITY; i++) if (!selected.has(i) && !labels[i].hidden) labels[i].hidden = true;
}
names.addEventListener('change', paint);
document.addEventListener('visibilitychange', () => { if (document.hidden) hide(); });
window.__festivalTikTokSceneNext = () => {
  const next = crowd.next();
  if (next) {
    if (!crowd.count) hide();
    updateCount();
  }
  return next;
};
window.__festivalTikTokSceneLabels = json => {
  try {
    const next = JSON.parse(json);
    if (!Array.isArray(next) || next.length > CAPACITY) return;
    latest = next;
    paint();
  } catch (_) {}
};

// Reconnect only if this tab explicitly enabled the local source, including after F5.
try { if (sessionStorage.getItem('festivalTikTokEnabled') === '1') setActive(true); } catch (_) {}
