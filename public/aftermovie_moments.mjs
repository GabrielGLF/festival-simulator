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

export function keepMoment(moments, moment) {
  return [...moments, {...moment, score: scoreMoment(moment)}]
    .sort((a, b) => b.score - a.score || a.started - b.started)
    .slice(0, MAX_MOMENTS);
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
