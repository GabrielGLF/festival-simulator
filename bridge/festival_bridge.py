"""
Festival Bridge — ponte de dados musicais do Festival Simulator (v3)
====================================================================
"Festival Music Engine": lê a música que está tocando no PC e publica um
retrato dela (JSON + SSE) para o jogo (Bevy) consumir, com detecção de
BUILDUP/DROP/BREAKDOWN sincronizada ao grid do VirtualDJ — inclusive
antecipando o drop pelos hot cues nomeados ("Drop", "Chorus", ...).
A v3 (aditiva sobre a v2) soma: silêncio estrutural em dois estágios
(silence_stage 0/1 respiro/2 blackout + eventos silence_breath/
silence_start/silence_end; silence bool = estágio 2), envelopes de instrumentos
(kick/snare/hat/bass/vocal), objeto `hand` (filter/EQ/crossfader/volume
do deck audível), autocalibração de offset pelo onset de kick no áudio
real (auto_offset_ms) e análise da faixa inteira quando o arquivo local
é decodificável (analysis: beats até drop/silêncio previstos).
 VirtualDJ (NetworkControlPlugin :8080) --+
 Áudio do sistema (WASAPI loopback) -------+--> festival_bridge.py
 Modo demo (beat sintético) ---------------+         |
         GET http://127.0.0.1:5001/music
         GET http://127.0.0.1:5001/events (SSE)
              |
            jogo no navegador
Fontes (fallback automático):
1. VirtualDJ — grid (get_beatpos/get_bpm), volumes, crossfader, VU,
 espectro do master, EQ/filter, posição, cues e eventos da música,
 via /query do NetworkControlPlugin. Verbos confirmados na doc
 oficial da Atomix; formatos incertos têm parse tolerante +
 capability cache (verbo que falha 3x seguidas é pausado por 60 s e retentado; o campo vira null — nunca quebra o Bridge).
2. Áudio do sistema — WASAPI loopback (Windows): FFT, bandas, fluxo
 espectral e onset de kick. Pacotes pyaudiowpatch+numpy são
 instalados automaticamente 1x/dia se faltarem (só no Windows;
 FESTIVAL_NO_PIP=1 desliga). Sem áudio, segue com espectro do VDJ.
3. Demo — ciclo musical sintético coerente (drop no downbeat do
 ciclo), rotulado source="demo"/signal_quality="demo".
O Bridge NUNCA trava por ausência de VirtualDJ ou de áudio.
Como rodar:  python festival_bridge.py
Ambiente (tudo opcional):
 FESTIVAL_BRIDGE_PORT  porta deste servidor (padrão 5001)
 VDJ_HOST / VDJ_PORT   NetworkControlPlugin (padrão 127.0.0.1:8080)
 VDJ_PASSWORD          senha do plugin, se configurada
 FESTIVAL_FORCE_DEMO   "1" força demo
 FESTIVAL_NO_AUDIO     "1" desliga captura de áudio
 FESTIVAL_AUDIO_DEVICE nome exato do dispositivo WASAPI (opcional)
 FESTIVAL_NO_PIP       "1" desliga auto-instalação dos pacotes
 FESTIVAL_NO_UPDATE    "1" desliga auto-atualização pelo GitHub
Endpoints:
 GET /music   JSON protocolo v3 (aditivo sobre a v1/v2)
 GET /events  SSE: mesmo JSON ~30 Hz + imediato em evento novo
 GET /health  {ok, source, signal_quality, vdj_connected, ...}
 GET /        página simples de status
Só a biblioteca padrão é obrigatória. Detalhes em docs/MUSIC_ENGINE.md.
Auto-atualização: ao iniciar, confere se há versão nova no GitHub
(GabrielGLF/festival-simulator); valida o arquivo, substitui e
reinicia. Qualquer falha = roda a versão atual.
"""
import array
import collections
import copy
import http.client
import html as html_mod
import io
import json
import math
import os
import re
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
import wave
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
BRIDGE_PORT = int(os.environ.get("FESTIVAL_BRIDGE_PORT", "5001"))
VDJ_HOST = os.environ.get("VDJ_HOST", "127.0.0.1")
VDJ_PORT = int(os.environ.get("VDJ_PORT", "8080"))
VDJ_PASSWORD = os.environ.get("VDJ_PASSWORD", "")
FORCE_DEMO = os.environ.get("FESTIVAL_FORCE_DEMO", "") == "1"
NO_AUDIO = os.environ.get("FESTIVAL_NO_AUDIO", "") == "1"
AUDIO_DEVICE = os.environ.get("FESTIVAL_AUDIO_DEVICE", "")
NO_PIP = os.environ.get("FESTIVAL_NO_PIP", "") == "1"
PROTOCOL_VERSION = 3
BRIDGE_VERSION = "0.17.1"
UPDATE_URL = ("https://raw.githubusercontent.com/GabrielGLF/"
   "festival-simulator/main/bridge/festival_bridge.py")
DEMO_BPM = 126.0
DEMO_CYCLE_BEATS = 96
DROP_CUE_WORDS = ("drop", "chorus", "refrão", "refrao", "climax", "clímax")
BREAK_CUE_WORDS = ("break", "breakdown", "bridge", "ponte", "vocal")
BUILD_CUE_WORDS = ("build", "buildup", "build-up", "rise", "riser", "subida")
def log(msg):
 print("[%s] %s" % (time.strftime("%H:%M:%S"), msg), flush=True)
def _diag_log_path():
 return os.environ.get(
  "FESTIVAL_DIAG_LOG",
  os.path.join(os.path.dirname(os.path.abspath(__file__)),
     "festival-diagnostico.log"))
_DIAG_LOCK = threading.Lock()
_DIAG_BUFFER = []
_DIAG_LAST_FLUSH = [0.0]
def diag_flush():
 pass
 with _DIAG_LOCK:
  if not _DIAG_BUFFER:
   return
  lines = _DIAG_BUFFER[:]
  del _DIAG_BUFFER[:]
  _DIAG_LAST_FLUSH[0] = time.time()
 try:
  path = _diag_log_path()
  try:
   if os.path.exists(path) and os.path.getsize(path) > 2_000_000:
    os.replace(path, path + ".1")
  except OSError:
   pass
  with io.open(path, "a", encoding="utf-8") as fh:
   fh.writelines(lines)
 except Exception:
  pass
def diag_log(kind, data):
 pass
 try:
  rec = {"ts": round(time.time(), 3),
   "hora": time.strftime("%Y-%m-%d %H:%M:%S"),
   "bridge_version": BRIDGE_VERSION, "kind": kind}
  rec.update(data or {})
  line = json.dumps(rec, ensure_ascii=False) + "\n"
  with _DIAG_LOCK:
   _DIAG_BUFFER.append(line)
   due = len(_DIAG_BUFFER) >= 20 or\
    time.time() - _DIAG_LAST_FLUSH[0] >= 5.0
  if due:
   diag_flush()
 except Exception:
  pass
def _lower_priority():
 pass
 try:
  if sys.platform.startswith("win"):
   import ctypes
   kernel32 = ctypes.windll.kernel32
   kernel32.SetPriorityClass(kernel32.GetCurrentProcess(),
         0x00004000)
  elif hasattr(os, "nice"):
   os.nice(5)
 except Exception:
  pass
def _lower_thread_priority():
 pass
 try:
  if sys.platform.startswith("win"):
   import ctypes
   ctypes.windll.kernel32.SetThreadPriority(
    ctypes.windll.kernel32.GetCurrentThread(), -1)
 except Exception:
  pass
class AdaptiveNormalizer:
 pass
 def __init__(self, tau_s=30.0):
  self.tau_s = tau_s
  self.peak = {}
  self.floor = {}
 def reset(self):
  self.peak.clear()
  self.floor.clear()
 def norm(self, key, value, dt):
  if value is None:
   return None
  v = _clamp(float(value), 0.0, 1.0)
  decay = math.exp(-max(dt, 0.001) / self.tau_s)
  peak = self.peak.get(key)
  floor = self.floor.get(key)
  if peak is None:
   peak, floor = max(v, 0.05), min(v, 0.05)
  else:
   peak = max(v, peak * decay)
   floor = min(v, floor + (0.05 - floor) * (1.0 - decay)
      if floor < 0.05 else floor * decay)
  self.peak[key], self.floor[key] = peak, floor
  span = peak - floor
  if span < 0.08:
   return v
  return _clamp((v - floor) / span, 0.0, 1.0)
 def stats(self):
  return {k: {"peak": round(self.peak.get(k, 0.0), 3),
     "floor": round(self.floor.get(k, 0.0), 3)}
    for k in sorted(self.peak)}
def _clamp(v, lo, hi):
 return lo if v < lo else hi if v > hi else v
_NUM_RE = re.compile(r"[-+]?\d+(?:[.,]\d+)?")
def parse_float(text):
 if text is None:
  return (False, None)
 m = _NUM_RE.search(str(text).strip())
 if not m:
  return (False, None)
 try:
  return (True, float(m.group(0).replace(",", ".")))
 except ValueError:
  return (False, None)
def parse_bool(text):
 t = str(text).strip().lower() if text is not None else ""
 if t in ("true", "1", "on", "yes"):
  return (True, True)
 if t in ("false", "0", "off", "no"):
  return (True, False)
 return (False, None)
def parse_text(text):
 if text is None:
  return (False, None)
 t = str(text).strip().strip('"').strip()
 return (True, t if t else None)
def parse_int(text):
 ok, v = parse_float(text)
 return (ok, int(v) if ok else None)
def parse_normalized(text):
 pass
 ok, v = parse_float(text)
 if not ok:
  return (False, None)
 if v < 0.0:
  v = 1.0 + v / 60.0
 elif v > 1.0:
  v = v / 100.0
 return (True, _clamp(v, 0.0, 1.0))
def parse_time_s(text):
 pass
 if text is None:
  return (False, None)
 t = str(text).strip().strip('"').strip("'").strip()
 low = t.lower()
 if not t or low.startswith("error") or low in (
   "fail", "failed", "false", "none", "null", "nan"):
  return (False, None)
 sign = 1.0
 if t[:1] in ("-", "+"):
  sign = -1.0 if t[0] == "-" else 1.0
  t = t[1:].strip()
 if ":" in t:
  parts = t.split(":")
  if not 2 <= len(parts) <= 3:
   return (False, None)
  try:
   secs = 0.0
   for p in parts:
    secs = secs * 60.0 + float(p.replace(",", "."))
   return (True, sign * secs)
  except ValueError:
   return (False, None)
 unit_ms = low.endswith("ms")
 unit_s = low.endswith("s") and not unit_ms
 ok, v = parse_float(t)
 if not ok:
  return (False, None)
 if unit_ms:
  return (True, sign * v / 1000.0)
 if unit_s:
  return (True, sign * v)
 return (True, sign * (v / 1000.0 if v >= 1000.0 else v))
def parse_elapsed_s(text):
 # get_time 'elapsed' devolve milissegundos inteiros no NetworkControl.
 # Não interpretar os primeiros 999 ms como centenas de segundos.
 raw = str(text).strip().strip('"').strip("'").strip()
 if re.fullmatch(r"[+-]?[0-9]{1,3}", raw):
  return True, int(raw) / 1000.0
 return parse_time_s(text)
def parse_filepath(text):
 pass
 if text is None:
  return (False, None)
 t = str(text).strip()
 if len(t) >= 2 and t[0] == t[-1] and t[0] in "\"'":
  t = t[1:-1].strip()
 low = t.lower()
 if not t or low.startswith("error") or low in (
   "fail", "failed", "false", "none", "null"):
  return (True, None)
 if low.startswith("file://"):
  parsed = urllib.parse.urlparse(t)
  t = urllib.parse.unquote(parsed.path or "")
  if re.match(r"^/[a-zA-Z]:[\\/]", t):
   t = t[1:]
  elif parsed.netloc:
   t = "//" + parsed.netloc + t
 return (True, t)
def parse_song_pos(text):
 ok, v = parse_float(text)
 if not ok:
  return (False, None)
 if v > 1.0:
  v = v / 100.0
 return (True, _clamp(v, 0.0, 1.0))
# Optional read-only DJ control telemetry. Never expose the ambiguous default
# loop size as an active loop, or assume a color-effect knob is a filter type.
_CONTROL_MAX_AGE_S = 1.25
_CONTROL_NUMBER = re.compile(r"[-+]?(?:[0-9]+(?:[.,][0-9]+)?|[.,][0-9]+)")
def _strict_unit(text):
 t = str(text).strip()
 if len(t) > 64:
  return False, None
 percent = t.endswith("%")
 if percent:
  t = t[:-1].strip()
 if not _CONTROL_NUMBER.fullmatch(t):
  return False, None
 value = float(t.replace(",", ".")) / (100 if percent else 1)
 return (True, value) if math.isfinite(value) and 0 <= value <= 1 else (False, None)

def _loop_beats(text):
 # Integer/decimal beats or explicit rational beats. Reject %, ms, errors,
 # and arbitrary strings rather than guess at a plugin-specific unit.
 t = str(text).strip().lower()
 if len(t) > 64:
  return False, None
 t = re.sub(r"\s*(?:bt|beats?)$", "", t)
 if "/" in t:
  bits = t.split("/")
  if len(bits) != 2 or not all(_CONTROL_NUMBER.fullmatch(b.strip()) for b in bits):
   return False, None
  denom = float(bits[1].replace(",", "."))
  if denom <= 0:
   return False, None
  value = float(bits[0].replace(",", ".")) / denom
 elif _CONTROL_NUMBER.fullmatch(t):
  value = float(t.replace(",", "."))
 else:
  return False, None
 return (True, value) if math.isfinite(value) and 0.0625 <= value <= 64 else (False, None)

def _control_bundle_script(deck):
 # Documented get_text interpolates read-only VDJScript queries; booleans
 # become on/off, sliders percentages. Keep it bounded and use a sentinel.
 # If a particular plugin build cannot interpolate, take the fallback path.
 if deck not in (1, 2):
  raise ValueError("invalid deck")
 return ("get_text 'FESTCTRL1|"
         "`deck %d filter`|`deck %d filter_activate`|"
         "`deck %d loop`|`deck %d effects_used \"deck\"`|`deck %d get_loop`'" %
         ((deck,) * 5))

_CONTROL_FIELDS = (("filter", _strict_unit), ("filter_active", parse_bool),
 ("loop_active", parse_bool), ("effects_active", parse_bool),
 ("loop_beats", _loop_beats))

def _parse_control_bundle(text):
 if not isinstance(text, str) or len(text) > 192:
  return False, None
 parts = text.strip().split("|")
 if len(parts) != 6 or parts[0] != "FESTCTRL1":
  return False, None
 result = {}
 for (name, parser), raw in zip(_CONTROL_FIELDS, parts[1:]):
  ok, value = parser(raw)
  if ok:
   result[name] = value
 return bool(result), result

def _control_detail_payload(vdj, deck, source, playing, now):
 if source not in ("virtualdj", "virtualdj+audio") or not playing or deck not in (1, 2):
  return None
 info = vdj["decks"][deck]
 if not info.get("playing") or not 0 <= now - info.get("beat_ts", 0) < 0.4:
  return None
 fields = info.get("controls", {})
 ages = []
 result = {"deck": deck}
 def fresh(pair, maximum=_CONTROL_MAX_AGE_S):
  if not pair:
   return None
  value, at = pair
  age = now - at
  if value is None or not math.isfinite(age) or not 0.0 <= age < maximum:
   return None
  ages.append(age)
  return value
 active = fresh(fields.get("filter_active"))
 if active is not None:
  result["filter_active"] = active
  knob = fresh(fields.get("filter"))
  if knob is not None:
   result["filter_position"] = round(knob, 4)
 loop = fresh(fields.get("loop_active"))
 if loop is not None:
  result["loop_active"] = loop
  if loop:
   beats = fresh(fields.get("loop_beats"))
   if beats is not None:
    result["loop_beats"] = round(beats, 4)
 effects = fresh(fields.get("effects_active"))
 if effects is not None:
  result["effects_active"] = effects
 # get_volume includes the channel slider AND crossfader. Only call the
 # overlap a deck mix when both clocks are advancing and both measured
 # channel volumes are fresh. This does not identify the audio itself.
 a, b = vdj["decks"][1], vdj["decks"][2]
 if all(d.get("playing") and 0 <= now - d.get("beat_ts", 0) < 0.4 for d in (a, b)):
  va = fresh((a.get("volume"), a.get("volume_at", 0)), 0.9)
  vb = fresh((b.get("volume"), b.get("volume_at", 0)), 0.9)
  if va is not None and vb is not None:
   result["mix_overlap"] = round(_clamp(2.0 * min(va, vb), 0.0, 1.0), 4)
 if len(result) == 1 or not ages:
  return None
 result["sample_age_ms"] = round(max(ages) * 1000.0, 1)
 return result

class CapabilityCache:
 pass
 def __init__(self, max_failures=3, cooldown_s=60.0):
  self.max_failures = max_failures
  self.cooldown_s = cooldown_s
  self._fails = {}
  self._disabled_until = {}
  self._lock = threading.Lock()
 @staticmethod
 def key_for(script):
  key = script.strip().lower().replace("'", "").replace('"', "")
  key = re.sub(r"\d+", "#", key)
  return re.sub(r"\b(next|current)\b", "#", key)
 def is_disabled(self, script, now=None):
  now = time.time() if now is None else now
  with self._lock:
   until = self._disabled_until.get(self.key_for(script), 0.0)
   return now < until
 def record(self, script, ok, now=None):
  pass
  now = time.time() if now is None else now
  key = self.key_for(script)
  with self._lock:
   if ok:
    self._fails[key] = 0
    self._disabled_until.pop(key, None)
    return False
   self._fails[key] = self._fails.get(key, 0) + 1
   if self._fails[key] >= self.max_failures:
    was = now < self._disabled_until.get(key, 0.0)
    self._disabled_until[key] = now + self.cooldown_s
    self._fails[key] = 0
    return not was
   return False
 def disabled_list(self, now=None):
  now = time.time() if now is None else now
  with self._lock:
   return sorted(k for k, until in self._disabled_until.items()
      if now < until)
CAPABILITIES = CapabilityCache()
class EnergyTrend:
 def __init__(self, window_s=3.0):
  self.window_s = window_s
  self._hist = []
 def update(self, now, energy):
  self._hist.append((now, energy))
  cutoff = now - self.window_s
  while self._hist and self._hist[0][0] < cutoff:
   self._hist.pop(0)
  n = len(self._hist)
  if n < 4:
   return 0.0
  span = self._hist[-1][0] - self._hist[0][0]
  if span < 0.8:
   return 0.0
  mt = sum(t for t, _ in self._hist) / n
  me = sum(e for _, e in self._hist) / n
  num = sum((t - mt) * (e - me) for t, e in self._hist)
  den = sum((t - mt) ** 2 for t, _ in self._hist)
  if den <= 0:
   return 0.0
  slope = num / den
  return _clamp(slope / 18.0, -1.0, 1.0)
class SilenceDetector:
 BREATH_MIN_BEATS = 1.75
 BREATH_MIN_S = 0.85
 BREATH_MISSED_KICKS = 2
 BLACKOUT_MIN_BEATS = 2.5
 BLACKOUT_MIN_S = 1.35
 BLACKOUT_MISSED_KICKS = 2
 ONSET_PRESENT = 0.35
 EXIT_ONSET = 0.55
 SOFT_RETURN_BEATS = 0.75
 EXPECTED_GRACE = 0.25
 AUDIBLE_TAIL = 0.40
 def __init__(self):
  self.stage = 0
  self.silence = False
  self._peak = 0.0
  self._last_now = None
  self._below_beat = None
  self._below_ts = None
  self._last_audible_beat = None
  self._last_audible_ts = None
  self._soft_since_beat = None
  self._soft_since_ts = None
 def _set_stage(self, stage):
  self.stage = stage
  self.silence = stage >= 2
 def reset(self):
  self._set_stage(0)
  self._below_beat = None
  self._below_ts = None
  self._last_audible_beat = None
  self._last_audible_ts = None
  self._soft_since_beat = None
  self._soft_since_ts = None
 def note_jump(self):
  pass
  self._below_beat = None
  self._below_ts = None
  self._last_audible_beat = None
  self._last_audible_ts = None
  self._soft_since_beat = None
  self._soft_since_ts = None
 def thresholds(self):
  return (_clamp(0.07 * self._peak, 0.03, 0.07),
    _clamp(0.16 * self._peak, 0.08, 0.16),
    _clamp(0.40 * self._peak, 0.22, 0.40))
 def _exit_event(self):
  return "silence_end" if self.stage >= 2 else "silence_breath_end"
 def update(self, now, beatpos, playing, level, onset=0.0, bpm=0.0):
  pass
  grid_ok = bool(bpm and bpm > 20)
  beat_dur = 60.0 / bpm if grid_ok else 0.5
  if self._last_now is not None and now > self._last_now:
   self._peak *= math.exp(-(now - self._last_now) / 25.0)
  self._last_now = now
  if not playing:
   self._below_beat = None
   self._below_ts = None
   self._soft_since_beat = None
   self._soft_since_ts = None
   self._last_audible_beat = beatpos
   self._last_audible_ts = now
   if self.stage > 0:
    ev = self._exit_event()
    self._set_stage(0)
    return (False, 0, ev, beatpos, now)
   return (False, 0, None, beatpos, now)
  if level is None:
   self._below_beat = None
   self._below_ts = None
   self._soft_since_beat = None
   self._soft_since_ts = None
   self._last_audible_beat = beatpos
   self._last_audible_ts = now
   return (self.silence, self.stage, None, beatpos, now)
  level = _clamp(float(level), 0.0, 1.0)
  onset = _clamp(float(onset or 0.0), 0.0, 1.0)
  self._peak = max(self._peak, level)
  enter, exit_level, _strong = self.thresholds()
  if level > enter or onset >= self.ONSET_PRESENT:
   self._last_audible_beat = beatpos
   self._last_audible_ts = now
   self._below_beat = None
   self._below_ts = None
   if self.stage > 0:
    exit_onset = self.EXIT_ONSET if self.stage >= 2\
     else self.ONSET_PRESENT
    loud = level >= exit_level or onset >= exit_onset
    if loud:
     ev = self._exit_event()
     self._set_stage(0)
     self._soft_since_beat = None
     self._soft_since_ts = None
     return (False, 0, ev, beatpos, now)
    if self._soft_since_beat is None:
     self._soft_since_beat = beatpos
     self._soft_since_ts = now
    elif beatpos - self._soft_since_beat >=\
      self.SOFT_RETURN_BEATS or\
      now - self._soft_since_ts >=\
      self.SOFT_RETURN_BEATS * beat_dur:
     ev = self._exit_event()
     self._set_stage(0)
     self._soft_since_beat = None
     self._soft_since_ts = None
     return (False, 0, ev, beatpos, now)
   else:
    self._soft_since_beat = None
    self._soft_since_ts = None
   return (self.silence, self.stage, None, beatpos, now)
  self._soft_since_beat = None
  self._soft_since_ts = None
  if self._last_audible_beat is None or\
    beatpos < self._last_audible_beat - 0.5:
   self._last_audible_beat = beatpos
   self._last_audible_ts = now
   self._below_beat = None
   self._below_ts = None
  if self._below_beat is None:
   self._below_beat = beatpos
   self._below_ts = now
  since_beats = beatpos - self._last_audible_beat
  since_s = max(0.0, now - self._last_audible_ts)
  quiet_beats = beatpos - self._below_beat
  quiet_s = max(0.0, now - self._below_ts)
  missed = max(0, math.floor(beatpos - self.EXPECTED_GRACE)
     - math.floor(self._last_audible_beat
        + self.AUDIBLE_TAIL))
  breath_ready = since_beats >= self.BREATH_MIN_BEATS\
   and since_s >= self.BREATH_MIN_S\
   and quiet_beats >= 1.25 and quiet_s >= 0.60\
   and (missed >= self.BREATH_MISSED_KICKS or not grid_ok)
  blackout_ready = since_beats >= self.BLACKOUT_MIN_BEATS\
   and since_s >= self.BLACKOUT_MIN_S\
   and quiet_beats >= 2.0 and quiet_s >= 1.10\
   and (missed >= self.BLACKOUT_MISSED_KICKS or not grid_ok)
  if self.stage < 2 and blackout_ready:
   self._set_stage(2)
   return (True, 2, "silence_start", beatpos, now)
  if self.stage == 0 and breath_ready:
   self._set_stage(1)
   return (False, 1, "silence_breath", beatpos, now)
  return (self.silence, self.stage, None, beatpos, now)
def combine_silence_level(candidates):
 pass
 vals = [_clamp(float(v), 0.0, 1.0) for v in candidates
   if v is not None]
 return max(vals) if vals else None
def coherent_pcm_quiet(audio_present, audio_fresh, spectrum_overall, master_level):
 # An open, recently sampled PCM endpoint is allowed to be genuinely
 # silent. Keep its evidence domain when independent VDJ signals agree.
 # If VDJ is still loud, retain the ordinary spectrum fallback instead
 # (e.g. the selected loopback device may not carry the master).
 if not audio_present or audio_fresh:
  return False
 corroboration = combine_silence_level((spectrum_overall, master_level))
 return corroboration is None or corroboration <= 0.07

INSTRUMENTS = ("kick", "snare", "hat", "bass", "vocal")
class InstrumentEnvelopes:
 def __init__(self):
  self.env = {k: 0.0 for k in INSTRUMENTS}
  self._hist = {k: collections.deque(maxlen=180)
     for k in ("kick", "snare", "hat")}
  self._prev_levels = {}
  self._bass_smooth = 0.0
  self._vocal_smooth = 0.0
 def reset(self):
  self.__init__()
 def _strength(self, key, flux):
  hist = self._hist[key]
  if len(hist) < 12:
   strength = _clamp(flux, 0.0, 1.0)
  else:
   mean = sum(hist) / len(hist)
   var = sum((v - mean) ** 2 for v in hist) / len(hist)
   sd = math.sqrt(var)
   z = (flux - mean) / (sd + 0.03)
   strength = _clamp((z - 0.4) / 2.2, 0.0, 1.0)\
    * _clamp(flux * 1.8, 0.0, 1.0)
  hist.append(flux)
  return strength
 def _flux(self, fluxes, name, levels, level_key, dt):
  if fluxes and fluxes.get(name) is not None:
   return _clamp(float(fluxes[name]), 0.0, 1.0)
  prev = self._prev_levels.get(level_key)
  if prev is None:
   return 0.0
  rise = max(0.0, levels[level_key] - prev)
  return _clamp(rise / max(dt, 0.01) * 0.10, 0.0, 1.0)
 @staticmethod
 def _follow(env, target, dt, tau):
  return max(env * math.exp(-dt / tau), target)
 def update(self, dt, levels, fluxes=None, snare_hat_scale=1.0):
  dt = _clamp(float(dt or 0.02), 0.001, 0.25)
  lv = {k: _clamp(float(levels.get(k) or 0.0), 0.0, 1.0)
   for k in ("low", "bass", "mid", "snare", "hat")}
  kick_flux = self._flux(fluxes, "kick", lv, "low", dt)
  snare_flux = self._flux(fluxes, "snare", lv, "snare", dt)
  hat_flux = self._flux(fluxes, "hat", lv, "hat", dt)
  self._prev_levels = dict(lv)
  kick = self._strength("kick", kick_flux)\
   * _clamp(lv["low"] * 1.8, 0.0, 1.0)
  snare = self._strength("snare", snare_flux)\
   * _clamp(lv["snare"] * 1.8, 0.0, 1.0)\
   * (1.0 - 0.60 * kick) * snare_hat_scale
  hat_onset = self._strength("hat", hat_flux)\
   * _clamp(lv["hat"] * 1.8, 0.0, 1.0) * snare_hat_scale
  hat = max(hat_onset, 0.55 * lv["hat"] * snare_hat_scale)
  a = 1.0 - math.exp(-dt / (0.04 if lv["bass"] > self._bass_smooth
        else 0.22))
  self._bass_smooth += (lv["bass"] - self._bass_smooth) * a
  a = 1.0 - math.exp(-dt / (0.12 if lv["mid"] > self._vocal_smooth
        else 0.35))
  self._vocal_smooth += (lv["mid"] - self._vocal_smooth) * a
  self.env["kick"] = self._follow(self.env["kick"], kick, dt, 0.14)
  self.env["snare"] = self._follow(self.env["snare"], snare, dt, 0.16)
  self.env["hat"] = self._follow(self.env["hat"], hat, dt, 0.09)
  self.env["bass"] = _clamp(self._bass_smooth, 0.0, 1.0)
  self.env["vocal"] = _clamp(
   self._vocal_smooth * (1.0 - 0.45 * self.env["kick"]), 0.0, 1.0)
  return dict(self.env)
def instrument_levels_from_spectrum(bands):
 pass
 b = [_clamp(float(v), 0.0, 1.0) if v is not None else 0.0
  for v in (list(bands) + [None] * 8)[:8]]
 return {"low": (b[0] + b[1]) / 2.0, "bass": (b[0] + b[1]) / 2.0,
   "mid": (b[2] + b[3]) / 2.0, "snare": (b[3] + b[4]) / 2.0,
   "hat": (b[5] + b[6] + b[7]) / 3.0}
def instrument_levels_from_bands(low, mid, high):
 pass
 return {"low": low, "bass": low, "mid": mid, "snare": mid,
   "hat": high}
class AutoCalibrator:
 MAX_SAMPLES = 16
 MIN_SAMPLES = 8
 STALE_S = 20.0
 def __init__(self):
  self._samples = collections.deque(maxlen=self.MAX_SAMPLES)
 def reset(self):
  self._samples.clear()
 def observe_kick(self, kick_ts, beatpos_at_kick, bpm):
  if not bpm or bpm <= 20:
   return
  phase = float(beatpos_at_kick) - math.floor(float(beatpos_at_kick))
  err_beats = phase if phase < 0.5 else phase - 1.0
  if abs(err_beats) > 0.40:
   return
  err_ms = err_beats * 60000.0 / float(bpm)
  self._samples.append((float(kick_ts), err_ms))
 def snapshot(self, now):
  pass
  while self._samples and now - self._samples[0][0] > 45.0:
   self._samples.popleft()
  n = len(self._samples)
  if n == 0 or now - self._samples[-1][0] > self.STALE_S:
   return (None, 0.0)
  errs = sorted(e for _, e in self._samples)
  median = errs[n // 2] if n % 2 else\
   (errs[n // 2 - 1] + errs[n // 2]) / 2.0
  q1 = errs[max(0, (n - 1) // 4)]
  q3 = errs[min(n - 1, (3 * (n - 1)) // 4)]
  iqr = q3 - q1
  base = _clamp(1.0 - iqr / 55.0, 0.0, 1.0)
  confidence = base * (0.55 + 0.45 * min(1.0, n / 16.0))
  if n < self.MIN_SAMPLES:
   confidence = min(confidence, 0.45)
  if confidence < 0.6:
   return (None, round(confidence, 3))
  return (round(median, 1), round(confidence, 3))
class AudibleDeckSelector:
 def __init__(self, margin=0.12, sustain_s=1.2):
  self.current = None
  self.margin = margin
  self.sustain_s = sustain_s
  self._candidate = None
  self._candidate_since = 0.0
 @staticmethod
 def _score(info, hint, deck):
  if not info or not info.get("playing"):
   return 0.0
  vol = info.get("volume")
  score = 0.6 if vol is None else _clamp(float(vol), 0.0, 1.0)
  if hint == deck:
   score += 0.03
  return score
 def update(self, now, decks, active_hint=None):
  pass
  scores = {d: self._score(decks.get(d), active_hint, d)
    for d in (1, 2)}
  playing = [d for d in (1, 2) if scores[d] > 0.0]
  if not playing:
   self._candidate = None
   return self.current
  if self.current not in playing:
   self.current = max(playing, key=lambda d: scores[d])
   self._candidate = None
   return self.current
  other = 2 if self.current == 1 else 1
  if other in playing and scores[other] > scores[self.current]\
    + self.margin:
   if self._candidate != other:
    self._candidate = other
    self._candidate_since = now
   needed = 0.3 if scores[self.current] < 0.05 else self.sustain_s
   if now - self._candidate_since >= needed:
    self.current = other
    self._candidate = None
  else:
   self._candidate = None
  return self.current
class MusicStateMachine:
 STATES = ("IDLE", "BREAKDOWN", "LOW_ENERGY", "GROOVE",
   "BUILDUP", "DROP", "HIGH_ENERGY")
 MIN_BEATS = {"BREAKDOWN": 8.0, "LOW_ENERGY": 4.0, "GROOVE": 4.0,
    "BUILDUP": 4.0, "HIGH_ENERGY": 4.0, "DROP": 8.0,
    "IDLE": 0.0}
 def __init__(self):
  self.state = "IDLE"
  self.events = []
  self.event_seq = 0
  self.drop_armed = False
  self.beats_to_drop = None
  self.next_cue_name = None
  self.beats_to_next_cue = None
  self.silence = False
  self.silence_stage = 0
  self._silence_detector = SilenceDetector()
  self._reset_tracking()
  self._deck = None
  self._track_key = None
  self.last_transition = None
  self.state_reason = "início"
  self.drop_score = 0.0
  self.drop_reasons = []
  self.drop_source = None
  self.drop_confidence = 0.0
  self._buildup_score = 0.0
  self._desired_reason = ''
  self.transitions = []
 def _reset_tracking(self):
  self._prev_beatpos = None
  self._prev_now = None
  self._state_since_beat = None
  self._desired = None
  self._desired_since_beat = None
  self._last_drop_beat = -1e9
  self._drop_beat = None
  self._drop_pulse_until = 0.0
  self._beat_lows = {}
  self._pending_downbeat = None
  self._filter_hist = []
  self._prev_countdown = None
  self._prev_countdown_name = None
  self._prev_countdown_beatpos = None
  self._prev_countdown_now = None
  self._was_high_recently_beat = -1e9
  self.drop_armed = False
  self.beats_to_drop = None
  self._beat_samples = {}
  self._pending_candidates = {}
  self._bar_energy = {}
  self._unnamed_armed_beat = None
  self._energy_domain = None
  self._energy_first_full_beat = None
  self.drop_score = 0.0
  self.drop_reasons = []
 def _rebase_energy_evidence(self, domain, beatpos, now):
  if not domain:
   return
  previous = self._energy_domain
  self._energy_domain = domain
  if previous is None or previous == domain:
   return
  # PCM, VDJ spectrum and estimated bands use different normalizers.
  # Never compare an old low/energy measurement against the new scale.
  # Keep the transport, recent event serial, cue countdowns and any
  # already-confirmed impact; only the reactive evidence is rebased.
  self._beat_lows.clear()
  self._beat_samples.clear()
  self._pending_candidates.clear()
  self._bar_energy.clear()
  self._pending_downbeat = None
  self._energy_first_full_beat = math.ceil(beatpos - 1e-6)
  self._desired = None
  self._desired_since_beat = None
  if now >= self._drop_pulse_until:
   self.drop_score = 0.0
   self.drop_reasons = []
 def reset(self):
  pass
  self.state = "IDLE"
  self.silence = False
  self.silence_stage = 0
  self._silence_detector.reset()
  self._reset_tracking()
  self._deck = None
  self._track_key = None
 def _emit(self, ev_type, beat, ts):
  self.event_seq += 1
  self.events.append({"seq": self.event_seq, "type": ev_type,
       "beat": round(float(beat), 3),
       "timestamp": round(float(ts), 4)})
  if len(self.events) > 256:
   self.events = self.events[-256:]
 def recent_events(self):
  routine = [e for e in self.events
    if e["type"] in ("beat", "bar", "phrase")][-12:]
  important = [e for e in self.events
     if e["type"] not in ("beat", "bar", "phrase")][-12:]
  merged = sorted(routine + important, key=lambda e: e["seq"])
  return [dict(e) for e in merged]
 def _set_state(self, state, beat, ts, reason, signals=None):
  if state == self.state:
   self.state_reason = reason
   return
  rec = {"from": self.state, "to": state,
   "beat": round(float(beat), 3),
   "timestamp": round(float(ts), 4), "reason": reason,
   "signals": signals or {}}
  self.last_transition = rec
  self.transitions.append(rec)
  self.transitions = self.transitions[-32:]
  self.state = state
  self._state_since_beat = beat
  self.state_reason = reason
 def _fire_drop(self, beat, ts, bpm, reason="impacto", score=1.0,
    signals=None):
  if beat - self._last_drop_beat < 8.0:
   return False
  self._last_drop_beat = beat
  self._drop_beat = beat
  self.drop_score = round(float(score), 3)
  self.drop_reasons = [reason]
  beat_dur = 60.0 / bpm if bpm and bpm > 20 else 0.5
  self._drop_pulse_until = ts + max(0.6, beat_dur)
  self._set_state("DROP", beat, ts, reason,
      dict(signals or {}, score=round(float(score), 3)))
  self._desired = None
  self._pending_downbeat = None
  self._pending_candidates.clear()
  self._emit("drop_impact", beat, ts)
  return True
 @staticmethod
 def _cue_kind(name):
  if not name:
   return None
  n = str(name).lower()
  if any(w in n for w in DROP_CUE_WORDS):
   return "drop"
  if any(w in n for w in BREAK_CUE_WORDS):
   return "break"
  if any(w in n for w in BUILD_CUE_WORDS):
   return "build"
  return None
 def _drop_candidate_score(self, cand, energy_now, trend,
       analysis_drop_beat):
  pass
  b = cand["beat"]
  cur = self._beat_samples.get(b, {})
  prev = [self._beat_samples[k] for k in range(b - 4, b)
    if k in self._beat_samples]
  prev16 = [self._beat_samples[k] for k in range(b - 16, b)
    if k in self._beat_samples]
  if len(prev) < 3 or not cur:
   return 0.0, [], {"threshold": 2.0}
  def avg(rows, key):
   return sum(r.get(key, 0.0) for r in rows) / len(rows)
  prev_low, prev_energy = avg(prev, "low"), avg(prev, "energy")
  phrase_low = avg(prev16, "low") if prev16 else prev_low
  cur_low, cur_energy = cur.get("low", 0.0), cur.get("energy", 0.0)
  reasons, score = [], 0.0
  low_jump = cur_low - prev_low
  low_ratio = cur_low / max(prev_low, 0.04)
  if low_jump >= 0.12 or low_ratio >= 1.8:
   score += 0.34 * _clamp(low_jump / 0.35, 0.0, 1.0)\
    + 0.10 * _clamp((low_ratio - 1.0) / 2.0, 0.0, 1.0)
   reasons.append("salto de grave %.2f->%.2f" % (prev_low, cur_low))
  energy_jump = cur_energy - prev_energy
  if energy_jump >= 8.0:
   score += 0.22 * _clamp(energy_jump / 35.0, 0.0, 1.0)
   reasons.append("energia +%0.0f" % energy_jump)
  if cur.get("kick", 0.0) >= 0.45:
   score += 0.10
   reasons.append("kick forte")
  if cur.get("flux", 0.0) >= 0.45:
   score += 0.08
   reasons.append("fluxo espectral")
  if prev_low <= 0.55 * max(phrase_low, 0.01) and cur_low > prev_low:
   score += 0.08
   reasons.append("grave voltou após respiro")
  state = cand.get("state")
  if state in ("BUILDUP", "BREAKDOWN", "LOW_ENERGY"):
   score += 0.12
   reasons.append("contexto " + state)
  if cand.get("silence_stage", 0) > 0:
   score += 0.12
   reasons.append("saída de silêncio")
  if self._unnamed_armed_beat is not None and\
    abs(float(b) - self._unnamed_armed_beat) < 0.01:
   score += 0.14
   reasons.append("hotcue sem nome no beat")
  if analysis_drop_beat is not None and\
    abs(float(b) - float(analysis_drop_beat)) < 0.51:
   score += 0.14
   reasons.append("análise previu este beat")
  if b % 4 == 0:
   score += 0.06
   reasons.append("downbeat")
  elif b % 2 == 0:
   score += 0.03
   reasons.append("2 tempos")
  if state in ("BUILDUP", "BREAKDOWN", "LOW_ENERGY") or\
    cand.get("silence_stage", 0) > 0 or\
    self._unnamed_armed_beat is not None:
   threshold = 0.52
  elif state in ("GROOVE", "HIGH_ENERGY", "DROP"):
   threshold = 0.86
  else:
   threshold = 0.66
  if self.drop_source == "cue_nomeado" and\
    self.beats_to_drop is not None and self.beats_to_drop > 1.0:
   threshold = 2.0
  elif self.drop_source == "analise_faixa" and\
    analysis_drop_beat is not None and\
    abs(float(b) - float(analysis_drop_beat)) > 1.0:
   threshold = max(threshold, 0.82)
  if low_jump < 0.08 and energy_jump < 10.0:
   threshold = 2.0
  signals = {"threshold": threshold,
    "low_prev": round(prev_low, 3),
    "low_cur": round(cur_low, 3),
    "energy_prev": round(prev_energy, 1),
    "energy_cur": round(cur_energy, 1),
    "state_before": state, "trend": round(trend, 3)}
  return _clamp(score, 0.0, 1.0), reasons, signals
 def update(self, s):
  now = float(s.get("now", 0.0))
  playing = bool(s.get("playing"))
  bpm = float(s.get("bpm") or 0.0)
  beatpos = float(s.get("beatpos") or 0.0)
  energy = _clamp(float(s.get("energy") or 0.0), 0.0, 100.0)
  low = _clamp(float(s.get("low") or 0.0), 0.0, 1.0)
  mid = _clamp(float(s.get("mid") or 0.0), 0.0, 1.0)
  high = _clamp(float(s.get("high") or 0.0), 0.0, 1.0)
  flux = _clamp(float(s.get("flux") or 0.0), 0.0, 1.0)
  kick = _clamp(float(s.get("kick") or 0.0), 0.0, 1.0)
  trend = _clamp(float(s.get("trend") or 0.0), -1.0, 1.0)
  filt = s.get("filter")
  eq_low = s.get("eq_low")
  cues = sorted([c for c in (s.get("cues") or [])
     if c.get("pos") is not None],
     key=lambda c: c["pos"])
  self.silence, self.silence_stage, sil_ev, sil_beat, sil_ts =\
   self._silence_detector.update(
    now, beatpos, playing, s.get("silence_level"),
    onset=s.get("silence_onset") or 0.0, bpm=bpm)
  if sil_ev:
   self._emit(sil_ev, sil_beat, sil_ts)
  if not playing:
   if self.state != "IDLE":
    self._set_state("IDLE", beatpos, now, "parou de tocar",
        {"energy": round(energy, 1)})
   self.drop_armed = False
   self.beats_to_drop = None
   self._prev_beatpos = beatpos
   self._prev_now = now
   self._pending_downbeat = None
   return self._snapshot(now, beatpos)
  def _reset_clocks():
   self._last_drop_beat = -1e9
   self._drop_beat = None
   self._state_since_beat = beatpos
   self._desired = None
   self._desired_since_beat = beatpos
   self._was_high_recently_beat = -1e9
   # A seek after a source handoff must not wait for its old beat number.
   self._energy_first_full_beat = None
  deck = s.get("deck")
  if deck is not None and self._deck is not None and deck != self._deck:
   _reset_clocks()
   self._emit("deck_change", beatpos, now)
   self._prev_beatpos = None
   self._beat_lows = {}
   self._beat_samples = {}
   self._pending_candidates = {}
   self._pending_downbeat = None
  if deck is not None:
   self._deck = deck
  track_key = s.get("track_key")
  if track_key and self._track_key and track_key != self._track_key:
   _reset_clocks()
   self._emit("track_change", beatpos, now)
   self._prev_beatpos = None
   self._beat_lows = {}
   self._beat_samples = {}
   self._pending_candidates = {}
   self._pending_downbeat = None
  if track_key:
   self._track_key = track_key
  prev_bp, prev_now = self._prev_beatpos, self._prev_now
  jumped = prev_bp is not None and (
   beatpos < prev_bp - 0.5 or beatpos - prev_bp > 8.0)
  if jumped:
   _reset_clocks()
   prev_bp = None
   self._beat_lows = {}
   self._beat_samples = {}
   self._pending_candidates = {}
   self._pending_downbeat = None
   self._silence_detector.note_jump()
   if self.state == "DROP":
    self._set_state("GROOVE", beatpos, now, "seek/troca de grid")
  def ts_at(beat):
   pass
   if prev_bp is None or prev_now is None or beatpos <= prev_bp:
    return now
   frac = (beat - prev_bp) / (beatpos - prev_bp)
   return prev_now + _clamp(frac, 0.0, 1.0) * (now - prev_now)
  self._rebase_energy_evidence(s.get("energy_domain"), beatpos, now)
  cur_beat = int(math.floor(beatpos))
  first_full = self._energy_first_full_beat
  if first_full is None or cur_beat >= first_full:
   sample = self._beat_samples.setdefault(
    cur_beat, {"low": 0.0, "energy": 0.0, "mid": 0.0,
      "high": 0.0, "flux": 0.0, "kick": 0.0})
   for _k, _v in (("low", low), ("energy", energy), ("mid", mid),
      ("high", high), ("flux", flux), ("kick", kick)):
    sample[_k] = max(sample[_k], _v)
  crossed_bar_beat = None
  if prev_bp is not None and beatpos > prev_bp:
   b = math.floor(prev_bp) + 1
   while b <= math.floor(beatpos):
    self._emit("beat", b, ts_at(b))
    if first_full is None or b >= first_full:
     self._beat_lows[b] = low
     self._pending_candidates[b] = {
      "beat": b, "ts": ts_at(b), "state": self.state,
      "silence_stage": self.silence_stage}
    if b % 4 == 0:
     self._emit("bar", b, ts_at(b))
     crossed_bar_beat = b
     prev_lows = [self._beat_lows[k]
        for k in range(b - 4, b)
        if k in self._beat_lows]
     if len(prev_lows) >= 3:
      self._pending_downbeat = {
       "beat": b, "ts": ts_at(b),
       "prev_low_avg": sum(prev_lows) / len(prev_lows),
       "max_low": low}
    if b % 16 == 0:
     self._emit("phrase", b, ts_at(b))
    b += 1
   for k in [k for k in self._beat_lows if k < beatpos - 16]:
    del self._beat_lows[k]
   for k in [k for k in self._beat_samples if k < beatpos - 80]:
    del self._beat_samples[k]
  future = [c for c in cues if c["pos"] > beatpos + 0.001]
  drop_cues = [c for c in future if self._cue_kind(c.get("name"))
     == "drop"]
  countdown = s.get("beats_to_next_cue")
  countdown_name = s.get("next_cue_name")
  self.beats_to_drop = None
  self.drop_source = None
  self.drop_confidence = 0.0
  if drop_cues:
   self.beats_to_drop = drop_cues[0]["pos"] - beatpos
   self.drop_source, self.drop_confidence = "cue_nomeado", 0.95
  elif countdown is not None and\
    self._cue_kind(countdown_name) == "drop":
   self.beats_to_drop = float(countdown)
   self.drop_source, self.drop_confidence = "cue_nomeado", 0.9
  analysis_drop_beat = s.get("analysis_next_drop_beat")
  self._analysis_segment = s.get("analysis_segment")
  has_drop_cue = bool(drop_cues) or (
   countdown is not None
   and self._cue_kind(countdown_name) == "drop")
  if self.beats_to_drop is None and analysis_drop_beat is not None\
    and float(analysis_drop_beat) > beatpos:
   self.beats_to_drop = float(analysis_drop_beat) - beatpos
   self.drop_source, self.drop_confidence = "analise_faixa", 0.8
  self._unnamed_armed_beat = None
  if self.beats_to_drop is None:
   for c in future:
    dist = c["pos"] - beatpos
    if dist > 32.0:
     break
    if self._cue_kind(c.get("name")) in ("break",):
     continue
    phrase_aligned = abs(c["pos"] % 16.0) < 0.01 or\
     abs(c["pos"] % 32.0) < 0.01
    tension = self.state in ("BUILDUP", "BREAKDOWN",
          "LOW_ENERGY") or trend > 0.05
    if phrase_aligned or tension:
     self._unnamed_armed_beat = float(c["pos"])
     self.beats_to_drop = dist
     self.drop_source = "cue_sem_nome"
     self.drop_confidence = 0.72 if tension else 0.58
     break
  self.drop_armed = self.beats_to_drop is not None\
   and self.beats_to_drop <= 32.0
  if future:
   self.next_cue_name = future[0].get("name")
   self.beats_to_next_cue = future[0]["pos"] - beatpos
  elif countdown is not None:
   self.next_cue_name = countdown_name
   self.beats_to_next_cue = float(countdown)
  else:
   self.next_cue_name = countdown_name
   self.beats_to_next_cue = None
  fired = False
  if prev_bp is not None:
   for c in cues:
    if prev_bp < c["pos"] <= beatpos and\
      self._cue_kind(c.get("name")) == "drop":
     fired = self._fire_drop(c["pos"], ts_at(c["pos"]), bpm,
           reason="cue nomeado de drop",
           score=0.95) or fired
  if not fired and self._prev_countdown is not None\
    and self._cue_kind(self._prev_countdown_name) == "drop"\
    and self._prev_countdown <= 1.0\
    and (countdown is None
     or float(countdown) > self._prev_countdown + 4.0)\
    and energy >= 55.0:
   beat_dur = 60.0 / bpm if bpm > 20 else 0.5
   est_beat = round(self._prev_countdown_beatpos
       + self._prev_countdown)
   est_ts = self._prev_countdown_now\
    + self._prev_countdown * beat_dur
   fired = self._fire_drop(est_beat, est_ts, bpm,
         reason="countdown de cue de drop",
         score=0.9)
  if not fired and not has_drop_cue\
    and analysis_drop_beat is not None\
    and prev_bp is not None\
    and prev_bp < float(analysis_drop_beat) <= beatpos\
    and energy >= 40.0:
   fired = self._fire_drop(float(analysis_drop_beat),
         ts_at(float(analysis_drop_beat)), bpm,
         reason="análise da faixa + energia",
         score=0.8,
         signals={"energy": round(energy, 1)})
  self._prev_countdown = float(countdown) if countdown is not None\
   else None
  self._prev_countdown_name = countdown_name
  self._prev_countdown_beatpos = beatpos
  self._prev_countdown_now = now
  if not fired:
   for cand_beat in sorted(list(self._pending_candidates)):
    if beatpos < cand_beat + 0.38:
     continue
    cand = self._pending_candidates.pop(cand_beat)
    if beatpos > cand_beat + 1.5:
     continue
    score, reasons, signals = self._drop_candidate_score(
     cand, energy, trend, analysis_drop_beat)
    self.drop_score = round(score, 3)
    if score >= signals.pop("threshold"):
     fired = self._fire_drop(
      float(cand_beat), cand["ts"], bpm,
      reason="impacto multi-sinal: " + ", ".join(reasons),
      score=score, signals=signals)
     self.drop_reasons = reasons
     break
  if filt is not None:
   self._filter_hist.append((beatpos, float(filt)))
   self._filter_hist = [(b, f) for b, f in self._filter_hist
        if beatpos - b <= 8.0]
  filter_opening = False
  if filt is not None and float(filt) < 0.48 and self._filter_hist:
   old = self._filter_hist[0][1]
   filter_opening = float(filt) - old > 0.03 or trend > 0.1
  eq_cut = eq_low is not None and float(eq_low) < 0.35
  cur_vol = s.get("song_event_current_volume")
  next_vol = s.get("song_event_next_volume")
  song_rise = cur_vol is not None and next_vol is not None\
   and float(next_vol) > float(cur_vol) + 0.15
  if energy >= 55.0:
   self._was_high_recently_beat = beatpos
  desired = self._desired_state(
   energy, low, mid, trend, filter_opening, eq_cut, song_rise,
   beatpos)
  if self.silence and self.state not in ("IDLE", "DROP"):
   desired = self.state
  if desired != self._desired:
   self._desired = desired
   self._desired_since_beat = beatpos
  if not fired and desired != self.state:
   since = self._state_since_beat
   held = beatpos - since if since is not None else 999.0
   min_beats = self.MIN_BEATS.get(self.state, 4.0)
   from_idle = self.state == "IDLE"
   weak_swap = desired in ("LOW_ENERGY", "GROOVE", "HIGH_ENERGY")\
    and self.state in ("LOW_ENERGY", "GROOVE", "HIGH_ENERGY")
   persisted = beatpos - (self._desired_since_beat or beatpos)
   phrase_ok = True
   if weak_swap and not from_idle and crossed_bar_beat is not None:
    level = {"LOW_ENERGY": 0, "GROOVE": 1, "HIGH_ENERGY": 2}
    strong = abs(level[desired] - level[self.state]) == 2\
     or energy >= 80.0 or energy <= 40.0 or persisted >= 8.0\
     or (desired == "GROOVE" and energy <= 68.0)
    phrase_ok = crossed_bar_beat % 16 == 0 or strong
   if held >= min_beats and phrase_ok and\
     (from_idle or crossed_bar_beat is not None):
    at_beat = beatpos if from_idle else crossed_bar_beat
    at_ts = now if from_idle else ts_at(crossed_bar_beat)
    self._set_state(
     desired, at_beat, at_ts,
     self._desired_reason or desired,
     {"energy": round(energy, 1), "low": round(low, 3),
     "mid": round(mid, 3), "trend": round(trend, 3),
     "buildup_score": self._buildup_score})
    if desired == "BUILDUP":
     self._emit("buildup_start", at_beat, at_ts)
    elif desired == "BREAKDOWN":
     self._emit("breakdown_start", at_beat, at_ts)
  self._prev_beatpos = beatpos
  self._prev_now = now
  return self._snapshot(now, beatpos)
 def _desired_state(self, energy, low, mid, trend, filter_opening,
     eq_cut, song_rise, beatpos):
  cur = self.state
  rows = [v for k, v in self._beat_samples.items()
    if beatpos - 64 <= k <= beatpos]
  energies = sorted(r.get("energy", 0.0) for r in rows)
  lows = sorted(r.get("low", 0.0) for r in rows)
  e_p90 = _percentile(energies, 0.90) if energies else 80.0
  low_p75 = _percentile(lows, 0.75) if lows else 0.6
  if cur == "DROP":
   held = beatpos - (self._drop_beat or beatpos)
   if held >= 4.0 and energy < 0.45 * max(e_p90, 1.0)\
     and low < 0.35 * max(low_p75, 0.01):
    self._desired_reason = "fake drop: energia colapsou"
    return "BREAKDOWN"
   if held < self.MIN_BEATS["DROP"]:
    return "DROP"
   return "HIGH_ENERGY" if energy >= max(60.0, 0.72 * e_p90)\
    else "GROOVE"
  low_gone = low <= max(0.16, 0.38 * low_p75)
  if low_gone and mid >= 0.20 and energy <= max(58.0, 0.72 * e_p90)\
    and trend < 0.12 and not filter_opening:
   self._desired_reason = "grave sumiu com médio presente"
   return "BREAKDOWN"
  bars = {}
  for k, r in self._beat_samples.items():
   if beatpos - 32 <= k < beatpos:
    bars.setdefault(k // 4, []).append(r.get("energy", 0.0))
  bar_means = [sum(v) / len(v) for _, v in sorted(bars.items())
     if len(v) >= 3]
  bar_slope = 0.0
  if len(bar_means) >= 3:
   bar_slope = (bar_means[-1] - bar_means[0]) / max(
    1, len(bar_means) - 1)
  score = 0.0
  why = []
  if trend >= 0.12:
   score += 0.25; why.append("energia subindo")
  if bar_slope >= 3.0:
   score += 0.25; why.append("compassos subindo")
  if filter_opening:
   score += 0.20; why.append("filtro abrindo")
  if eq_cut:
   score += 0.15; why.append("grave cortado")
  if song_rise:
   score += 0.15; why.append("song_event sobe")
  if self.drop_armed and self.beats_to_drop is not None\
    and self.beats_to_drop <= 32.0:
   score += 0.30; why.append("drop armado à frente")
  if low_gone and energy >= 30.0:
   score += 0.10; why.append("tensão sem grave")
  if getattr(self, "_analysis_segment", None) == "BUILDUP":
   score += 0.35; why.append("mapa da faixa: buildup")
  if getattr(self, "_analysis_segment", None) == "BREAKDOWN"\
    and energy < max(62.0, 0.75 * e_p90):
   self._desired_reason = "mapa da faixa: breakdown"
   return "BREAKDOWN"
  self._buildup_score = round(score, 3)
  if energy >= 26.0 and energy < max(88.0, 0.95 * e_p90)\
    and score >= 0.45:
   self._desired_reason = "buildup: " + ", ".join(why)
   return "BUILDUP"
  if cur == "BREAKDOWN" and energy < max(46.0, 0.58 * e_p90)\
    and low < 0.55 * max(low_p75, 0.01):
   self._desired_reason = "breakdown sustentado"
   return "BREAKDOWN"
  if energy <= max(32.0, 0.42 * e_p90)\
    and beatpos - self._was_high_recently_beat <= 64.0\
    and mid >= 0.13:
   self._desired_reason = "energia baixa após trecho alto"
   return "BREAKDOWN"
  high_enter = max(68.0, 0.86 * e_p90) if cur != "HIGH_ENERGY"\
   else max(60.0, 0.74 * e_p90)
  if energy >= high_enter:
   self._desired_reason = "energia alta sustentada"
   return "HIGH_ENERGY"
  groove_enter = max(36.0, 0.46 * e_p90)
  if energy >= groove_enter and low >= max(0.16, 0.30 * low_p75):
   self._desired_reason = "groove estável"
   return "GROOVE"
  self._desired_reason = "energia baixa"
  return "LOW_ENERGY"
 def _snapshot(self, now, beatpos):
  return {
   "musical_state": self.state,
   "drop_detected": now < self._drop_pulse_until,
   "drop_armed": bool(self.drop_armed),
   "beats_to_drop": (round(self.beats_to_drop, 3)
       if self.beats_to_drop is not None else None),
   "next_cue_name": self.next_cue_name,
   "beats_to_next_cue": (round(self.beats_to_next_cue, 3)
        if self.beats_to_next_cue is not None
        else None),
   "phrase_beat": int(math.floor(beatpos)) % 16,
   "silence": bool(self.silence),
   "silence_stage": int(self.silence_stage),
   "events": self.recent_events(),
   "event_seq": self.event_seq,
   "state_reason": self.state_reason,
   "last_transition": self.last_transition,
   "drop_score": self.drop_score,
   "drop_source": self.drop_source,
   "drop_confidence": self.drop_confidence,
   "next_drop_beat": (
    round(beatpos + self.beats_to_drop, 3)
    if self.beats_to_drop is not None else None),
  }
def _percentile(sorted_vals, frac):
 if not sorted_vals:
  return 0.0
 idx = min(len(sorted_vals) - 1,
   max(0, int(round(frac * (len(sorted_vals) - 1)))))
 return sorted_vals[idx]
def _downsample_mono(samples, rate, target_rate=11025):
 pass
 factor = max(1, int(round(rate / float(target_rate))))
 if factor == 1:
  return samples, rate
 try:
  import numpy as np
  arr = np.frombuffer(samples.tobytes(), dtype=np.float32)
  n = (len(arr) // factor) * factor
  out = array.array("f")
  out.frombytes(arr[:n].reshape(-1, factor).mean(axis=1)
     .astype(np.float32).tobytes())
  return out, rate // factor
 except Exception:
  pass
 out = array.array("f")
 n = len(samples)
 for i in range(0, n - factor + 1, factor):
  out.append(sum(samples[i:i + factor]) / factor)
 return out, rate // factor
def _decode_wav(path):
 with wave.open(path, "rb") as wf:
  channels = max(1, wf.getnchannels())
  width = wf.getsampwidth()
  rate = wf.getframerate()
  total = wf.getnframes()
  mono = array.array("f")
  remaining = min(total, rate * 1200)
  while remaining > 0:
   frames = wf.readframes(min(65536, remaining))
   if not frames:
    break
   got = len(frames) // (width * channels)
   remaining -= got
   if width == 2:
    vals = array.array("h")
    vals.frombytes(frames[:got * channels * 2])
    if sys.byteorder == "big":
     vals.byteswap()
    scale = 1.0 / 32768.0
    if channels == 1:
     mono.extend(v * scale for v in vals)
    else:
     mono.extend(
      sum(vals[i:i + channels]) / channels * scale
      for i in range(0, len(vals), channels))
   elif width == 1:
    scale = 1.0 / 128.0
    for i in range(0, got * channels, channels):
     mono.append((sum(frames[i:i + channels]) / channels
        - 128) * scale)
   elif width == 4:
    vals = array.array("i")
    vals.frombytes(frames[:got * channels * 4])
    if sys.byteorder == "big":
     vals.byteswap()
    scale = 1.0 / 2147483648.0
    mono.extend(
     sum(vals[i:i + channels]) / channels * scale
     for i in range(0, len(vals), channels))
   elif width == 3:
    scale = 1.0 / 8388608.0
    step = 3 * channels
    for i in range(0, got * step, step):
     acc = 0
     for c in range(channels):
      j = i + c * 3
      acc += int.from_bytes(frames[j:j + 3], "little",
           signed=True)
     mono.append(acc / channels * scale)
   else:
    return (None, None, "wav: sample width %d" % width)
 if not mono or rate <= 0:
  return (None, None, "wav vazio")
 samples, rate = _downsample_mono(mono, rate)
 return (samples, rate, "wave (stdlib)")
def decode_audio_file(path):
 pass
 if not path or not os.path.isfile(path):
  return (None, None, "arquivo não encontrado")
 ext = os.path.splitext(path)[1].lower()
 if ext == ".wav":
  try:
   return _decode_wav(path)
  except Exception as exc:
   return (None, None, "wav ilegível: %s" % exc)
 try:
  import soundfile
  import numpy as np
  mono = array.array("f")
  with soundfile.SoundFile(path) as fh:
   rate = int(fh.samplerate)
   max_frames = rate * 1200
   read = 0
   while read < max_frames:
    block = fh.read(min(65536, max_frames - read),
        dtype="float32", always_2d=True)
    if len(block) == 0:
     break
    read += len(block)
    mono.frombytes(block.mean(axis=1)
       .astype(np.float32).tobytes())
  if not mono:
   return (None, None, "soundfile: arquivo vazio")
  samples, rate = _downsample_mono(mono, rate)
  return (samples, rate, "soundfile")
 except ImportError:
  pass
 except Exception as exc:
  return (None, None, "soundfile falhou: %s" % exc)
 try:
  import miniaudio
  decoded = miniaudio.decode_file(path)
  raw = array.array("f")
  raw.frombytes(decoded.samples.tobytes())
  channels = max(1, decoded.nchannels)
  if channels > 1:
   import numpy as np
   arr = np.frombuffer(raw.tobytes(), dtype=np.float32)
   n = (len(arr) // channels) * channels
   raw = array.array("f")
   raw.frombytes(arr[:n].reshape(-1, channels).mean(axis=1)
      .astype(np.float32).tobytes())
  samples, rate = _downsample_mono(raw, int(decoded.sample_rate))
  return (samples, rate, "miniaudio")
 except ImportError:
  pass
 except Exception as exc:
  return (None, None, "miniaudio falhou: %s" % exc)
 try:
  import shutil
  ffmpeg = shutil.which("ffmpeg")
  if ffmpeg:
   proc = subprocess.run(
    [ffmpeg, "-v", "error", "-i", path, "-t", "1200",
    "-ac", "1", "-ar", "11025", "-f", "f32le", "-"],
    timeout=120, capture_output=True)
   if proc.returncode == 0 and proc.stdout:
    raw = array.array("f")
    raw.frombytes(proc.stdout[:len(proc.stdout) // 4 * 4])
    return (raw, 11025, "ffmpeg")
 except Exception:
  pass
 return (None, None,
   "sem decoder para %s — instalando soundfile automaticamente; "
   "se não ligar, confira a internet do PC" % (ext or "formato"))
def analyze_samples(samples, rate, bpm, anchor_beat, anchor_time_s):
 pass
 result = {"ready": False, "drops": [], "silences": [],
   "duration_s": 0.0, "low_estimated": True}
 if not samples or not rate or not bpm or bpm <= 20:
  return result
 beat_dur = 60.0 / float(bpm)
 duration_s = len(samples) / float(rate)
 result["duration_s"] = round(duration_s, 2)
 hop = max(64, int(rate * beat_dur / 4.0))
 n_frames = len(samples) // hop
 if n_frames < 16:
  return result
 frame_beats = [anchor_beat + ((i * hop / float(rate))
        - anchor_time_s) / beat_dur
    for i in range(n_frames)]
 rms = []
 low = []
 try:
  import numpy as np
  arr = np.frombuffer(samples.tobytes(), dtype=np.float32)
  blocks = arr[:n_frames * hop].reshape(n_frames, hop)
  rms = [float(v) for v in np.sqrt(np.mean(blocks ** 2, axis=1))]
  win = 1024
  freqs = np.fft.rfftfreq(win, d=1.0 / rate)
  mask = (freqs >= 20) & (freqs < 180)
  padded = np.concatenate([np.zeros(win // 2, dtype=np.float32),
        arr, np.zeros(win // 2, dtype=np.float32)])
  window = np.hanning(win).astype(np.float32)
  for i in range(n_frames):
   start = i * hop
   seg = padded[start:start + win]
   if len(seg) < win:
    seg = np.pad(seg, (0, win - len(seg)))
   spec = np.abs(np.fft.rfft(seg * window))
   low.append(float(np.sqrt(np.mean(spec[mask] ** 2)))
     if mask.any() else 0.0)
  p90_rms = _percentile(sorted(rms), 0.90) or 1e-9
  p90_low = _percentile(sorted(low), 0.90) or 1e-9
  low = [v * p90_rms / p90_low for v in low]
  result["low_estimated"] = False
 except ImportError:
  for i in range(n_frames):
   seg = samples[i * hop:(i + 1) * hop:4]
   rms.append(math.sqrt(sum(v * v for v in seg)
        / max(1, len(seg))))
  # Sem NumPy, separar grave do RMS total. Dois polos em cascata
  # após remoção de DC. Estado contínuo entre janelas de 1/4 de beat.
  result["bass_filter"] = 1
  dc = first = second = 0.0
  hp = 1.0 - math.exp(-2 * math.pi * 20 / rate)
  lp = 1.0 - math.exp(-2 * math.pi * 155 / rate)
  for i in range(n_frames):
   power = 0.0
   for sample in samples[i * hop:(i + 1) * hop]:
    dc += hp * (sample - dc)
    first += lp * (sample - dc - first)
    second += lp * (first - second)
    power += second * second
   low.append(math.sqrt(power / hop))
 p90_rms = _percentile(sorted(rms), 0.90)
 p90_low = _percentile(sorted(low), 0.90)
 if p90_rms < 0.01:
  return result
 silence_thr = max(0.012, 0.07 * p90_rms)
 blip_thr = max(0.03, 0.16 * p90_rms)
 min_silence_beats = max(SilenceDetector.BLACKOUT_MIN_BEATS,
       SilenceDetector.BLACKOUT_MIN_S / beat_dur)
 min_frames = int(math.ceil(min_silence_beats * 4.0))
 runs = []
 run_start = None
 for i in range(n_frames + 1):
  quiet = i < n_frames and rms[i] < silence_thr
  if quiet and run_start is None:
   run_start = i
  elif not quiet and run_start is not None:
   runs.append([run_start, i])
   run_start = None
 merged_runs = []
 for run in runs:
  if merged_runs and run[0] - merged_runs[-1][1] <= 2 and\
    all(rms[j] < blip_thr
     for j in range(merged_runs[-1][1], run[0])):
   merged_runs[-1][1] = run[1]
  else:
   merged_runs.append(list(run))
 silences = []
 for start_i, end_i in merged_runs:
  if end_i - start_i >= min_frames:
   start_beat = frame_beats[start_i]
   end_beat = frame_beats[end_i - 1] + 0.25
   silences.append({
    "start_beat": round(start_beat, 3),
    "end_beat": round(end_beat, 3),
    "duration_beats": round(end_beat - start_beat, 3)})
 result["silences"] = silences
 bars = {}
 for i in range(n_frames):
  bar = int(math.floor(frame_beats[i] / 4.0))
  acc = bars.setdefault(bar, [0.0, 0.0, 0])
  acc[0] += low[i]
  acc[1] += rms[i]
  acc[2] += 1
 bar_low = {b: v[0] / v[2] for b, v in bars.items() if v[2] >= 8}
 bar_rms = {b: v[1] / v[2] for b, v in bars.items() if v[2] >= 8}
 drops = []
 for bar in sorted(bar_low):
  prev = bar - 1
  if prev not in bar_low:
   continue
  cur_low, prev_low = bar_low[bar], bar_low[prev]
  ratio = cur_low / max(prev_low, 1e-6)
  if prev_low <= 0.45 * p90_low and cur_low >= 0.62 * p90_low\
    and cur_low - prev_low >= 0.30 * p90_low\
    and ratio >= 1.7 and bar_rms[bar] >= 0.5 * p90_rms:
   drops.append({"beat": float(bar * 4),
      "strength": round(ratio, 2)})
 merged = []
 for d in drops:
  if merged and d["beat"] - merged[-1]["beat"] < 8.0:
   if d["strength"] > merged[-1]["strength"]:
    merged[-1] = d
  else:
   merged.append(d)
 result["drops"] = merged
 for d in merged:
  d["time_s"] = round(anchor_time_s
       + (d["beat"] - anchor_beat) * beat_dur, 3)
 for seg in silences:
  seg["start_s"] = round(anchor_time_s
       + (seg["start_beat"] - anchor_beat)
       * beat_dur, 3)
  seg["end_s"] = round(anchor_time_s
       + (seg["end_beat"] - anchor_beat)
       * beat_dur, 3)
 drop_bars = {int(d["beat"] // 4) for d in merged}
 segments = []
 for bar in sorted(bar_low):
  e = bar_rms[bar] / max(p90_rms, 1e-9)
  lo = bar_low[bar] / max(p90_low, 1e-9)
  if bar in drop_bars:
   kind = "DROP"
  elif any(1 <= (db - bar) <= 8 for db in drop_bars) and lo < 0.75:
   kind = "BUILDUP"
  elif lo < 0.32 and e < 0.62:
   kind = "BREAKDOWN"
  elif e >= 0.78 and lo >= 0.55:
   kind = "HIGH_ENERGY"
  elif e >= 0.45:
   kind = "GROOVE"
  else:
   kind = "LOW_ENERGY"
  start_beat = float(bar * 4)
  seg = {"kind": kind, "start_beat": start_beat,
   "end_beat": start_beat + 4.0,
   "start_s": round(anchor_time_s
        + (start_beat - anchor_beat)
        * beat_dur, 3),
   "energy": round(float(e), 3), "low": round(float(lo), 3)}
  if segments and segments[-1]["kind"] == kind and\
    abs(segments[-1]["end_beat"] - start_beat) < 0.01:
   segments[-1]["end_beat"] = seg["end_beat"]
  else:
   segments.append(seg)
 result["segments"] = segments
 result["ready"] = True
 return result
def analysis_payload(result, beatpos):
 pass
 empty = {"ready": False, "beats_to_drop": None,
   "beats_to_silence": None, "next_drop_beat": None,
   "next_silence_duration_beats": None,
   "segment_now": None, "segment_next": None}
 if not result or not result.get("ready"):
  return empty, None
 next_drop = None
 strength = None
 for d in result.get("drops") or []:
  if d["beat"] > beatpos - 0.5:
   next_drop = d["beat"]
   strength = d.get("strength")
   break
 beats_to_silence = None
 silence_duration = None
 for seg in result.get("silences") or []:
  if seg["start_beat"] > beatpos + 0.25:
   beats_to_silence = seg["start_beat"] - beatpos
   silence_duration = seg.get("duration_beats")
   if silence_duration is None:
    silence_duration = seg["end_beat"] - seg["start_beat"]
   break
  if seg["start_beat"] <= beatpos < seg["end_beat"]:
   beats_to_silence = 0.0
   silence_duration = seg["end_beat"] - beatpos
   break
 seg_now = seg_next = None
 for seg in result.get("segments") or []:
  if seg["start_beat"] <= beatpos < seg["end_beat"]:
   seg_now = seg["kind"]
  elif seg["start_beat"] > beatpos and seg_next is None:
   seg_next = {"kind": seg["kind"],
      "beats": round(seg["start_beat"] - beatpos, 3)}
 payload = {
  "ready": True,
  "segment_now": seg_now,
  "segment_next": seg_next,
  "beats_to_drop": (round(max(0.0, next_drop - beatpos), 3)
      if next_drop is not None else None),
  "beats_to_silence": (round(beats_to_silence, 3)
       if beats_to_silence is not None else None),
  "next_drop_beat": next_drop,
  "next_silence_duration_beats": (
   round(silence_duration, 3)
   if silence_duration is not None else None),
 }
 return payload, strength
def _analysis_cache_path():
 return os.environ.get(
  "FESTIVAL_ANALYSIS_CACHE",
  os.path.join(os.path.dirname(os.path.abspath(__file__)),
     ".festival_analysis_cache.json"))
class TrackAnalyzer:
 pass
 def __init__(self, cache_path=None):
  self._lock = threading.Lock()
  self._cache = {}
  self._pending = set()
  self._by_deck = {}
  self._current_key = None
  self._result = None
  self.last_reason = None
  self._reason_by_deck = {}
  self._pip_retried = set()
  self._cache_path = cache_path or _analysis_cache_path()
  self._run_sem = threading.Semaphore(1)
  try:
   with io.open(self._cache_path, encoding="utf-8") as fh:
    stored = json.load(fh)
   if isinstance(stored, dict):
    self._cache = {tuple(k.split("|")): v
       for k, v in stored.items()
       if isinstance(v, dict) and (not v.get("low_estimated", True)
          or v.get("bass_filter") == 1)}
  except Exception:
   self._cache = {}
 @staticmethod
 def _key(path, st, bpm):
  return (path, str(int(st.st_mtime)), str(st.st_size),
    "%.1f" % float(bpm))
 def _save_cache_locked(self):
  try:
   data = {"|".join(k): v
     for k, v in list(self._cache.items())[-400:]}
   tmp = self._cache_path + ".tmp"
   with io.open(tmp, "w", encoding="utf-8") as fh:
    json.dump(data, fh, separators=(",", ":"))
   os.replace(tmp, self._cache_path)
  except Exception:
   pass
 def _set_reason(self, deck, reason):
  self.last_reason = reason
  if deck is not None:
   self._reason_by_deck[deck] = reason
 def request(self, path, bpm, anchor_beat, anchor_time_s, deck=None):
  if not path:
   self._set_reason(deck, "aguardando caminho do arquivo "
        "do VirtualDJ")
   return
  if not bpm or bpm <= 20:
   self._set_reason(deck, "aguardando BPM da faixa")
   return
  try:
   st = os.stat(path)
  except OSError:
   self._set_reason(
    deck, "arquivo não encontrado no disco: %s "
     "(streaming, cache ou disco removido?)"
     % os.path.basename(path))
   return
  key = self._key(path, st, bpm)
  grid_offset = anchor_beat - anchor_time_s * bpm / 60.0
  with self._lock:
   self._current_key = key
   if key in self._cache:
    result = self._reanchor(self._cache[key], bpm, grid_offset)
    self._result = result
    if deck is not None:
     self._by_deck[deck] = (key, result)
    return
   if deck is not None:
    self._by_deck[deck] = (key, None)
   if key in self._pending:
    self._set_reason(deck, "decodificando/analisando "
         "a faixa…")
    return
   self._pending.add(key)
   self._set_reason(deck, "decodificando/analisando a faixa…")
  threading.Thread(
   target=self._run, name="track-analysis", daemon=True,
   args=(key, path, float(bpm), float(anchor_beat),
    float(anchor_time_s), deck)).start()
 @staticmethod
 def _reanchor(result, bpm, grid_offset):
  pass
  if not result or not result.get("ready"):
   return result
  beat_dur = 60.0 / float(bpm)
  out = dict(result)
  drops = []
  for d in result.get("drops") or []:
   beat = grid_offset + d.get("time_s", 0.0) / beat_dur
   beat = round(beat / 4.0) * 4.0
   drops.append(dict(d, beat=float(beat)))
  out["drops"] = drops
  silences = []
  for seg in result.get("silences") or []:
   sb = grid_offset + seg.get("start_s", 0.0) / beat_dur
   eb = grid_offset + seg.get("end_s", 0.0) / beat_dur
   silences.append(dict(seg, start_beat=round(sb, 3),
        end_beat=round(eb, 3),
        duration_beats=round(eb - sb, 3)))
  out["silences"] = silences
  segments = []
  for seg in result.get("segments") or []:
   sb = grid_offset + seg.get("start_s", 0.0) / beat_dur
   sb = round(sb / 4.0) * 4.0
   # Segmentos da mesma família já foram unidos na análise.
   length = max(4.0, seg["end_beat"] - seg["start_beat"])
   segments.append(dict(seg, start_beat=float(sb),
        end_beat=float(sb + length)))
  merged = []
  for seg in segments:
   if merged and merged[-1]["kind"] == seg["kind"] and\
     abs(merged[-1]["end_beat"] - seg["start_beat"]) < 0.01:
    merged[-1]["end_beat"] = seg["end_beat"]
   else:
    merged.append(seg)
  out["segments"] = merged
  out["from_cache"] = True
  return out
 def _run(self, key, path, bpm, anchor_beat, anchor_time_s, deck=None):
  with self._run_sem:
   self._run_inner(key, path, bpm, anchor_beat,
       anchor_time_s, deck)
 def _run_inner(self, key, path, bpm, anchor_beat, anchor_time_s,
    deck=None):
  _lower_thread_priority()
  result = {"ready": False, "drops": [], "silences": []}
  try:
   samples, rate, decoder = decode_audio_file(path)
   if samples is None:
    self._set_reason(deck, decoder)
    log("Análise da faixa indisponível: %s." % decoder)
    self._retry_after_pip(key, path, bpm, anchor_beat,
         anchor_time_s, deck)
   else:
    result = analyze_samples(samples, rate, bpm,
          anchor_beat, anchor_time_s)
    result["decoder"] = decoder
    if result.get("ready"):
     log("Mapa da faixa pronto (%s): %d drop(s), "
      "%d silêncio(s), %d segmento(s)."
      % (decoder, len(result["drops"]),
      len(result["silences"]),
      len(result.get("segments") or [])))
  except Exception as exc:
   self._set_reason(deck, "análise falhou: %s" % exc)
   log("Análise da faixa falhou (%s); seguindo sem ela." % exc)
  grid_offset = anchor_beat - anchor_time_s * bpm / 60.0
  with self._lock:
   self._pending.discard(key)
   if result.get("ready"):
    self._cache[key] = result
    self._save_cache_locked()
   if key == self._current_key:
    self._result = result
   # O DJ pode ter trocado de faixa durante a decodificação.
   if deck is not None and self._by_deck.get(deck, (None,))[0] == key:
    self._by_deck[deck] = (key, result)
 def _retry_after_pip(self, key, path, bpm, anchor_beat,
      anchor_time_s, deck):
  pass
  with self._lock:
   if key in self._pip_retried:
    return
   self._pip_retried.add(key)
  def _go():
   self._set_reason(deck, "decoder instalando…")
   if _try_pip_install():
    try:
     import importlib
     importlib.invalidate_caches()
    except Exception:
     pass
    with self._lock:
     self._pending.discard(key)
    self.request(path, bpm, anchor_beat, anchor_time_s,
       deck=deck)
   else:
    self._set_reason(
     deck, pip_status() or
     "sem decoder para o formato da faixa")
  threading.Thread(target=_go, name="decoder-pip",
      daemon=True).start()
 def current_result(self, deck=None):
  with self._lock:
   if deck is not None:
    return self._by_deck.get(deck, (None, None))[1]
   return self._result
 def status(self, deck=None):
  with self._lock:
   result = self._by_deck.get(deck, (None, None))[1]\
    if deck is not None else self._result
   deck_key = self._by_deck.get(deck, (None, None))[0]\
    if deck is not None else None
   pending = deck_key in self._pending if deck_key\
    else bool(self._pending)
   reason = self._reason_by_deck.get(deck) or self.last_reason
  if result and result.get("ready"):
   return {"ready": True,
     "reason": "mapa da faixa pronto (%s%s)" % (
      result.get("decoder", "decoder"),
      ", cache" if result.get("from_cache") else ""),
     "drops": len(result.get("drops") or []),
     "silences": len(result.get("silences") or [])}
  if pending:
   return {"ready": False,
     "reason": reason or "decodificando/analisando "
          "a faixa…",
     "drops": 0, "silences": 0}
  return {"ready": False,
    "reason": reason or pip_status() or
    "aguardando caminho do arquivo do VirtualDJ",
    "drops": 0, "silences": 0}
class LiveLearner:
 pass
 def __init__(self):
  self._lock = threading.Lock()
  self._tracks = {}
  self._cur_bar = None
  self._cur_track = None
 def observe(self, track_key, beatpos, energy, low):
  if not track_key:
   return
  bar = int(math.floor(beatpos / 4.0))
  with self._lock:
   bars = self._tracks.setdefault(track_key, {})
   acc = bars.setdefault(bar, [0.0, 0.0, 0])
   acc[0] = max(acc[0], energy)
   acc[1] = max(acc[1], low)
   acc[2] += 1
   if len(self._tracks) > 64:
    self._tracks.pop(next(iter(self._tracks)))
 def next_drop_beat(self, track_key, beatpos):
  pass
  if not track_key:
   return None
  with self._lock:
   bars = dict(self._tracks.get(track_key) or {})
  cur_bar = int(math.floor(beatpos / 4.0))
  for bar in sorted(bars):
   if bar <= cur_bar:
    continue
   prev = bars.get(bar - 1)
   if not prev:
    continue
   e, lo, _ = bars[bar]
   pe, plo, _ = prev
   if lo - plo >= 0.25 and e - pe >= 12.0:
    return float(bar * 4)
  return None
 def learned_bars(self, track_key):
  with self._lock:
   return len(self._tracks.get(track_key) or {})
def _deck_defaults():
 return {
  "beatpos": None, "beat_ts": 0.0, "playing": False,
  "play_query": None, "last_change": 0.0, "bpm": 0.0,
  "volume": None, "volume_at": 0.0, "controls": {}, "eq_low": None, "eq_mid": None, "eq_high": None,
  "filter": None, "title": None, "artist": None,
  "position_s": None, "remain_s": None, "total_s": None,
  "song_pos": None, "next_cue_name": None, "beats_to_next_cue": None,
  "cues": [], "song_event_current_volume": None,
  "song_event_next_volume": None,
  "filepath": None, "position_ts": 0.0,
  "bpm_absolute": 0.0, "firstbeat_s": None, "songlength_s": None,
  "filepath_status": "aguardando caminho do arquivo do VirtualDJ",
 }
class MusicState:
 def __init__(self):
  self.lock = threading.Lock()
  self.data = {
   "protocol_version": PROTOCOL_VERSION,
   "type": "music_update",
   "timestamp": 0.0,
   "source": "demo",
   "playing": False,
   "bpm": 0.0,
   "beat_phase": 0.0,
   "beat_number": 0,
   "beat_detected": False,
   "low_energy": 0.0,
   "mid_energy": 0.0,
   "high_energy": 0.0,
   "overall_energy": 0.0,
   "festival_energy": 0.0,
   "musical_state": "IDLE",
   "drop_detected": False,
   "energy_estimated": True,
   "deck": None,
   "source_timestamp": 0.0,
   "beat_age_ms": 0.0,
   "signal_quality": "demo",
   "track_title": None,
   "track_artist": None,
   "position_s": None,
   "remain_s": None,
   "total_s": None,
   "song_pos": None,
   "crossfader": None,
   "deck_volume": None,
   "master_level": None,
   "eq_low": None,
   "eq_mid": None,
   "eq_high": None,
   "filter": None,
   "next_cue_name": None,
   "beats_to_next_cue": None,
   "beats_to_drop": None,
   "drop_armed": False,
   "energy_trend": 0.0,
   "phrase_beat": 0,
   "events": [],
   "event_seq": 0,
   "silence": False,
   "silence_stage": 0,
   "instruments": {k: 0.0 for k in INSTRUMENTS},
   "audio_detail": None,
   "control_detail": None,
   "hand": {"filter": None, "eq_low": None, "eq_mid": None,
     "eq_high": None, "crossfader": None,
     "deck_volume": None},
   "auto_offset_ms": None,
   "auto_offset_confidence": 0.0,
   "analysis": {"ready": False, "beats_to_drop": None,
      "beats_to_silence": None,
      "next_drop_beat": None,
      "next_silence_duration_beats": None},
   "bridge_version": BRIDGE_VERSION,
   "state_reason": None, "last_transition": None,
   "drop_score": 0.0, "drop_source": None,
   "drop_confidence": 0.0, "next_drop_beat": None,
   "diagnostics": {},
  }
  self.vdj = {
   "connected": False, "last_success": 0.0, "audible_deck": None,
   "active_hint": None, "crossfader": None, "master_level": None,
   "spectrum": [None] * 8, "spectrum_at": 0.0,
   "decks": {1: _deck_defaults(), 2: _deck_defaults()},
  }
  self.audio = {"available": False, "signal": False, "low": 0.0,
     "mid": 0.0, "high": 0.0, "overall": 0.0, "rms": 0.0,
     "flux": 0.0, "bpm": 0.0, "beat_phase": 0.0,
     "beat_number": 0, "last_kick_ts": 0.0,
     "updated_at": 0.0, "detail": None, "detail_at": None,
     "fine_levels": {"low": 0.0, "bass": 0.0, "mid": 0.0,
         "snare": 0.0, "hat": 0.0},
     "fine_fluxes": {"kick": 0.0, "snare": 0.0,
         "hat": 0.0},
     "device": None, "reason": "ainda não ligou"}
  self.demo = {"beatpos": 0.0, "beat_phase": 0.0, "beat_number": 0,
     "low": 0.0, "mid": 0.0, "high": 0.0, "overall": 0.0,
     "filter": None, "cues": [], "updated_at": 0.0}
  self.queries_total = 0
  self.metadata_refresh = threading.Event()
  self.payload_json = "{}"
  self.payload_seq = -1
  self.frames = threading.Condition(self.lock)
  self.frame_id = 0
  self.sse_frame = b""
 def publish_locked(self):
  # Um pacote por tick para todos os clientes, sem fila por conexão.
  self.payload_json = json.dumps(self.data, separators=(",", ":"))
  self.payload_seq = self.data["event_seq"]
  self.sse_frame = ("data: " + self.payload_json + "\n\n").encode("utf-8")
  self.frame_id += 1
  self.frames.notify_all()
 def next_frame(self, previous, timeout=10.0):
  with self.frames:
   if not self.frames.wait_for(lambda: self.frame_id != previous, timeout):
    return previous, b": heartbeat\n\n"
   return self.frame_id, self.sse_frame
 def snapshot(self):
  with self.lock:
   return copy.deepcopy(self.data)
 def snapshot_json(self):
  with self.lock:
   return self.payload_json, self.payload_seq
STATE = MusicState()
class VdjUnavailable(Exception):
 pass
class VdjClient:
 def __init__(self, timeout=0.35, observe_connection=True):
  self.timeout = timeout
  self.observe_connection = observe_connection
  self._conn = None
 def _close(self):
  if self._conn is not None:
   try:
    self._conn.close()
   except Exception:
    pass
   self._conn = None
 def query_raw(self, script):
  pass
  path = "/query?" + urllib.parse.urlencode({"script": script})
  headers = {"Connection": "keep-alive"}
  if VDJ_PASSWORD:
   headers["Authorization"] = "Bearer " + VDJ_PASSWORD
  t0 = time.time()
  try:
   if self._conn is None:
    self._conn = http.client.HTTPConnection(
     VDJ_HOST, VDJ_PORT, timeout=self.timeout)
   self._conn.request("GET", path, headers=headers)
   resp = self._conn.getresponse()
   body = resp.read().decode("utf-8", errors="replace").strip()
   status = resp.status
   if resp.will_close:
    self._close()
  except Exception as exc:
   self._close()
   raise VdjUnavailable(str(exc))
  read_ts = (t0 + time.time()) / 2.0
  with STATE.lock:
   STATE.queries_total += 1
   if self.observe_connection:
    STATE.vdj["last_success"] = time.time()
    STATE.vdj["connected"] = True
  if status != 200:
   return (None, read_ts)
  return (body, read_ts)
 def query(self, script, parser):
  pass
  if CAPABILITIES.is_disabled(script):
   return (None, time.time())
  body, read_ts = self.query_raw(script)
  if body is None:
   ok, value = False, None
  else:
   ok, value = parser(body)
  if CAPABILITIES.record(script, ok):
   log("VirtualDJ: verbo '%s' não respondeu como esperado 3x; "
    "pausado por 60 s e retentado depois."
    % CapabilityCache.key_for(script))
  return (value if ok else None, read_ts)
def _vdj_alive():
 with STATE.lock:
  return time.time() - STATE.vdj["last_success"] < 5.0
def _audible_deck():
 with STATE.lock:
  return STATE.vdj["audible_deck"] or 1
def vdj_fast_thread():
 client = VdjClient(timeout=0.25)
 was_connected = False
 last_beatpos = {1: None, 2: None}
 period = 1.0 / 30.0
 cycle = 0
 while True:
  if FORCE_DEMO:
   time.sleep(0.5)
   continue
  cycle_start = time.time()
  cycle += 1
  try:
   audible = _audible_deck()
   decks = (audible,) if cycle % 3 else (1, 2)
   for deck in decks:
    beatpos, read_ts = client.query(
     "deck %d get_beatpos" % deck, parse_float)
    with STATE.lock:
     d = STATE.vdj["decks"][deck]
     if beatpos is not None:
      prev = last_beatpos[deck]
      if prev is None or abs(beatpos - prev) > 0.001:
       d["last_change"] = read_ts
      advancing = prev is not None\
       and 0.005 < beatpos - prev < 4.0
      d["beatpos"] = beatpos
      d["beat_ts"] = read_ts
      if advancing:
       d["playing"] = True
      elif read_ts - d["last_change"] > 0.35:
       d["playing"] = False
      last_beatpos[deck] = beatpos
   if not was_connected:
    log("VirtualDJ conectado (NetworkControlPlugin %s:%d)."
     % (VDJ_HOST, VDJ_PORT))
    was_connected = True
   elapsed = time.time() - cycle_start
   time.sleep(max(0.0, period - elapsed))
  except VdjUnavailable:
   if was_connected:
    log("VirtualDJ desconectou; tentando reconectar em "
     "segundo plano.")
    was_connected = False
   with STATE.lock:
    STATE.vdj["connected"] = False
    for d in STATE.vdj["decks"].values():
     d["playing"] = False
   time.sleep(1.5)
_SPECTRUM_BANDS = (1, 4, 7, 10, 14, 18, 23, 28)
def vdj_medium_thread():
 client = VdjClient(timeout=0.35)
 band_idx = 0
 rot_idx = 0
 eq_idx = 0
 next_band = 0.0
 next_rot = 0.0
 next_eq = 0.0
 while True:
  if FORCE_DEMO or not _vdj_alive():
   time.sleep(0.3)
   continue
  now = time.time()
  try:
   if now >= next_band:
    with STATE.lock:
     audio_on = STATE.audio["available"]\
      and STATE.audio["signal"]
    next_band = now + (0.25 if audio_on else 0.0625)
    band = _SPECTRUM_BANDS[band_idx % len(_SPECTRUM_BANDS)]
    value, _ = client.query(
     "deck master get_spectrum_band %d" % band,
     parse_normalized)
    with STATE.lock:
     STATE.vdj["spectrum"][band_idx % 8] = value
     if value is not None:
      STATE.vdj["spectrum_at"] = time.time()
    band_idx += 1
   if now >= next_rot:
    next_rot = now + 0.125
    item = rot_idx % 4
    rot_idx += 1
    if item in (0, 1):
     deck = item + 1
     value, volume_at = client.query(
      "deck %d get_volume" % deck, parse_normalized)
     with STATE.lock:
      STATE.vdj["decks"][deck]["volume"] = value
      STATE.vdj["decks"][deck]["volume_at"] = volume_at
    elif item == 2:
     value, _ = client.query("crossfader", parse_normalized)
     with STATE.lock:
      STATE.vdj["crossfader"] = value
    else:
     value, _ = client.query("get_vu_meter",
           parse_normalized)
     with STATE.lock:
      STATE.vdj["master_level"] = value
   if now >= next_eq:
    next_eq = now + 0.25
    deck = _audible_deck()
    verb = ("eq_low", "eq_mid", "eq_high", "filter")[eq_idx % 4]
    eq_idx += 1
    value, _ = client.query("deck %d %s" % (deck, verb),
          parse_normalized)
    with STATE.lock:
     STATE.vdj["decks"][deck][verb] = value
  except VdjUnavailable:
   time.sleep(0.5)
  wake = min(next_band, next_rot, next_eq)
  time.sleep(max(0.005, min(0.05, wake - time.time())))
def vdj_control_thread():
 # Additional <=8 read-only requests/s, never in the beat polling thread.
 # The grouped query brings all fields together; an unsupported format uses
 # a bounded round-robin of documented direct queries and capability cache.
 client = VdjClient(timeout=0.25, observe_connection=False)
 fallback = (("filter", "filter", _strict_unit),
  ("filter_active", "filter_activate", parse_bool),
  ("loop_active", "loop", parse_bool),
  ("effects_active", "effects_used 'deck'", parse_bool),
  ("loop_beats", "get_loop", _loop_beats))
 index = 0
 cycle = 0
 while True:
  if FORCE_DEMO or not _vdj_alive():
   time.sleep(0.3)
   continue
  t0 = time.monotonic()
  deck = _audible_deck()
  script = _control_bundle_script(deck)
  cycle += 1
  try:
   with STATE.lock:
    previous = STATE.vdj["decks"][deck]["controls"]
   needs_size = cycle % 6 == 0 and previous.get("loop_active", (False, 0))[0] and ("loop_beats" not in previous or time.time() - previous["loop_beats"][1] > 0.35)
   if not CAPABILITIES.is_disabled(script) and needs_size:
    value, at = client.query("deck %d get_loop" % deck, _loop_beats)
    with STATE.lock:
     previous = STATE.vdj["decks"][deck]["controls"]
     STATE.vdj["decks"][deck]["controls"] = dict(previous, loop_beats=(value, at))
   elif not CAPABILITIES.is_disabled(script):
    result, at = client.query(script, _parse_control_bundle)
    if result is not None:
     # Replace, not merge: invalid/missing fields must become unavailable.
     fresh = {k: (v, at) for k, v in result.items()}
     with STATE.lock:
      previous = STATE.vdj["decks"][deck]["controls"]
      if result.get("loop_active") and "loop_beats" not in fresh:
       old_size = previous.get("loop_beats")
       if old_size and old_size[0] is not None and 0 <= at - old_size[1] < 0.85:
        fresh["loop_beats"] = old_size
      STATE.vdj["decks"][deck]["controls"] = fresh
    else:
     with STATE.lock:
      STATE.vdj["decks"][deck]["controls"] = {}
   else:
    name, verb, parser = fallback[index % len(fallback)]
    index += 1
    value, at = client.query("deck %d %s" % (deck, verb), parser)
    with STATE.lock:
     previous = STATE.vdj["decks"][deck]["controls"]
     # Copy-on-write for the fusion thread's shallow per-deck snapshot.
     STATE.vdj["decks"][deck]["controls"] = dict(previous, **{name: (value, at)})
  except VdjUnavailable:
   with STATE.lock:
    STATE.vdj["decks"][deck]["controls"] = {}
   time.sleep(0.5)
  time.sleep(max(0.0, 0.125 - (time.monotonic() - t0)))

def derived_position_s(info, now=None):
 pass
 if not info:
  return None
 now = time.time() if now is None else now
 pos = info.get("position_s")
 if pos is not None:
  if info.get("playing") and info.get("position_ts"):
   pos = pos + max(0.0, now - info["position_ts"])
  return float(pos)
 if info.get("song_pos") is not None and info.get("songlength_s"):
  return float(info["song_pos"]) * float(info["songlength_s"])
 bpm_abs = info.get("bpm_absolute") or info.get("bpm") or 0.0
 if info.get("beatpos") is not None and bpm_abs > 20.0:
  first = info.get("firstbeat_s") or 0.0
  return float(first) + float(info["beatpos"]) * 60.0 / bpm_abs
 return None
def vdj_slow_thread():
 client = VdjClient(timeout=0.5)
 due = {}
 def is_due(key, interval):
  now = time.time()
  if now >= due.get(key, 0.0):
   due[key] = now + interval
   return True
  return False
 while True:
  if FORCE_DEMO or not _vdj_alive():
   time.sleep(0.3)
   continue
  deck = _audible_deck()
  try:
   for d in (1, 2):
    if is_due("bpm%d" % d, 2.0):
     value, _ = client.query("deck %d get_bpm" % d,
           parse_float)
     if value is not None and 40.0 <= value <= 260.0:
      with STATE.lock:
       STATE.vdj["decks"][d]["bpm"] = value
    if is_due("bpm_abs%d" % d, 6.0):
     value, _ = client.query(
      "deck %d get_bpm absolute" % d, parse_float)
     if value is not None and 40.0 <= value <= 260.0:
      with STATE.lock:
       STATE.vdj["decks"][d]["bpm_absolute"] = value
    if is_due("firstbeat%d" % d, 6.0):
     value, _ = client.query(
      "deck %d get_firstbeat" % d, parse_time_s)
     if value is not None and 0.0 <= value < 60.0:
      with STATE.lock:
       STATE.vdj["decks"][d]["firstbeat_s"] = value
    if is_due("songlength%d" % d, 6.0):
     value, _ = client.query(
      "deck %d get_songlength" % d, parse_float)
     if value is not None and 5.0 < value < 7200.0:
      with STATE.lock:
       STATE.vdj["decks"][d]["songlength_s"] = value
       if STATE.vdj["decks"][d]["total_s"] is None:
        STATE.vdj["decks"][d]["total_s"] = value
    if is_due("play%d" % d, 2.0):
     value, _ = client.query("deck %d play" % d, parse_bool)
     with STATE.lock:
      STATE.vdj["decks"][d]["play_query"] = value
   if is_due("time_elapsed", 3.0):
    for d in (deck, 2 if deck == 1 else 1):
     value, read_ts = client.query(
      "deck %d get_time 'elapsed'" % d, parse_elapsed_s)
     if value is not None:
      with STATE.lock:
       STATE.vdj["decks"][d]["position_s"] = value
       STATE.vdj["decks"][d]["position_ts"] = read_ts
   if is_due("time_remain", 3.0):
    value, _ = client.query(
     "deck %d get_time 'remain'" % deck, parse_time_s)
    if value is not None:
     with STATE.lock:
      STATE.vdj["decks"][deck]["remain_s"] = abs(value)
   if is_due("time_total", 6.0):
    value, _ = client.query(
     "deck %d get_time 'total'" % deck, parse_time_s)
    if value is not None and value > 0:
     with STATE.lock:
      STATE.vdj["decks"][deck]["total_s"] = value
   if is_due("song_pos", 3.0):
    for d in (deck, 2 if deck == 1 else 1):
     value, _ = client.query("deck %d song_pos" % d,
           parse_song_pos)
     if value is not None:
      with STATE.lock:
       STATE.vdj["decks"][d]["song_pos"] = value
   if is_due("cue_countdown", 1.0):
    value, _ = client.query("deck %d cue_countdown" % deck,
          parse_float)
    with STATE.lock:
     STATE.vdj["decks"][deck]["beats_to_next_cue"] = value
   if is_due("cue_countdown_name", 1.0):
    value, _ = client.query(
     "deck %d cue_countdown name" % deck, parse_text)
    with STATE.lock:
     STATE.vdj["decks"][deck]["next_cue_name"] = value
   if is_due("song_event_next", 4.0):
    value, _ = client.query(
     "deck %d get_song_event next volume" % deck,
     parse_normalized)
    with STATE.lock:
     STATE.vdj["decks"][deck][
      "song_event_next_volume"] = value
   if is_due("song_event_current", 4.0):
    value, _ = client.query(
     "deck %d get_song_event current volume" % deck,
     parse_normalized)
    with STATE.lock:
     STATE.vdj["decks"][deck][
      "song_event_current_volume"] = value
   if is_due("activedeck", 4.0):
    value, _ = client.query("get_activedeck", parse_int)
    with STATE.lock:
     STATE.vdj["active_hint"] = value\
      if value in (1, 2) else None
  except VdjUnavailable:
   time.sleep(0.5)
  time.sleep(0.05)
def vdj_metadata_thread():
 client = VdjClient(timeout=0.5)
 seen_titles = {}
 filepath_retry = {}
 while True:
  if FORCE_DEMO or not _vdj_alive():
   time.sleep(0.5)
   continue
  deck = _audible_deck()
  other = 2 if deck == 1 else 1
  try:
   title, _ = client.query("deck %d get_title" % deck, parse_text)
   artist, _ = client.query("deck %d get_artist" % deck,
         parse_text)
   other_title, _ = client.query("deck %d get_title" % other,
          parse_text)
   other_artist, _ = client.query(
    "deck %d get_artist" % other, parse_text)
   titles = {deck: title, other: other_title}
   now = time.time()
   with STATE.lock:
    known_fp = {d: STATE.vdj["decks"][d].get("filepath")
       for d in (1, 2)}
   changed = {d for d, t in titles.items()
     if seen_titles.get(d) != t}
   for d, t in titles.items():
    if t and not known_fp.get(d) and d not in changed\
      and now >= filepath_retry.get(d, (0.0, 0))[0]:
     changed.add(d)
   filepaths = {}
   statuses = {}
   for d in changed:
    fp = None
    for script in ("deck %d get_filepath" % d,
       "deck %d get_loaded_song 'fullpath'" % d,
       "deck %d get_loaded_song 'filepath'" % d):
     fp, _ = client.query(script, parse_filepath)
     if fp:
      break
    filepaths[d] = fp
    if fp:
     filepath_retry.pop(d, None)
     statuses[d] = "arquivo localizado: %s" %\
      os.path.basename(fp)
    elif titles.get(d):
     attempts = filepath_retry.get(d, (0.0, 0))[1] + 1
     delay = min(30.0, 2.0 * (2 ** min(attempts - 1, 4)))
     filepath_retry[d] = (now + delay, attempts)
     statuses[d] = (
      "aguardando caminho do arquivo do VirtualDJ "
      "(tentativa %d, nova em %.0f s; streaming ou "
      "deck ainda carregando?)" % (attempts, delay))
    else:
     filepath_retry.pop(d, None)
     statuses[d] = "deck sem faixa carregada"
   with STATE.lock:
    STATE.vdj["decks"][deck]["title"] = title
    STATE.vdj["decks"][deck]["artist"] = artist
    STATE.vdj["decks"][other]["title"] = other_title
    STATE.vdj["decks"][other]["artist"] = other_artist
    for d, fp in filepaths.items():
     if fp or seen_titles.get(d) != titles.get(d):
      STATE.vdj["decks"][d]["filepath"] = fp
     STATE.vdj["decks"][d]["filepath_status"] = statuses[d]
   cues_changed = deck in changed and\
    seen_titles.get(deck) != title
   for d in changed:
    seen_titles[d] = titles[d]
   if not cues_changed:
    wait_s = 3.0 if filepath_retry else 15.0
    STATE.metadata_refresh.wait(timeout=wait_s)
    STATE.metadata_refresh.clear()
    continue
   cues = []
   for n in range(1, 9):
    pos, _ = client.query(
     "deck %d cue_pos %d beats" % (deck, n), parse_float)
    name, _ = client.query(
     "deck %d cue_name %d" % (deck, n), parse_text)
    if pos is not None and (pos > 0 or name):
     cues.append({"pos": float(pos), "name": name})
    time.sleep(0.03)
   with STATE.lock:
    STATE.vdj["decks"][deck]["cues"] = cues
  except VdjUnavailable:
   time.sleep(0.5)
  STATE.metadata_refresh.wait(timeout=15.0)
  STATE.metadata_refresh.clear()
_PIP_STATE = {"status": None}
_PIP_LOCK = threading.Lock()
def _set_pip_status(status):
 with _PIP_LOCK:
  _PIP_STATE["status"] = status
def pip_status():
 with _PIP_LOCK:
  return _PIP_STATE["status"]
def _pip_marker_path():
 return os.path.join(os.path.dirname(os.path.abspath(__file__)),
      ".festival_pip_attempt_v2")
def _try_pip_install():
 pass
 if NO_PIP or not sys.platform.startswith("win"):
  return False
 marker = _pip_marker_path()
 try:
  if os.path.exists(marker) and\
    time.time() - os.path.getmtime(marker) < 86400:
   _set_pip_status("decoder/pacotes: já tentei instalar hoje "
       "e não rolou (confira a internet do PC)")
   log("Áudio: pacotes faltando e já tentei instalar hoje; "
    "seguindo sem áudio do sistema.")
   return False
  with io.open(marker, "w", encoding="utf-8") as fh:
   fh.write(time.strftime("%Y-%m-%d %H:%M:%S"))
 except Exception:
  pass
 import importlib.util
 wanted = [("pyaudiowpatch", "pyaudiowpatch"), ("numpy", "numpy"),
   ("soundfile", "soundfile"), ("miniaudio", "miniaudio")]
 missing = [pkg for mod, pkg in wanted
   if importlib.util.find_spec(mod) is None]
 if not missing:
  _set_pip_status(None)
  return True
 _set_pip_status("decoder instalando… (%s)" % ", ".join(missing))
 log("Instalando pacotes que faltam (%s) em segundo plano e "
  "prioridade baixa; o Bridge segue funcionando..."
  % ", ".join(missing))
 try:
  kwargs = {}
  if sys.platform.startswith("win"):
   kwargs["creationflags"] = 0x00004000
  proc = subprocess.run(
   [sys.executable, "-m", "pip", "install", "--quiet",
   "--disable-pip-version-check", "--no-input"] + missing,
   timeout=240, capture_output=True, text=True, **kwargs)
  if proc.returncode == 0:
   _set_pip_status(None)
   log("Áudio: pacotes instalados; ligando a captura.")
   return True
  _set_pip_status("decoder: instalação falhou (sem internet?)")
  log("Áudio: instalação falhou (sem internet?); seguindo sem "
   "áudio do sistema — o espectro do VirtualDJ cobre.")
 except Exception as exc:
  _set_pip_status("decoder: instalação falhou (%s)" % exc)
  log("Áudio: instalação não rolou (%s); seguindo sem áudio." % exc)
 return False
def _spectrum_band_stats(spectrum, prev_spectrum, mask):
 pass
 seg = spectrum[mask]
 if seg.size == 0:
  return (0.0, 0.0)
 level = float((seg ** 2).mean() ** 0.5)
 if prev_spectrum is None:
  return (level, 0.0)
 flux = float((seg - prev_spectrum[mask]).clip(min=0.0).mean())
 return (level, flux)
AUDIO_DETAIL_RANGES_HZ = ((20, 60), (60, 150), (150, 350), (350, 900),
                          (900, 2200), (2200, 5000), (5000, 10000), (10000, 18000))
AUDIO_DETAIL_WAVE_SIZE = 16
AUDIO_SILENCE_RMS = 0.004
AUDIO_DETAIL_MAX_AGE_S = 0.25

def _audio_unit(value):
 value = float(value)
 return round(max(0.0, min(1.0, value)), 4) if math.isfinite(value) else 0.0

def _audio_detail_payload(audio, now_mono):
 detail = audio.get("detail")
 sampled_at = audio.get("detail_at")
 if not audio.get("available") or detail is None or sampled_at is None:
  return None
 age = now_mono - sampled_at
 if not math.isfinite(age) or not 0.0 <= age <= AUDIO_DETAIL_MAX_AGE_S:
  return None
 return dict(detail, sample_age_ms=round(age * 1000.0, 1))

def _analysis_samples(np, block, previous_channel):
 # A soma L+R pode zerar quando o estéreo está em oposição de fase.
 # Conserva uma referência estável para o detector de kick legado.
 if block.shape[1] == 1:
  return 0, float(np.sqrt(np.mean(block[:, 0] ** 2)))
 power = np.mean(block ** 2, axis=0)
 strongest = int(np.argmax(power))
 chosen = previous_channel if power[previous_channel] * 1.25 >= power[strongest] else strongest
 return chosen, float(np.sqrt(power[strongest]))

def _capture_spectra(np, buffer, window, windowed, selected_channel):
 # Cada canal recebe a mesma janela. O máximo por bin mantém uma
 # banda que só existe num lado no seu nível original, sem cancelamento
 # de fase ou penalidade se o endpoint tiver canais vazios.
 np.multiply(buffer, window, out=windowed)
 spectra = np.abs(np.fft.rfft(windowed, axis=1))
 if spectra.shape[0] == 1:
  return spectra[0], spectra[0]
 return spectra[selected_channel], spectra.max(axis=0)

class AudioDetailAnalyzer:
 def __init__(self, np, freqs, window):
  self.np = np
  self.masks = [slice(int(a), int(b)) for a, b in zip(
   np.searchsorted(freqs, [lo for lo, _ in AUDIO_DETAIL_RANGES_HZ]),
   np.searchsorted(freqs, [hi for _, hi in AUDIO_DETAIL_RANGES_HZ]))]
  # Hann-windowed rFFT -> approximate per-band full-scale RMS (dBFS).
  self.fft_rms_scale = math.sqrt(2.0 / (window.size * float(np.sum(window ** 2))))
  self.previous = [0.0] * len(self.masks)
  self.transients = [0.0] * len(self.masks)

 def update(self, spectrum, samples, rms, dt):
  np = self.np
  silence = not math.isfinite(rms) or rms <= AUDIO_SILENCE_RMS
  bands = []
  hits = []
  decay = math.exp(-_clamp(dt, 0.001, 0.25) / 0.065)
  for i, mask in enumerate(self.masks):
   band_rms = float(np.linalg.norm(spectrum[mask])) * self.fft_rms_scale
   db = 20.0 * math.log10(max(1e-8, band_rms)) if math.isfinite(band_rms) else -160.0
   value = 0.0 if silence else _audio_unit((db + 60.0) / 48.0)
   rise = max(0.0, value - self.previous[i] - 0.035)
   hit = 0.0 if silence else _audio_unit(max(self.transients[i] * decay, rise * 2.5))
   self.previous[i] = value
   self.transients[i] = hit
   bands.append(value)
   hits.append(hit)
  # Dezesseis picos retificados; nenhuma amostra PCM é publicada.
  peaks = np.abs(samples).reshape(AUDIO_DETAIL_WAVE_SIZE, -1).max(axis=1)
  return {"bands": bands, "transients": hits,
          "wave": [_audio_unit(p) for p in peaks],
          "level": _audio_unit(rms), "silence": silence}

class MicroRhythm:
 # 5.3 ms hops at 48 kHz, independent of the 30 Hz visual bridge and beat grid.
 # Log spectral flux with a neighboring-bin maximum (SuperFlux-inspired):
 # a moving sustained pitch is not necessarily a new attack.
 HOP = 256
 WINDOW = 1024
 GROUPS = ((45, 340), (340, 3200), (3200, 16000))
 KEEP_S = 0.19

 def __init__(self, np, rate, channels):
  from collections import deque
  self.np = np
  self.rate = rate
  self.dt = self.HOP / rate
  self.buffer = np.zeros((channels, self.WINDOW), np.float32)
  self.window = np.hanning(self.WINDOW).astype(np.float32)
  freqs = np.fft.rfftfreq(self.WINDOW, 1.0 / rate)
  self.groups = tuple(slice(*np.searchsorted(freqs, bounds))
                      for bounds in self.GROUPS)
  self.previous = None
  self.level = np.zeros(3)
  self.floor = np.full(3, 0.028)
  self.release = np.zeros(3)
  self.last_group = [-10.0] * 3
  self.last = -10.0
  self.ema_gap = 0.0
  self.run = 0
  self.seq = 0
  self.last_capture = None
  self.history = deque(maxlen=9)

 def update(self, samples, end_at):
  np = self.np
  n = len(samples)
  if self.last_capture is not None and end_at - self.last_capture > 0.15:
   self.buffer.fill(0)
   self.previous = None
   self.level.fill(0)
   self.release.fill(0)
   self.history.clear()
   self.run = 0
  self.last_capture = end_at
  for i in range(0, n, self.HOP):
   block = samples[i:i + self.HOP]
   at = end_at - (n - i - len(block)) / self.rate
   self.buffer[:, :-self.HOP] = self.buffer[:, self.HOP:]
   self.buffer[:, -self.HOP:] = block.T
   energy = float(np.sqrt(np.max(np.mean(block ** 2, axis=0))))
   if not math.isfinite(energy) or energy < 0.0025:
    self.previous = None
    self.level *= 0.62
    self.release *= 0.60
    continue
   magnitude = np.abs(np.fft.rfft(self.buffer * self.window, axis=1)).max(axis=0)
   spec = np.log1p(magnitude * 2.5)
   prev = self.previous
   self.previous = spec
   if prev is None:
    prev = np.zeros_like(spec)
   near = np.maximum(np.maximum(prev[1:-1], prev[:-2]), prev[2:])
   flux = np.maximum(spec[1:-1] - near, 0)
   flux = np.pad(flux, (1, 1))
   candidates = []
   for g, group in enumerate(self.groups):
    part = np.maximum(spec[group] - prev[group], 0.0) if g == 0 else flux[group]
    if not part.size:
     continue
    level = float(np.linalg.norm(magnitude[group])) / 256.0
    rise = max(0.0, level - self.level[g])
    self.level[g] = level
    # Top bins preserve a narrow synth transient; average flux retains drums.
    novelty = 0.38 * float(part.max()) + 0.62 * float(part.mean()) + 4.8 * rise
    threshold = max((0.19, 0.17, 0.19)[g], 2.75 * self.floor[g])
    self.floor[g] += 0.035 * (min(novelty, threshold) - self.floor[g])
    moving_up = novelty >= self.release[g] * 1.15
    self.release[g] = max(novelty, self.release[g] * 0.61)
    if (level >= (0.0038, 0.0032, 0.0025)[g] and novelty >= threshold
        and (g != 0 or rise > 0.001)
        and moving_up and at - self.last_group[g] >= 0.027):
     strength = min(1.0, 0.26 + 0.46 * math.log(novelty / threshold))
     # Prefer the body of a strong low hit over its faint spectral leakage.
     priority = strength + (min(0.42, rise * 9.0) if g == 0 else 0.0)
     candidates.append((priority, strength, g))
   if candidates and at - self.last >= 0.031:
    _, strength, group = max(candidates)
    for _, _, g in candidates:
     self.last_group[g] = at
    gap = at - self.last
    # Track actual inter-onset intervals, not quarter/half-beat guesses.
    if 0.032 <= gap <= 0.30:
     self.ema_gap = gap if self.run < 2 else 0.38 * self.ema_gap + 0.62 * gap
     self.run += 1
    else:
     self.ema_gap = 0.0
     self.run = 1
    self.last = at
    self.seq += 1
    self.history.append((at, self.seq, group, strength,
                         self.ema_gap if self.run >= 3 else 0.0))
  while self.history and end_at - self.history[0][0] > self.KEEP_S:
   self.history.popleft()
  return [{"seq": seq, "band": band, "strength": _audio_unit(strength),
           "age_ms": round(max(0.0, end_at - at) * 1000, 1),
           "gap_ms": round(gap * 1000, 1)}
          for at, seq, band, strength, gap in self.history]

def _select_loopback(pa, wasapi, name):
 if name:
  matches = []
  for device in pa.get_loopback_device_info_generator():
   device_name = device["name"]
   suffix = " [Loopback]"
   output_name = device_name[:-len(suffix)] if device_name.endswith(suffix) else device_name
   if name in (device_name, output_name):
    matches.append(device)
  if len(matches) != 1:
   raise ValueError("FESTIVAL_AUDIO_DEVICE não corresponde a um único loopback WASAPI: %r" % name)
  return matches[0]
 speakers = pa.get_device_info_by_index(wasapi["defaultOutputDevice"])
 if not speakers.get("isLoopbackDevice"):
  for loopback in pa.get_loopback_device_info_generator():
   if speakers["name"] in loopback["name"]:
    return loopback
 return speakers

def audio_thread():
 if NO_AUDIO or FORCE_DEMO:
  log("Captura de áudio desligada por configuração.")
  return
 while True:
  try:
   import numpy as np
   import pyaudiowpatch as pyaudio
   break
  except Exception as exc:
   log("Áudio do sistema indisponível (%s)." % exc)
   if _try_pip_install():
    try:
     import importlib
     importlib.invalidate_caches()
    except Exception:
     pass
    continue
   return
 try:
  import soundfile
 except Exception:
  if _try_pip_install():
   try:
    import importlib
    importlib.invalidate_caches()
   except Exception:
    pass
 _audio_capture_loop(np, pyaudio)
def _audio_capture_loop(np, pyaudio):
 pa = None
 try:
  pa = pyaudio.PyAudio()
  wasapi = pa.get_host_api_info_by_type(pyaudio.paWASAPI)
  speakers = _select_loopback(pa, wasapi, AUDIO_DEVICE)
  rate = int(speakers["defaultSampleRate"])
  channels = max(1, int(speakers["maxInputChannels"]))
  stream = pa.open(format=pyaudio.paInt16, channels=channels,
      rate=rate, frames_per_buffer=1024, input=True,
      input_device_index=speakers["index"])
  log("Áudio do sistema capturando via loopback: %s (%d Hz)"
   % (speakers["name"], rate))
  with STATE.lock:
   STATE.audio["device"] = speakers["name"]
   STATE.audio["reason"] = "capturando loopback"
 except Exception as exc:
  log("Não consegui abrir o loopback de áudio (%s); seguindo sem ele."
   % exc)
  if pa is not None:
   try:
    pa.terminate()
   except Exception:
    pass
  with STATE.lock:
   STATE.audio.update(available=False, signal=False, detail=None,
       detail_at=None, reason="loopback não abriu: %s" % exc)
  return
 with STATE.lock:
  STATE.audio["available"] = True
 peaks = {"low": 1e-6, "mid": 1e-6, "high": 1e-6}
 smooth = {"low": 0.0, "mid": 0.0, "high": 0.0}
 buffer = np.zeros((channels, 2048), dtype=np.float32)
 windowed = np.empty_like(buffer)
 previous_block = np.zeros((1024, channels), dtype=np.float32)
 previous_channel = 0
 prev_spectrum = None
 flux_avg = 1e-6
 low_avg = 0.0
 last_onset = 0.0
 onset_intervals = []
 beat_number = 0
 beat_phase = 0.0
 bpm_est = 0.0
 last_t = time.time()
 window = np.hanning(2048).astype(np.float32)
 freqs = np.fft.rfftfreq(2048, d=1.0 / rate)
 detail_analyzer = AudioDetailAnalyzer(np, freqs, window)
 micro = MicroRhythm(np, rate, channels)
 def band_slice(lo, hi):
  return slice(int(np.searchsorted(freqs, lo)),
     int(np.searchsorted(freqs, hi)))
 masks = {"low": band_slice(20, 150), "mid": band_slice(150, 2000),
   "high": band_slice(2000, 12000)}
 fine_masks = {"low": band_slice(20, 120),
    "bass": band_slice(40, 250),
    "mid": band_slice(300, 3400),
    "snare": band_slice(1200, 6000),
    "hat": band_slice(6000, 14000)}
 fine_peaks = {k: 1e-6 for k in fine_masks}
 fine_flux_peaks = {k: 1e-6 for k in fine_masks}
 fine_flux_of = {"low": "kick", "snare": "snare", "hat": "hat"}
 while True:
  try:
   raw = stream.read(1024, exception_on_overflow=False)
  except Exception as exc:
   log("Captura de áudio interrompida (%s)." % exc)
   with STATE.lock:
    STATE.audio.update(available=False, signal=False, detail=None,
        detail_at=None, reason="captura interrompida: %s" % exc)
   try:
    stream.close()
   finally:
    pa.terminate()
   return
  sampled_at = time.monotonic()
  now = time.time()
  dt = max(1e-3, now - last_t)
  last_t = now
  samples = np.frombuffer(raw, dtype=np.int16).astype(np.float32).reshape(-1, channels)
  samples /= 32768.0
  if samples.shape[0] < 1024:
   samples = np.pad(samples, ((0, 1024 - samples.shape[0]), (0, 0)))
  samples = samples[:1024]
  channel, rms = _analysis_samples(np, samples, previous_channel)
  channel_changed = channel != previous_channel
  buffer[:, :1024] = previous_block.T
  buffer[:, 1024:] = samples.T
  previous_block, previous_channel = samples, channel
  spectrum, detail_spectrum = _capture_spectra(np, buffer, window, windowed, channel)
  detail = detail_analyzer.update(detail_spectrum, samples, rms, dt)
  if micro is not None:
   try:
    attacks = micro.update(samples, sampled_at)
    detail["micro"] = attacks if not detail["silence"] else []
   except Exception as exc:
    # Optional choreography must not take down the audio/VirtualDJ bridge.
    log("Análise de rajadas desligada; captura principal segue ativa (%s)." % exc)
    micro = None
  if prev_spectrum is not None and not channel_changed:
   flux = float(np.sum(np.maximum(
    spectrum - prev_spectrum, 0.0))) / (2048.0)
  else:
   flux = 0.0
  prev_for_fine = None if channel_changed else prev_spectrum
  prev_spectrum = spectrum
  flux_avg += (flux - flux_avg) * 0.05
  fine_levels = {}
  fine_fluxes = {}
  for name, mask in fine_masks.items():
   level, band_flux = _spectrum_band_stats(
    spectrum, prev_for_fine, mask)
   fine_peaks[name] = max(level, fine_peaks[name]
        * math.exp(-dt / 25.0), 1e-6)
   fine_levels[name] = min(1.0, level / fine_peaks[name])
   if name in fine_flux_of:
    fine_flux_peaks[name] = max(
     band_flux, fine_flux_peaks[name]
     * math.exp(-dt / 25.0), 1e-6)
    fine_fluxes[fine_flux_of[name]] = min(
     1.0, band_flux / fine_flux_peaks[name])
  raw_bands = {}
  for name, mask in masks.items():
   seg = spectrum[mask]
   raw_bands[name] = float(np.sqrt(np.mean(seg ** 2)))\
    if seg.size else 0.0
  for name, value in raw_bands.items():
   peaks[name] = max(value, peaks[name] * math.exp(-dt / 25.0), 1e-6)
   norm = min(1.0, value / peaks[name])
   alpha = 0.7 if norm > smooth[name] else 0.16
   smooth[name] += (norm - smooth[name]) * alpha
  overall = min(1.0, 0.55 * smooth["low"] + 0.30 * smooth["mid"]
     + 0.15 * smooth["high"])
  signal = rms > AUDIO_SILENCE_RMS
  low_now = raw_bands["low"]
  low_avg += (low_now - low_avg) * 0.06
  kick_ts = now - 1024.0 / rate
  if signal and low_now > low_avg * 1.45\
    and flux > flux_avg * 1.3 and now - last_onset > 0.25:
   if last_onset > 0:
    interval = kick_ts - last_onset
    if 0.30 <= interval <= 1.0:
     onset_intervals.append(interval)
     onset_intervals = onset_intervals[-16:]
     med = sorted(onset_intervals)[len(onset_intervals) // 2]
     bpm_est = 60.0 / med
   last_onset = kick_ts
   beat_number += 1
   beat_phase = 0.0
  elif bpm_est > 0:
   beat_phase = min(1.0, beat_phase + dt * bpm_est / 60.0)
  with STATE.lock:
   STATE.audio.update(
    signal=signal, low=smooth["low"], mid=smooth["mid"],
    high=smooth["high"], overall=overall if signal else 0.0,
    rms=rms, flux=flux, bpm=bpm_est, beat_phase=beat_phase,
    beat_number=beat_number, last_kick_ts=last_onset,
    updated_at=now, detail=detail, detail_at=sampled_at, fine_levels=fine_levels,
    fine_fluxes=fine_fluxes)
def _demo_cues(beatpos):
 base = math.floor(beatpos / DEMO_CYCLE_BEATS) * DEMO_CYCLE_BEATS
 cues = []
 for cycle_start in (base, base + DEMO_CYCLE_BEATS):
  cues.append({"pos": float(cycle_start), "name": "Drop"})
  cues.append({"pos": float(cycle_start + 32), "name": "Break"})
  cues.append({"pos": float(cycle_start + 60), "name": "Silence"})
  cues.append({"pos": float(cycle_start + 64), "name": "Drop"})
 return cues
def demo_thread():
 start = time.time() - 88.0 * 60.0 / DEMO_BPM
 while True:
  now = time.time()
  beatpos = (now - start) * DEMO_BPM / 60.0
  beat_number = int(math.floor(beatpos))
  phase = beatpos - beat_number
  cycle = beatpos % DEMO_CYCLE_BEATS
  pulse = (1.0 - phase) ** 3
  if cycle < 16:
   base, low_base, filt = 0.92, 0.95, 0.5
  elif cycle < 32:
   base, low_base, filt = 0.62, 0.68, 0.5
  elif cycle < 48:
   base, low_base, filt = 0.30, 0.08, 0.5
  elif cycle < 60:
   k = (cycle - 48) / 12.0
   base, low_base = 0.42 + 0.42 * k, 0.22 + 0.30 * k
   filt = 0.30 + 0.20 * k
  elif cycle < 64:
   base, low_base, filt = 0.01, 0.01, 0.5
  elif cycle < 80:
   base, low_base, filt = 0.94, 0.96, 0.5
  elif cycle < 88:
   base, low_base, filt = 0.50, 0.45, 0.5
  else:
   k = (cycle - 88) / 8.0
   base, low_base = 0.50 + 0.28 * k, 0.40 + 0.20 * k
   filt = 0.32 + 0.18 * k
  low = min(1.0, low_base * (0.72 + 0.50 * pulse))
  mid = 0.38 if 32 <= cycle < 48 else min(1.0, base * 0.90)
  high = min(1.0, base * 0.75 * (0.8 + 0.4 * ((phase * 2) % 1.0)))
  overall = min(1.0, 0.55 * low + 0.30 * mid + 0.15 * high)
  with STATE.lock:
   STATE.demo.update(beatpos=beatpos, beat_phase=phase,
       beat_number=beat_number, low=low, mid=mid,
       high=high, overall=overall, filter=filt,
       cues=_demo_cues(beatpos), updated_at=now)
  time.sleep(1.0 / 30.0)
def fusion_thread():
 machine = MusicStateMachine()
 selector = AudibleDeckSelector()
 trend_tracker = EnergyTrend()
 instruments = InstrumentEnvelopes()
 calibrator = AutoCalibrator()
 analyzer = TrackAnalyzer()
 learner = LiveLearner()
 band_norm = AdaptiveNormalizer()
 last_logged_transition = None
 last_logged_source = None
 energy_smooth = 0.0
 last_source = None
 last_energy_domain = None
 learner_first_full_bar = None
 learner_previous_beat = None
 energy_init = True
 last_deck = None
 last_track_key = None
 last_kick_seen = 0.0
 last_analysis_request = 0.0
 last_tick = time.time()
 while True:
  with STATE.lock:
   now = time.time()
   signal_now_mono = time.monotonic()
   vdj = dict(STATE.vdj)
   vdj["decks"] = {d: dict(info)
       for d, info in STATE.vdj["decks"].items()}
   vdj["spectrum"] = list(STATE.vdj["spectrum"])
   audio = dict(STATE.audio)
   demo = dict(STATE.demo)
  dt = _clamp(now - last_tick, 0.001, 0.25)
  last_tick = now
  audio_fresh = audio["available"] and audio["signal"]\
   and now - audio["updated_at"] < 1.0
  audio_present = audio["available"]\
   and now - audio["updated_at"] < 1.0
  vdj_connected = (not FORCE_DEMO)\
   and now - vdj["last_success"] < 3.0
  spectrum_fresh = vdj_connected\
   and now - vdj["spectrum_at"] < 1.5\
   and any(v is not None for v in vdj["spectrum"])
  if vdj_connected:
   audible = selector.update(
    now, vdj["decks"], active_hint=vdj["active_hint"])
  else:
   audible = None
  with STATE.lock:
   STATE.vdj["audible_deck"] = audible
   STATE.vdj["connected"] = vdj_connected
  if audible != last_deck and audible is not None\
    and last_deck is not None:
   STATE.metadata_refresh.set()
  if audible is not None:
   last_deck = audible
  deck_info = vdj["decks"].get(audible) if audible else None
  vdj_playing = bool(vdj_connected and deck_info
      and deck_info["playing"]
      and deck_info["beatpos"] is not None)
  if FORCE_DEMO:
   source = "demo"
  elif vdj_connected:
   source = "virtualdj+audio" if audio_fresh else "virtualdj"
  elif audio_fresh:
   source = "audio"
  else:
   source = "demo"
  family = ("vdj" if source.startswith("virtualdj")
    else source)
  if family != last_source:
   if last_source is not None:
    machine.reset()
    instruments.reset()
    calibrator.reset()
   energy_init = True
   log("Fonte de dados ativa: %s" % source)
   last_source = family
  title = artist = None
  position_s = remain_s = total_s = song_pos = None
  crossfader = deck_volume = master_level = None
  eq_low = eq_mid = eq_high = filt = None
  cues = []
  countdown_name = countdown_beats = None
  song_cur = song_next = None
  track_key = None
  if source.startswith("virtualdj"):
   playing = vdj_playing
   bpm = deck_info["bpm"] if deck_info else 0.0
   deck = audible
   source_ts = deck_info["beat_ts"] if deck_info else now
   beatpos = deck_info["beatpos"] if deck_info else 0.0
   if beatpos is None:
    beatpos = 0.0
   if playing and bpm > 20.0 and source_ts > 0:
    beatpos += min((now - source_ts) * bpm / 60.0, 2.0)
   if deck_info:
    title, artist = deck_info["title"], deck_info["artist"]
    position_s = derived_position_s(deck_info, now)
    total_s = deck_info["total_s"] or\
     deck_info.get("songlength_s")
    remain_s = deck_info["remain_s"]
    if remain_s is None and total_s and position_s is not None:
     remain_s = max(0.0, total_s - position_s)
    song_pos = deck_info["song_pos"]
    deck_volume = deck_info["volume"]
    eq_low, eq_mid = deck_info["eq_low"], deck_info["eq_mid"]
    eq_high, filt = deck_info["eq_high"], deck_info["filter"]
    cues = deck_info["cues"]
    countdown_name = deck_info["next_cue_name"]
    countdown_beats = deck_info["beats_to_next_cue"]
    song_cur = deck_info["song_event_current_volume"]
    song_next = deck_info["song_event_next_volume"]
    if title:
     track_key = "%s|%s" % (title, artist or "")
   crossfader = vdj["crossfader"]
   master_level = vdj["master_level"]
   quality = "vdj+audio" if audio_fresh else (
    "vdj+spectrum" if spectrum_fresh else "vdj")
  elif source == "audio":
   playing = True
   bpm = audio["bpm"]
   deck = None
   source_ts = audio["updated_at"]
   beatpos = audio["beat_number"] + audio["beat_phase"]
   if bpm > 20.0:
    beatpos += min((now - source_ts) * bpm / 60.0, 1.0)
   quality = "audio"
  else:
   playing = True
   bpm = DEMO_BPM
   deck = None
   source_ts = demo["updated_at"] or now
   beatpos = demo["beatpos"]\
    + min((now - source_ts) * DEMO_BPM / 60.0, 1.0)
   title = "DEMO — Festival Simulator (sem VirtualDJ)"
   cycle_s = DEMO_CYCLE_BEATS * 60.0 / DEMO_BPM
   position_s = (beatpos % DEMO_CYCLE_BEATS) * 60.0 / DEMO_BPM
   total_s = cycle_s
   remain_s = cycle_s - position_s
   song_pos = position_s / cycle_s
   filt = demo["filter"]
   cues = demo["cues"]
   quality = "demo"
  beat_number = int(math.floor(beatpos))
  phase = beatpos - beat_number
  beat_age_ms = max(0.0, (now - source_ts) * 1000.0)
  spectrum_overall = None
  if spectrum_fresh and source.startswith("virtualdj"):
   _b = [v if v is not None else 0.0 for v in vdj["spectrum"]]
   spectrum_overall = min(
    1.0, 0.55 * (_b[0] + _b[1]) / 2.0
    + 0.30 * (_b[2] + _b[3] + _b[4]) / 3.0
    + 0.15 * (_b[5] + _b[6] + _b[7]) / 3.0)
  pcm_quiet = source.startswith("virtualdj") and coherent_pcm_quiet(
   audio_present, audio_fresh, spectrum_overall, master_level)
  if not playing:
   low = mid = high = overall = 0.0
   estimated = quality in ("vdj", "demo")
   energy_domain = None
  elif (audio_fresh or pcm_quiet) and source != "demo":
   # A genuinely silent but still sampled PCM stream must not look
   # like a different normalization source when the beat returns.
   if pcm_quiet:
    low = mid = high = overall = 0.0
   else:
    low, mid, high = audio["low"], audio["mid"], audio["high"]
    overall = audio["overall"]
   estimated = False
   energy_domain = "pcm"
  elif spectrum_fresh and source.startswith("virtualdj"):
   energy_domain = "spectrum"
   bands = [v if v is not None else 0.0 for v in vdj["spectrum"]]
   low = band_norm.norm("low", (bands[0] + bands[1]) / 2.0, dt)
   mid = band_norm.norm(
    "mid", (bands[2] + bands[3] + bands[4]) / 3.0, dt)
   high = band_norm.norm(
    "high", (bands[5] + bands[6] + bands[7]) / 3.0, dt)
   overall = min(1.0, 0.55 * low + 0.30 * mid + 0.15 * high)
   if master_level is not None:
    overall = max(overall, 0.85 * master_level)
   estimated = False
  elif source == "demo":
   energy_domain = "demo"
   low, mid, high = demo["low"], demo["mid"], demo["high"]
   overall = demo["overall"]
   estimated = True
  else:
   energy_domain = "estimated"
   pulse = (1.0 - phase) ** 3
   base = 0.85 if deck_volume is None\
    else 0.30 + 0.60 * deck_volume
   low = min(1.0, base * (0.55 + 0.65 * pulse))
   mid = base * 0.75
   high = base * 0.55
   overall = min(1.0, 0.55 * low + 0.30 * mid + 0.15 * high)
   estimated = True
  if energy_domain is not None and energy_domain != last_energy_domain:
   # Do not derive rising musical tension from two different scales.
   trend_tracker = EnergyTrend()
   last_energy_domain = energy_domain
   # The first mixed-scale/partial bar is not training data.
   learner_first_full_bar = math.floor(beatpos / 4.0) + 1
  target = overall * 100.0 if playing else 0.0
  if energy_init and playing:
   energy_smooth = target
   energy_init = False
  rate = 3.0 if target > energy_smooth else 0.7
  energy_smooth += (target - energy_smooth)\
   * (1.0 - math.exp(-rate * dt))
  trend = trend_tracker.update(now, energy_smooth)
  if not playing:
   inst = instruments.update(
    dt, {"low": 0.0, "bass": 0.0, "mid": 0.0,
     "snare": 0.0, "hat": 0.0})
  elif audio_present and source != "demo":
   inst = instruments.update(dt, audio["fine_levels"],
         fluxes=audio["fine_fluxes"])
  elif spectrum_fresh and source.startswith("virtualdj"):
   inst = instruments.update(
    dt, instrument_levels_from_spectrum(vdj["spectrum"]),
    snare_hat_scale=0.85)
  elif source == "demo":
   inst = instruments.update(
    dt, instrument_levels_from_bands(low, mid, high),
    snare_hat_scale=0.8)
  else:
   inst = instruments.update(
    dt, instrument_levels_from_bands(low, mid, high),
    snare_hat_scale=0.5)
  silence_candidates = []
  if audio_present and source != "demo":
   silence_candidates.append(_clamp(audio["rms"] / 0.05, 0, 1))
  if spectrum_overall is not None:
   silence_candidates.append(spectrum_overall)
  if master_level is not None and source.startswith("virtualdj"):
   silence_candidates.append(master_level)
  if source == "demo":
   silence_candidates.append(demo["overall"])
  silence_level = combine_silence_level(silence_candidates)
  if track_key and last_track_key and track_key != last_track_key:
   calibrator.reset()
  if track_key:
   last_track_key = track_key
  kick_ts = audio["last_kick_ts"]
  if source.startswith("virtualdj") and audio_present and playing\
    and bpm > 20.0 and kick_ts > last_kick_seen\
    and now - kick_ts < 2.0:
   beatpos_at_kick = beatpos - (now - kick_ts) * bpm / 60.0
   calibrator.observe_kick(kick_ts, beatpos_at_kick, bpm)
  if kick_ts > last_kick_seen:
   last_kick_seen = kick_ts
  if source.startswith("virtualdj") and audio_present:
   auto_offset_ms, auto_conf = calibrator.snapshot(now)
  else:
   auto_offset_ms, auto_conf = None, 0.0
  analysis = {"ready": False, "beats_to_drop": None,
     "beats_to_silence": None, "next_drop_beat": None,
     "next_silence_duration_beats": None,
     "segment_now": None, "segment_next": None}
  analysis_reason = "sem VirtualDJ/faixa"
  analysis_path = "reativo multi-sinal"
  if source.startswith("virtualdj"):
   if now - last_analysis_request >= 2.0:
    last_analysis_request = now
    for d in (1, 2):
     info = vdj["decks"].get(d) or {}
     anchor_time = derived_position_s(info, now)
     bpm_anchor = info.get("bpm_absolute") or\
      info.get("bpm", 0)
     if info.get("filepath") and bpm_anchor > 20\
       and anchor_time is not None\
       and info.get("beatpos") is not None:
      anchor_beat = info["beatpos"]
      if info.get("playing") and info.get("beat_ts"):
       anchor_beat += (now - info["beat_ts"])\
        * info["bpm"] / 60.0
      analyzer.request(info["filepath"], bpm_anchor,
          anchor_beat, anchor_time,
          deck=d)
   analysis, _strength = analysis_payload(
    analyzer.current_result(deck=audible), beatpos)
   analysis_reason = analyzer.status(deck=audible)["reason"]
   if analysis["ready"]:
    analysis_path = "mapa automático da faixa"
  # Live learning cannot compare a PCM bar with a differently normalized
  # spectrum bar either. Keep separate histories of the same track.
  learner_key = (track_key, energy_domain) if track_key and energy_domain else None
  if learner_previous_beat is not None and beatpos < learner_previous_beat - 0.5:
   learner_first_full_bar = math.floor(beatpos / 4.0) + 1
  learner_previous_beat = beatpos
  if playing and learner_key and (learner_first_full_bar is None
      or math.floor(beatpos / 4.0) >= learner_first_full_bar):
   learner.observe(learner_key, beatpos, energy_smooth, low)
  learned_drop = learner.next_drop_beat(learner_key, beatpos)\
   if playing else None
  if not analysis["ready"] and learned_drop is not None:
   analysis = dict(analysis, ready=True,
       next_drop_beat=learned_drop,
       beats_to_drop=round(
        max(0.0, learned_drop - beatpos), 3))
   analysis_path = "aprendizado ao vivo (repetição)"
   analysis_reason = ("sem mapa do arquivo; antecipando pelo "
       "que já tocou nesta faixa")
  if source.startswith("virtualdj") and not analysis["ready"]:
   if not deck_info or not deck_info.get("filepath"):
    analysis_reason = deck_info.get("filepath_status")\
     if deck_info else\
     "aguardando caminho do arquivo do VirtualDJ"
   elif bpm <= 20.0:
    analysis_reason = "aguardando BPM da faixa"
   elif position_s is None:
    analysis_reason = ("aguardando posição da faixa "
        "(get_time/song_pos/beatpos)")
   elif pip_status() and (
     "decoder" in analysis_reason
     or analysis_reason.startswith("aguardando caminho")):
    analysis_reason = pip_status()
  snap = machine.update({
   "now": now, "playing": playing, "bpm": bpm,
   "beatpos": beatpos, "energy": energy_smooth,
   "low": low, "mid": mid, "high": high, "trend": trend,
   "filter": filt, "eq_low": eq_low, "cues": cues,
   "next_cue_name": countdown_name,
   "beats_to_next_cue": countdown_beats,
   "song_event_current_volume": song_cur,
   "song_event_next_volume": song_next,
   "deck": deck, "track_key": track_key, "energy_domain": energy_domain,
   "silence_level": silence_level,
   "silence_onset": max(inst["kick"], 0.85 * inst["snare"],
        0.70 * inst["hat"]),
   "analysis_next_drop_beat": analysis["next_drop_beat"],
   "analysis_segment": analysis.get("segment_now"),
   "high": high,
   "flux": max(inst["kick"], inst["snare"]),
   "kick": inst["kick"],
  })
  trans = snap.get("last_transition")
  if trans and trans is not last_logged_transition:
   last_logged_transition = trans
   diag_log("transicao", dict(
    trans, source=source, quality=quality, energy_domain=energy_domain,
    track=title, energy=round(energy_smooth, 1),
    low=round(low, 3), mid=round(mid, 3),
    high=round(high, 3), analysis_ready=analysis["ready"],
    analysis_reason=analysis_reason,
    disabled_verbs=CAPABILITIES.disabled_list()))
  if source != last_logged_source:
   last_logged_source = source
   diag_log("fonte", {"source": source, "quality": quality,
       "audio_device": audio.get("device"),
       "audio_reason": audio.get("reason")})
  def rnd(v, digits=4):
   return round(float(v), digits) if v is not None else None
  detail = _audio_detail_payload(audio, signal_now_mono) if source != "demo" else None
  with STATE.lock:
   STATE.data.update(
    timestamp=now, source=source, signal_quality=quality,
    playing=bool(playing), bpm=round(float(bpm), 2),
    beat_phase=round(float(phase), 4),
    beat_number=beat_number,
    beat_detected=bool(playing and phase < 0.12),
    low_energy=rnd(low), mid_energy=rnd(mid),
    high_energy=rnd(high), overall_energy=rnd(overall),
    festival_energy=round(float(energy_smooth), 1),
    musical_state=snap["musical_state"],
    drop_detected=snap["drop_detected"],
    energy_estimated=bool(estimated), deck=deck,
    source_timestamp=round(float(source_ts), 4),
    beat_age_ms=round(float(beat_age_ms), 1),
    track_title=title, track_artist=artist,
    position_s=rnd(position_s, 3), remain_s=rnd(remain_s, 3),
    total_s=rnd(total_s, 3), song_pos=rnd(song_pos),
    crossfader=rnd(crossfader), deck_volume=rnd(deck_volume),
    master_level=rnd(master_level), eq_low=rnd(eq_low),
    eq_mid=rnd(eq_mid), eq_high=rnd(eq_high),
    filter=rnd(filt),
    next_cue_name=snap["next_cue_name"],
    beats_to_next_cue=snap["beats_to_next_cue"],
    beats_to_drop=snap["beats_to_drop"],
    drop_armed=snap["drop_armed"],
    energy_trend=round(float(trend), 4),
    phrase_beat=snap["phrase_beat"],
    events=snap["events"], event_seq=snap["event_seq"],
    silence=snap["silence"],
    silence_stage=snap["silence_stage"],
    instruments={k: rnd(inst[k]) for k in INSTRUMENTS},
    audio_detail=detail,
    control_detail=_control_detail_payload(vdj, deck, source, playing, now),
    hand={"filter": rnd(filt), "eq_low": rnd(eq_low),
     "eq_mid": rnd(eq_mid), "eq_high": rnd(eq_high),
     "crossfader": rnd(crossfader),
     "deck_volume": rnd(deck_volume)},
    auto_offset_ms=auto_offset_ms,
    auto_offset_confidence=auto_conf,
    analysis=analysis,
    bridge_version=BRIDGE_VERSION,
    state_reason=snap.get("state_reason"),
    last_transition=snap.get("last_transition"),
    drop_score=snap.get("drop_score"),
    drop_source=snap.get("drop_source"),
    drop_confidence=snap.get("drop_confidence"),
    next_drop_beat=snap.get("next_drop_beat"),
    diagnostics={
     "bridge_version": BRIDGE_VERSION,
     "energy_domain": energy_domain,
     "analysis_ready": analysis["ready"],
     "analysis_reason": analysis_reason,
     "analysis_path": analysis_path,
     "disabled_verbs": CAPABILITIES.disabled_list(),
     "audio_available": bool(audio["available"]),
     "audio_signal": bool(audio["signal"]),
     "audio_device": audio.get("device"),
     "audio_reason": audio.get("reason"),
     "audio_rms": round(float(audio.get("rms") or 0), 4),
     "spectrum_raw": [rnd(v) for v in vdj["spectrum"]],
     "band_norm": band_norm.stats(),
     "deck": deck,
     "log_file": os.path.basename(_diag_log_path()),
    })
   STATE.publish_locked()
  time.sleep(max(0.0, 1.0 / 30.0 - (time.time() - now)))
class Handler(BaseHTTPRequestHandler):
 protocol_version = "HTTP/1.1"
 def setup(self):
  super().setup()
  try:
   import socket as _socket
   self.connection.setsockopt(
    _socket.IPPROTO_TCP, _socket.TCP_NODELAY, 1)
  except Exception:
   pass
 def log_message(self, fmt, *args):
  pass
 def _cors_headers(self):
  self.send_header("Access-Control-Allow-Origin", "*")
  self.send_header("Access-Control-Allow-Methods", "GET, OPTIONS")
  self.send_header("Access-Control-Allow-Headers", "*")
  self.send_header("Access-Control-Allow-Private-Network", "true")
 def _send(self, status, body, content_type):
  data = body.encode("utf-8") if isinstance(body, str) else body
  self.send_response(status)
  self.send_header("Content-Type", content_type)
  self.send_header("Content-Length", str(len(data)))
  self._cors_headers()
  self.send_header("Cache-Control", "no-store")
  self.end_headers()
  self.wfile.write(data)
 def _send_sse(self):
  pass
  self.send_response(200)
  self.send_header("Content-Type", "text/event-stream; charset=utf-8")
  self._cors_headers()
  self.send_header("Cache-Control", "no-cache")
  self.send_header("Connection", "keep-alive")
  self.send_header("X-Accel-Buffering", "no")
  self.end_headers()
  cursor = 0
  try:
   self.connection.settimeout(5.0)
   while True:
    cursor, frame = STATE.next_frame(cursor)
    self.wfile.write(frame)
    self.wfile.flush()
  except (BrokenPipeError, ConnectionResetError, OSError):
   pass
 def do_GET(self):
  path = urllib.parse.urlparse(self.path).path
  if path == "/music":
   self._send(200, STATE.snapshot_json()[0],
     "application/json; charset=utf-8")
  elif path == "/events":
   self._send_sse()
  elif path == "/diagnostico":
   diag_flush()
   try:
    with io.open(_diag_log_path(), "r", encoding="utf-8") as fh:
     body = fh.read()
   except OSError:
    body = "(log ainda vazio — toque uma música e volte)\n"
   self._send(200, body, "text/plain; charset=utf-8")
  elif path == "/health":
   snap = STATE.snapshot()
   with STATE.lock:
    payload = {
     "ok": True,
     "source": snap["source"],
     "signal_quality": snap["signal_quality"],
     "musical_state": snap["musical_state"],
     "drop_armed": snap["drop_armed"],
     "silence": snap["silence"],
     "silence_stage": snap["silence_stage"],
     "analysis_ready": snap["analysis"]["ready"],
     "auto_offset_ms": snap["auto_offset_ms"],
     "vdj_connected": STATE.vdj["connected"],
     "audio_available": STATE.audio["available"],
     "audio_signal": STATE.audio["signal"],
     "audio_device": STATE.audio["device"],
     "audio_requested_device": AUDIO_DEVICE or None,
     "audio_reason": STATE.audio["reason"],
     "audio_detail_available": snap["audio_detail"] is not None,
     "micro_rhythm_available": "micro" in (snap["audio_detail"] or {}),
     "protocol_version": PROTOCOL_VERSION,
     "bridge_version": BRIDGE_VERSION,
     "state_reason": snap.get("state_reason"),
     "last_transition": snap.get("last_transition"),
     "drop_score": snap.get("drop_score"),
     "drop_source": snap.get("drop_source"),
     "diagnostics": snap.get("diagnostics"),
     "disabled_verbs": CAPABILITIES.disabled_list(),
     "queries_total": STATE.queries_total,
     "event_seq": snap["event_seq"],
    }
   self._send(200, json.dumps(payload),
     "application/json; charset=utf-8")
  elif path == "/":
   snap = STATE.snapshot()
   title = html_mod.escape(snap["track_title"] or "—")
   armed = ""
   if snap["drop_armed"]:
    armed = " · <b>DROP armado</b> em %.1f beats"\
     % (snap["beats_to_drop"] or 0)
   page = (
    "<!doctype html><html lang='pt-BR'><head>"
    "<meta charset='utf-8'><title>Festival Bridge</title></head>"
    "<body style='font-family:system-ui;background:#0b0620;"
    "color:#e9e4ff;padding:32px'>"
    "<h1>Festival Bridge</h1>"
    "<p>Fonte: <b>%s</b> (%s) · BPM: <b>%s</b> · "
    "Estado: <b>%s</b> · Energia: <b>%s</b>%s</p>"
    "<p>Faixa: %s</p>"
    "<p>Dados ao vivo em <a style='color:#19d3ff' "
    "href='/music'>/music</a> e <a style='color:#19d3ff' "
    "href='/events'>/events</a> (SSE). Deixe esta janela do "
    "terminal aberta enquanto joga; para parar, Ctrl+C.</p>"
    "</body></html>"
    % (snap["source"], snap["signal_quality"], snap["bpm"],
    snap["musical_state"], snap["festival_energy"],
    armed, title))
   self._send(200, page, "text/html; charset=utf-8")
  else:
   self._send(404, json.dumps({"error": "not found"}),
     "application/json; charset=utf-8")
 def do_OPTIONS(self):
  self.send_response(204)
  self._cors_headers()
  self.send_header("Access-Control-Max-Age", "86400")
  self.send_header("Content-Length", "0")
  self.end_headers()
def self_update():
 if os.environ.get("FESTIVAL_NO_UPDATE", "") == "1":
  return
 if os.environ.get("FESTIVAL_BRIDGE_UPDATED", "") == "1":
  return
 try:
  here = os.path.abspath(__file__)
  with io.open(here, "rb") as fh:
   current = fh.read()
  etag_path = os.path.join(os.path.dirname(here),
        ".festival_update_etag")
  headers = {"User-Agent": "festival-bridge"}
  try:
   with io.open(etag_path, encoding="utf-8") as fh:
    saved_etag = fh.read().strip()
   if saved_etag:
    headers["If-None-Match"] = saved_etag
  except Exception:
   saved_etag = ""
  req = urllib.request.Request(UPDATE_URL, headers=headers)
  try:
   with urllib.request.urlopen(req, timeout=4) as resp:
    new = resp.read()
    etag = resp.headers.get("ETag", "")
  except urllib.error.HTTPError as exc:
   if exc.code == 304:
    return
   raise
  if etag:
   try:
    with io.open(etag_path, "w", encoding="utf-8") as fh:
     fh.write(etag)
   except Exception:
    pass
  if not new or new == current:
   return
  if b"Festival Bridge" not in new or b"def main" not in new:
   log("Auto-atualização ignorada: arquivo baixado não parece "
    "o Bridge.")
   return
  compile(new.decode("utf-8"), "festival_bridge.py", "exec")
  tmp = here + ".new"
  with io.open(tmp, "wb") as fh:
   fh.write(new)
  os.replace(tmp, here)
  log("Bridge atualizado pelo GitHub; reiniciando...")
  os.environ["FESTIVAL_BRIDGE_UPDATED"] = "1"
  os.execv(sys.executable, [sys.executable, here] + sys.argv[1:])
 except Exception as exc:
  log("Auto-atualização não rolou (%s); usando a versão atual." % exc)
def _existing_bridge():
 pass
 try:
  req = urllib.request.Request(
   "http://127.0.0.1:%d/health" % BRIDGE_PORT,
   headers={"User-Agent": "festival-bridge"})
  with urllib.request.urlopen(req, timeout=0.5) as resp:
   data = json.loads(resp.read().decode("utf-8"))
  return bool(data.get("ok") and data.get("bridge_version"))
 except Exception:
  return False
def main():
 _lower_priority()
 if _existing_bridge():
  log("Festival Bridge já está rodando na porta %d; "
   "não vou duplicar. Pode só dar F5 no jogo." % BRIDGE_PORT)
  return
 self_update()
 log("Festival Bridge %s (Music Engine) porta %d..."
  % (BRIDGE_VERSION, BRIDGE_PORT))
 if FORCE_DEMO:
  log("Modo demo FORÇADO (FESTIVAL_FORCE_DEMO=1).")
 server = ThreadingHTTPServer(("127.0.0.1", BRIDGE_PORT), Handler)
 server.daemon_threads = True
 for target, name in ((vdj_fast_thread, "vdj-fast"),
      (vdj_medium_thread, "vdj-medium"),
      (vdj_control_thread, "vdj-control"),
      (vdj_slow_thread, "vdj-slow"),
      (vdj_metadata_thread, "vdj-metadata"),
      (audio_thread, "audio"),
      (demo_thread, "demo"),
      (fusion_thread, "fusion")):
  threading.Thread(target=target, name=name, daemon=True).start()
 log("Pronto: http://127.0.0.1:%d/music  (Ctrl+C para parar)"
  % BRIDGE_PORT)
 try:
  server.serve_forever()
 except KeyboardInterrupt:
  log("Festival Bridge encerrado.")
if __name__ == "__main__":
 main()
