import {clipDuration, confirmedDrop, cueFor, keepMoment, canStartMoment, extendForConfirmedDrop, pendingDropCue, captureHudFresh} from './aftermovie_moments.mjs';
import {collect, recorderFor, renderAftermovie} from './aftermovie_export.mjs';

const sheet = document.createElement('link');
sheet.rel = 'stylesheet'; sheet.href = new URL('./aftermovie.css', import.meta.url);
document.head.append(sheet);
const box = document.createElement('div');
box.id = 'aftermovie';
box.innerHTML = `
<button id="am-toggle" type="button" aria-controls="am-panel" aria-expanded="false">Aftermovie</button>
<section id="am-panel" aria-labelledby="am-title" hidden>
  <button id="am-close" type="button" aria-label="Fechar painel Aftermovie">✕</button>
  <h2 id="am-title">Aftermovie do set</h2>
  <p>Guarda até três dos melhores drops e viradas. Na hora de compartilhar, escolha <strong>esta aba do Festival</strong>.</p>
  <label><input type="checkbox" id="am-with-audio"> Gravar uma entrada de áudio (loopback do VirtualDJ)</label>
  <div id="am-audio-settings" hidden>
    <button id="am-sound-list" type="button">Listar entradas</button>
    <select id="am-sound-device" aria-label="Entrada de áudio"><option value="">Selecione a entrada de loopback</option></select>
    <p>Escolha o retorno do mixer, Stereo Mix ou cabo virtual. A aba não recebe o som do VirtualDJ pelo Bridge.</p>
  </div>
  <p>Alt + Shift + M encerra a captura. O material fica só nesta aba até você baixar.</p>
  <div class="am-actions">
    <button id="am-start" type="button">Iniciar captura</button>
    <button id="am-export" type="button" disabled>Montar vídeo em 1080p</button>
    <button id="am-cancel" type="button" hidden>Cancelar montagem</button>
  </div>
  <p id="am-status" role="status">Nenhum trecho gravado.</p>
  <div id="am-downloads"></div>
</section>`;
document.body.append(box);
const $ = id => box.querySelector('#' + id);
const text = string => { $('am-status').textContent = string; };
const toggle = $('am-toggle');
let capture = null, active = null, job = null, finishing = null, busy = false;
let moments = [], previous = null, epoch = 0, lastCueAt = -Infinity, pendingDropAt = -Infinity, startAt, timer = 0;
let urls = [];
let lastHudTick = 0, resyncHud = false;

function panel(open) {
  $('am-panel').hidden = !open;
  toggle.setAttribute('aria-expanded', String(open));
}
toggle.addEventListener('click', () => panel($('am-panel').hidden));
$('am-close').addEventListener('click', () => panel(false));
$('am-with-audio').addEventListener('change', () => {
  $('am-audio-settings').hidden = !$('am-with-audio').checked;
});

const stopTracks = stream => stream?.getTracks().forEach(track => track.stop());
const media = navigator.mediaDevices;
const handle = globalThis.crypto?.randomUUID?.();
const verifiedTab = !!(handle && media?.setCaptureHandleConfig);
if (verifiedTab) {
  try { media.setCaptureHandleConfig({handle, exposeOrigin: false, permittedOrigins: [location.origin]}); }
  catch (_) {}
}

$('am-sound-list').addEventListener('click', async () => {
  let probe;
  try {
    // Request audio permission only on this explicit click. The test
    // input is closed immediately and is never recorded or played.
    probe = await media.getUserMedia({audio: true, video: false});
    const devices = await media.enumerateDevices();
    const select = $('am-sound-device');
    select.length = 1;
    for (const d of devices) {
      if (d.kind !== 'audioinput' || !d.deviceId || ['default','communications'].includes(d.deviceId)) continue;
      select.add(new Option(d.label || 'Entrada sem nome', d.deviceId));
    }
    text(select.length > 1 ? 'Escolha a entrada de loopback.' : 'Nenhum dispositivo de áudio foi listado.');
  } catch (_) { text('O navegador não liberou a lista de entradas de áudio.'); }
  finally { stopTracks(probe); }
});

function setButtons() {
  $('am-export').disabled = busy || !!capture || !!job || !moments.length;
  $('am-start').disabled = busy || !!capture || !!job;
  $('am-cancel').hidden = !job;
}
function resetLinks() {
  urls.forEach(URL.revokeObjectURL);
  urls = [];
  $('am-downloads').replaceChildren();
}
function download(blob, name, label) {
  const link = document.createElement('a');
  const url = URL.createObjectURL(blob);
  urls.push(url);
  link.href = url; link.download = name + (blob.type.includes('mp4') ? '.mp4' : '.webm');
  link.textContent = label;
  $('am-downloads').append(link);
}
function renderClips() {
  resetLinks();
  moments.forEach((clip, i) =>
    download(clip.blob, `festival-trecho-${i + 1}`, `Baixar trecho ${i + 1} · ${clip.drop ? 'drop' : clip.kind} · ${Math.round(clip.duration / 1000)} s`));
}

function finishClip(discard = false) {
  if (!active) return finishing || Promise.resolve();
  const clip = active;
  active = null;
  clip.duration = performance.now() - clip.started;
  if (clip.recorder.state !== 'inactive') clip.recorder.stop();
  finishing = clip.finished.then(blob => {
    if (!discard && blob.size && clip.duration >= 1800 && clip.epoch === epoch) {
      const {started, duration, peak, startEnergy, drop, kind, shots, audio} = clip;
      moments = keepMoment(moments, {started, duration, peak, startEnergy, drop, kind, shots, audio, blob});
    }
  }).catch(() => { if (clip.epoch === epoch) text('Um trecho não pôde ser gravado.'); }).finally(() => { finishing = null; });
  return finishing;
}

async function stopCapture(note = '') {
  if (!capture) return;
  const stream = capture;
  capture = null;
  busy = true;
  setButtons();
  clearInterval(timer);
  try { await finishClip(document.hidden || !captureHudFresh(window.__festivalLastHudAt, performance.now(), lastHudTick)); }
  finally {
    stopTracks(stream);
    document.body.classList.remove('am-capture');
    busy = false;
    renderClips();
    panel(true);
    setButtons();
    text(note || (moments.length ? `${moments.length} trecho(s) escolhido(s). Monte o aftermovie ou baixe cada trecho.`
      : 'Nenhum trecho aproveitável. Deixe a captura ativa até um drop ou pico de energia.'));
  }
}

function trackHud() {
  if (!capture || document.hidden) return;
  const hud = window.__festivalLastHud;
  const now = performance.now();
  const fresh = captureHudFresh(window.__festivalLastHudAt, now, lastHudTick);
  lastHudTick = now;
  try {
    if (!hud || !fresh) {
      // Never rank stale energy or a frozen image as a highlight.
      pendingDropAt = -Infinity;
      resyncHud = true;
      if (active) void finishClip(true);
      return;
    }
    if (resyncHud) {
      // The first fresh sample is a baseline, not a replayed drop edge.
      previous = hud;
      resyncHud = false;
      lastCueAt = -Infinity;
      return;
    }
    const live = hud.playing && !hud.silence && !(hud.silence_stage >= 2);
    const edge = confirmedDrop(hud, previous);
    if (!live) pendingDropAt = -Infinity;
    // Mark/extend the in-flight clip before deciding that it has expired.
    // On a late drop there may be only one HUD sample at exactly the cutoff.
    if (active && edge && now < active.started + 14000) {
      active.drop = true;
      active.end = extendForConfirmedDrop(active.started, active.end, now, hud);
    } else if (edge) {
      pendingDropAt = now;
    }
    if (active && now >= active.end) void finishClip();
    const dueDrop = pendingDropCue(pendingDropAt, now, live);
    // While MediaRecorder finalizes the last clip, retain a fresh confirmed
    // edge briefly; do not replay a stale cue after a pause or tab change.
    const cue = dueDrop ? 'drop' : cueFor(hud, previous, now - startAt > 12000 && !moments.length);
    if (!active && !finishing && canStartMoment(cue, now - lastCueAt)) {
      lastCueAt = now;
      pendingDropAt = -Infinity;
      const recorder = recorderFor(capture);
      const finished = collect(recorder);
      finished.catch(() => {});
      recorder.start();
      active = {
        started: now, end: now + clipDuration(hud, cue), recorder, finished, epoch,
        kind: cue, drop: cue === 'drop', shots: new Set(), startEnergy: Number(hud.energy) || 0,
        peak: 0, audio: capture.getAudioTracks().length > 0
      };
      recorder.addEventListener('error', () => void stopCapture('O navegador interrompeu o gravador.'));
    }
    if (active) {
      active.peak = Math.max(active.peak, Number(hud.energy) || 0);
      active.drop ||= edge;
      if (active.shots.size < 8) {
        const match = /câmera diretor:\s*([^·|\n]+)/i.exec(hud.extra || '');
        if (match) active.shots.add(match[1].trim());
      }
    }
  } catch (error) { void stopCapture(error.message); }
  previous = hud;
}

$('am-start').addEventListener('click', async () => {
  if (capture || busy || job) return;
  if (!verifiedTab || !media?.getDisplayMedia || typeof MediaRecorder === 'undefined') {
    text('Para compartilhar só esta aba, use Chrome ou Edge atualizado no PC.');
    return;
  }
  const deviceId = $('am-with-audio').checked ? $('am-sound-device').value : null;
  if (deviceId === '') {
    text('Selecione a entrada de loopback ou desmarque a gravação de áudio.');
    return;
  }
  busy = true; setButtons();
  let display, audio;
  try {
    display = await media.getDisplayMedia({
      video: {displaySurface: 'browser', width: {ideal: 1920, max: 1920}, height: {ideal: 1080, max: 1080}, frameRate: {ideal: 30, max: 30}},
      audio: false, preferCurrentTab: true, monitorTypeSurfaces: 'exclude', surfaceSwitching: 'exclude', selfBrowserSurface: 'include'
    });
    const track = display.getVideoTracks()[0];
    if (track?.getCaptureHandle?.()?.handle !== handle) throw Error('Selecione esta aba do Festival, não uma janela, tela ou outra aba.');
    if (deviceId) {
      audio = await media.getUserMedia({video: false, audio: {
        deviceId: {exact: deviceId}, echoCancellation: false, noiseSuppression: false, autoGainControl: false
      }});
    }
    const stream = new MediaStream([...display.getVideoTracks(), ...(audio?.getAudioTracks() || [])]);
    if (track.readyState !== 'live' || document.hidden) throw Error('Abra a aba do Festival para iniciar a captura.');
    // Probe codec before removing the panel, and before discarding previous results.
    recorderFor(stream);
    capture = stream;
    stream.getTracks().forEach(t => t.addEventListener('ended', () => void stopCapture(), {once: true}));
    track.addEventListener('capturehandlechange', () => {
      if (track.getCaptureHandle()?.handle !== handle) {
        void finishClip(true);
        void stopCapture('A aba compartilhada mudou. A captura foi encerrada.');
      }
    });
    epoch++; moments = []; previous = window.__festivalLastHud || null; lastCueAt = -Infinity; pendingDropAt = -Infinity;
    resetLinks();
    panel(false);
    document.body.classList.add('am-capture');
    startAt = performance.now();
    lastHudTick = startAt; resyncHud = !captureHudFresh(window.__festivalLastHudAt, startAt, startAt);
    timer = setInterval(trackHud, 80);
  } catch (err) {
    stopTracks(display); stopTracks(audio);
    text(err.name === 'NotAllowedError' ? 'Captura não autorizada.' : err.message);
  } finally { busy = false; setButtons(); }
});

$('am-export').addEventListener('click', async () => {
  if (!moments.length || busy || capture || job) return;
  job = new AbortController();
  setButtons();
  try {
    const blob = await renderAftermovie(moments, job.signal, (i, n) => text(`Montando ${i}/${n} em 1080p. Mantenha esta aba aberta.`));
    if (!blob.size) throw Error('O navegador retornou um vídeo vazio.');
    renderClips();
    download(blob, 'festival-aftermovie', 'Baixar aftermovie');
    text(`Vídeo 1080p pronto ${blob.type.includes('mp4') ? '(MP4)' : '(WebM)'}${moments.some(m => m.audio) ? '.' : ', sem áudio.'}`);
  } catch (err) { text(job.signal.aborted ? 'Montagem cancelada. Os trechos continuam disponíveis.' : err.message); }
  finally { job = null; setButtons(); }
});
$('am-cancel').addEventListener('click', () => job?.abort());
document.addEventListener('visibilitychange', () => {
  if (document.hidden) { void stopCapture('A captura foi encerrada quando esta aba saiu de foco.'); job?.abort(); }
});
window.addEventListener('pagehide', () => { clearInterval(timer); stopTracks(capture); job?.abort(); resetLinks(); });
window.addEventListener('keydown', event => {
  if (event.code !== 'KeyM' || !event.altKey || !event.shiftKey || event.repeat || !capture) return;
  event.preventDefault();
  void stopCapture();
});
