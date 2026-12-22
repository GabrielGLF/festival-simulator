export function recorderFor(stream, preferMp4 = false) {
  const hasAudio = stream.getAudioTracks().length > 0;
  const mp4 = hasAudio ? 'video/mp4;codecs=avc1.420034,mp4a.40.2' : 'video/mp4;codecs=avc1.420034';
  const vp8 = hasAudio ? 'video/webm;codecs=vp8,opus' : 'video/webm;codecs=vp8';
  const vp9 = hasAudio ? 'video/webm;codecs=vp9,opus' : 'video/webm;codecs=vp9';
  const compatibleMp4 = hasAudio ? 'video/mp4;codecs=avc1,mp4a.40.2' : 'video/mp4;codecs=avc1';
  // A bare video/mp4 may carry VP9/Opus on Chromium. Prefer an honest
  // WebM fallback instead of an MP4 likely to be rejected on upload.
  const candidates = preferMp4 ? [mp4, compatibleMp4, vp9, vp8, 'video/webm'] : [vp8, 'video/webm', mp4, compatibleMp4];
  for (const mimeType of candidates) {
    if (!MediaRecorder.isTypeSupported(mimeType)) continue;
    try { return new MediaRecorder(stream, {mimeType, videoBitsPerSecond: 8_000_000, audioBitsPerSecond: 192_000}); }
    catch (_) {}
  }
  throw Error('Seu navegador não tem um gravador de vídeo compatível.');
}

export function collect(recorder) {
  const chunks = [];
  const finished = new Promise((resolve, reject) => {
    recorder.ondataavailable = ({data}) => { if (data.size) chunks.push(data); };
    recorder.onstop = () => resolve(new Blob(chunks, {type: recorder.mimeType || chunks[0]?.type}));
    recorder.onerror = (e) => reject(e.error || Error('O gravador parou.'));
  });
  return finished;
}

function load(video, url) {
  return new Promise((resolve, reject) => {
    const done = (err) => {
      clearTimeout(timer);
      video.onloadeddata = video.onerror = null;
      err ? reject(err) : resolve();
    };
    const timer = setTimeout(() => done(Error('Tempo esgotado ao abrir um trecho.')), 6000);
    video.onloadeddata = () => done();
    video.onerror = () => done(Error('Um trecho não pôde ser aberto.'));
    video.src = url;
    video.load();
  });
}

function paint(ctx, video, elapsed, duration, first) {
  const {width: w, height: h} = ctx.canvas;
  const fit = Math.min(w / video.videoWidth, h / video.videoHeight);
  const vw = video.videoWidth * fit, vh = video.videoHeight * fit;
  ctx.fillStyle = '#080615';
  ctx.fillRect(0, 0, w, h);
  ctx.globalAlpha = Math.max(0, Math.min(1, elapsed / .22, (duration - elapsed) / .22));
  ctx.drawImage(video, (w-vw)/2, (h-vh)/2, vw, vh);
  ctx.globalAlpha = 1;
  if (first && elapsed < 1.8) {
    ctx.globalAlpha = Math.min(1, elapsed / .25, (1.8 - elapsed) / .45);
    ctx.fillStyle = '#060414bf'; ctx.fillRect(54, h-150, 412, 92);
    ctx.fillStyle = '#24e5ff'; ctx.fillRect(54, h-150, 5, 92);
    ctx.fillStyle = '#fff'; ctx.font = 'bold 31px system-ui'; ctx.fillText('FESTIVAL SIMULATOR', 76, h-105);
    ctx.fillStyle = '#bdaef0'; ctx.font = '20px system-ui'; ctx.fillText('AFTERMOVIE  /  MELHORES MOMENTOS', 76, h-75);
    ctx.globalAlpha = 1;
  }
}

export async function renderAftermovie(moments, signal, onProgress = () => {}) {
  if (!moments.length) throw Error('Não há trechos para exportar.');
  const audio = moments.some(m => m.audio) ? new AudioContext() : null;
  const canvas = document.createElement('canvas');
  canvas.width = 1920; canvas.height = 1080;
  const ctx = canvas.getContext('2d', {alpha: false});
  const stream = canvas.captureStream(30);
  const mix = audio?.createMediaStreamDestination();
  if (mix) stream.addTrack(mix.stream.getAudioTracks()[0]);
  const video = document.createElement('video');
  video.playsInline = true; video.preload = 'auto';
  let gain = null, recorder = null, pending = null;
  try {
    if (audio) {
      await audio.resume();
      gain = audio.createGain();
      audio.createMediaElementSource(video).connect(gain).connect(mix);
    } else video.muted = true;
    recorder = recorderFor(stream, true);
    pending = collect(recorder);
    pending.catch(() => {});
    const ordered = [...moments].sort((a,b) => a.started - b.started);
    for (let i = 0; i < ordered.length; i++) {
      const clip = ordered[i], url = URL.createObjectURL(clip.blob);
      try {
        signal.throwIfAborted();
        onProgress(i + 1, ordered.length);
        await load(video, url);
        const duration = Math.min(Number.isFinite(video.duration) ? video.duration : Infinity, clip.duration / 1000);
        signal.throwIfAborted();
        if (gain) gain.gain.value = 0;
        paint(ctx, video, 0, duration, i === 0);
        if (recorder.state === 'inactive') recorder.start();
        else if (recorder.state === 'paused') recorder.resume();
        await video.play();
        await new Promise((resolve, reject) => {
          let frame;
          const done = (err) => {
            cancelAnimationFrame(frame);
            clearTimeout(timeout);
            video.onended = video.onerror = null;
            signal.removeEventListener('abort', abort);
            err ? reject(err) : resolve();
          };
          const abort = () => done(signal.reason);
          const timeout = setTimeout(() => done(Error('A montagem do trecho não terminou.')), (duration + 5) * 1000);
          video.onended = () => done();
          video.onerror = () => done(Error('A reprodução do trecho foi interrompida.'));
          signal.addEventListener('abort', abort, {once: true});
          const update = () => {
            const t = video.currentTime;
            if (t >= duration || video.ended) return done();
            try { paint(ctx, video, t, duration, i === 0); }
            catch (error) { return done(error); }
            if (gain) gain.gain.setTargetAtTime(Math.max(0, Math.min(1,t/.15,(duration-t)/.20)), audio.currentTime, .025);
            frame = requestAnimationFrame(update);
          };
          if (signal.aborted) abort(); else update();
        });
        // Do not encode time spent loading or decoding the next clip.
        if (gain) gain.gain.value = 0;
        recorder.pause();
      } finally {
        video.pause();
        video.removeAttribute('src');
        video.load();
        URL.revokeObjectURL(url);
      }
    }
    recorder.stop();
    return await pending;
  } finally {
    if (recorder && recorder.state !== 'inactive') recorder.stop();
    stream.getTracks().forEach(t => t.stop());
    if (audio) await audio.close();
  }
}
