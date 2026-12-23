// Ranking has no dependency on capture, rendering or DOM.
export const MAX_MOMENTS = 3;
const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, Number(v) || 0));

export function confirmedDrop(hud, previous) {
  if (!hud?.playing || hud.silence || hud.silence_stage >= 2) return false;
  if (Number.isSafeInteger(hud.drops)) {
    return Number.isSafeInteger(previous?.drops) && hud.drops > previous.drops;
  }
  // Rolling deployment compatibility: old HUDs don't have a director serial.
  return !!(hud.drop || hud.state === 'DROP') && !(previous?.drop || previous?.state === 'DROP');
}

export function cueFor(hud, previous, allowGroove = false) {
  if (!hud?.playing || hud.silence || hud.silence_stage >= 2) return '';
  const n = hud.countdown ?? hud.beats_to_drop;
  const drop = hud.drop || hud.state === 'DROP';
  if (confirmedDrop(hud, previous)) return 'drop';
  if (!drop && n != null && n > 0 && n <= 7) return 'buildup';
  const rising = hud.energy - (previous?.energy ?? 100);
  if (!drop && hud.state === 'HIGH_ENERGY' && previous?.state !== 'HIGH_ENERGY') return 'virada';
  if (!drop && hud.energy >= 72 && (rising >= 18 || allowGroove)) return 'pico';
  return '';
}

export function scoreMoment(moment) {
  const peak = clamp(moment.peak, 0, 100);
  const rise = clamp(peak - moment.startEnergy, 0, 100);
  return (moment.drop ? 140 : moment.kind === 'virada' ? 30 : 0)
    + peak * .58 + rise * .37 + Math.min(4, moment.shots.size) * 5;
}

// Camera labels are stable human-readable cues from the original show.
// Treat left/right variants of the same framing as related subjects.
function shotFamily(label) {
  const s = String(label).normalize('NFD').replace(/\p{Diacritic}/gu, '').toLowerCase().trim();
  if (/^fpv/.test(s)) return 'fpv';
  if (/drone/.test(s)) return 'drone';
  if (/cabine/.test(s)) return 'booth';
  if (/^(pista|sobre a multidao)/.test(s)) return 'crowd';
  if (/^(aere|crane|grua)/.test(s)) return 'aerial';
  if (/^(orbita|lateral)/.test(s)) return 'side';
  if (/^frontal/.test(s)) return 'front';
  if (/^hero/.test(s)) return 'hero';
  return s;
}

function similarity(a, b) {
  const sa = new Set([...a.shots].map(shotFamily).filter(Boolean));
  const sb = new Set([...b.shots].map(shotFamily).filter(Boolean));
  if (!sa.size || !sb.size) return 0; // No camera metadata is not evidence of repetition.
  let shared = 0;
  for (const family of sa) if (sb.has(family)) shared++;
  return shared / (sa.size + sb.size - shared);
}

function editorialValue(clips) {
  let value = clips.reduce((sum, c) => sum + c.score, 0);
  for (let i = 0; i < clips.length; i++) {
    for (let j = i + 1; j < clips.length; j++) {
      const a = clips[i], b = clips[j];
      // Prefer different visual subjects and moments across the set. These
      // are soft penalties: a truly stronger highlight still wins.
      value -= 26 * similarity(a, b);
      value -= 14 * (1 - clamp(Math.abs(a.started - b.started) / 45000, 0, 1));
    }
  }
  return value;
}

export function keepMoment(moments, moment) {
  const ranked = [...moments, {...moment, score: scoreMoment(moment)}]
    .sort((a, b) => Number(!!b.drop) - Number(!!a.drop) || b.score - a.score || a.started - b.started);
  if (ranked.length <= MAX_MOMENTS) return ranked;

  // There are at most four clips (three retained + one just finished).
  // Keep the strongest one, preserve the largest possible number of real
  // drops, then select complementary frames. No extra recordings or buffer.
  let best = null, bestDrops = -1, bestValue = -Infinity;
  for (let i = ranked.length - 1; i >= 1; i--) {
    const candidate = ranked.filter((_, index) => index !== i);
    const drops = candidate.filter(c => c.drop).length;
    const value = editorialValue(candidate);
    if (drops > bestDrops || (drops === bestDrops && value > bestValue)) {
      best = candidate;
      bestDrops = drops;
      bestValue = value;
    }
  }
  return best;
}

export function clipDuration(hud, kind) {
  const beat = 60000 / clamp(hud.bpm || 128, 70, 200);
  const pre = kind === 'buildup' ? clamp(hud.countdown ?? hud.beats_to_drop, 0, 7) : 0;
  return clamp((pre + 16) * beat, 6500, 14000);
}


// A false prediction must not consume the opportunity to record an actual
// drop. Only a director-confirmed edge bypasses the ordinary clip cooldown.
export function canStartMoment(cue, elapsedSinceStart) {
  return !!cue && (cue === 'drop' || elapsedSinceStart > 15500);
}

// A late confirmed impact should have a musical tail rather than ending at
// the predicted marker. Preserve the same 14-second maximum capture length.
export function extendForConfirmedDrop(started, end, now, hud) {
  return Math.max(end, Math.min(started + 14000, now + clipDuration(hud, 'drop')));
}

export function pendingDropCue(pendingAt, now, playing) {
  return playing && Number.isFinite(pendingAt) && now - pendingAt >= 0
    && now - pendingAt <= 750;
}

// A clip with a frozen renderer or a suspended timer is not a highlight.
// The renderer sends a new HUD at ~20 Hz; tolerate brief frame stalls.
export function captureHudFresh(hudAt, now, lastTick) {
  return Number.isFinite(hudAt) && Number.isFinite(now) && Number.isFinite(lastTick)
    && now - hudAt >= 0 && now - hudAt <= 1250
    && now - lastTick >= 0 && now - lastTick <= 1250;
}
