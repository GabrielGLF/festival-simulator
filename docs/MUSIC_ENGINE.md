# Festival Music Engine (Bridge 0.13.1)

> Fase 12: detecção de drop multi-sinal com score adaptativo,
> normalização de bandas, cue sem nome, soundfile automático,
> diagnóstico tecla D + log exportável. Ver "Diagnóstico" abaixo.
>
> Fase 13.1 (diagnóstico real 16/12): `get_time` falhando não mata
> mais a análise — parâmetro entre aspas (`get_time 'elapsed'`),
> parser de todos os formatos/`error:`, capability pausa 60 s e
> retenta (não desliga na sessão), posição derivada de
> `song_pos`×`get_songlength` ou `get_firstbeat`+beatpos/BPM
> absoluto, caminho do arquivo retentado com backoff e motivo
> exato no overlay D (aguardando caminho / decodificando / decoder
> instalando / arquivo não encontrado).

O `bridge/festival_bridge.py` v3 lê a música direto do VirtualDJ (grid,
volumes, espectro, EQ/filter, cues) e, quando disponível, do áudio do
sistema (WASAPI loopback), e publica o estado musical para o jogo com
detecção de **BUILDUP / DROP / BREAKDOWN / GROOVE** sincronizada ao beat —
incluindo **antecipação do drop** pelos hot cues nomeados. A v3 (aditiva
sobre a v2) soma **silêncio** com histerese, **envelopes de instrumentos**
(kick/snare/hat/bass/vocal), o objeto **`hand`** (mãos do DJ no deck
audível), **autocalibração** do offset de luz pelo kick ouvido no áudio
real e **análise da faixa inteira** (drops/silêncios prováveis) quando o
arquivo local é decodificável.

Endpoints (porta padrão 5001):

| Endpoint | O quê |
|---|---|
| `GET /music` | JSON do protocolo v3 (aditivo sobre a v1/v2: todos os campos anteriores continuam) |
| `GET /events` | SSE (`text/event-stream`): mesmo JSON a ~30 Hz + push imediato quando surge evento novo; heartbeat comentário a cada 10 s; CORS + `Access-Control-Allow-Private-Network` |
| `GET /health` | `{ok, source, signal_quality, musical_state, drop_armed, silence, analysis_ready, auto_offset_ms, vdj_connected, audio_available, audio_signal, protocol_version, disabled_verbs, queries_total, event_seq}` |
| `GET /` | página de status |

## Fontes e qualidade do sinal

`signal_quality` diz de onde veio a intensidade (o grid/tempo é sempre do
VirtualDJ quando ele está conectado):

- `vdj+audio` — grid do VDJ + áudio real do sistema (melhor caso);
- `vdj+spectrum` — grid do VDJ + espectro/VU do master do VDJ;
- `vdj` — só grid; energia estimada pelo volume do deck;
- `audio` — sem VDJ: beat/BPM estimados pelo onset de graves do áudio;
- `demo` — ciclo sintético rotulado (sem VDJ e sem áudio, ou forçado).

`source` mantém os valores da v1 (`virtualdj+audio`, `virtualdj`,
`audio`, `demo`).

## Arquitetura

Threads de leitura do VirtualDJ separadas por ritmo, cada uma com conexão
HTTP persistente (keep-alive) própria, timeouts curtos e reconexão com
backoff. Orçamento medido em teste com mock (Bridge 0.13.0): **~74 req/s**
no pior caso (sem áudio); com áudio WASAPI o espectro cai de ritmo.

**Performance (0.13.0 — Bridge invisível):** instância única (segunda
abertura detecta o Bridge no ar e sai sem subir thread nenhuma; antes
cada `.bat` duplicava polling/áudio/análise), processo em prioridade
abaixo do normal, fusão a 30 Hz com JSON serializado 1× por tick e
reusado por todos os clientes SSE, deck não-audível a 10 Hz, espectro
a 2 Hz/banda (0,5 Hz com áudio), metadados/cues só quando a faixa muda,
análise de faixa uma por vez em thread de prioridade baixa com decode
em streaming (sem carregar a faixa inteira na RAM), pip só dos pacotes
que faltam em prioridade baixa, auto-update condicional por ETag (304 =
nada baixado) e log de diagnóstico bufferizado. Medido na VM: CPU em
demo+SSE 8,0% → 2,7% de um núcleo; mock VirtualDJ 7,0% → 5,1%.

| Thread | Ritmo | Verbos |
|---|---|---|
| rápida | 30 Hz audível / 10 Hz outro | `deck N get_beatpos`, timestamp no ponto médio da query |
| média (rotativa) | cada item 2–4 Hz | `deck N get_volume`, `crossfader`, `get_vu_meter` (master), `deck master get_spectrum_band` em 8 bandas (1,4,7,10,14,18,23,28 de 32), `eq_low/eq_mid/eq_high/filter` do deck audível |
| lenta | 0,25–1 Hz por item | `deck N get_bpm` (com pitch — é ele que manda no grid), `deck N play`, `get_time 'elapsed'/'remain'/'total'`, `get_bpm absolute`, `get_firstbeat`, `get_songlength`, `song_pos`, `cue_countdown` + `cue_countdown name`, `get_song_event current/next volume`, `get_activedeck` |
| metadados | sob demanda (troca de deck ou ~10 s) | `get_title`, `get_artist`, `cue_pos N beats` + `cue_name N` (N=1..8), `get_filepath` (fallback `get_loaded_song 'fullpath'`, só p/ análise interna) do deck audível |

Fusão a 30 Hz: projeta a fase do beatpos até o instante de publicação,
escolhe o deck audível (tocando ponderado por `get_volume`, que já inclui
o crossfader, com histerese — desafiante precisa estar >0,12 acima por
1,2 s para roubar; sem ping-pong em transição), calcula energia 0–100
(ataque rápido, release musical) e `energy_trend` (inclinação de ~3 s,
−1..1) e alimenta a máquina de estados.

### Áudio do sistema (WASAPI)

FFT com janela de 2048 e overlap, bandas low/mid/high com normalização
adaptativa por pico, fluxo espectral, onset de kick (grave salta + fluxo
alto, timestamp recuado de meia janela) e bandas finas por instrumento
(kick 20–120 Hz, bass 40–250, vocal 300–3400, snare 1200–6000,
hat 6000–14000) com nível + fluxo de onset normalizados por pico. Se `pyaudiowpatch`/`numpy`
faltarem no Windows, o Bridge tenta instalar **uma vez por dia**
(`pip install --quiet pyaudiowpatch numpy`, marcador `.festival_pip_attempt`
ao lado do script, thread separada com timeout de 240 s, sem travar nada);
sucesso liga a captura, falha segue sem áudio com log em pt-BR.
`FESTIVAL_NO_AUDIO=1` desliga a captura; `FESTIVAL_NO_PIP=1` desliga só a
instalação. Isso evita mudar o `.bat`.

## Máquina de estados

Classe pura `MusicStateMachine` (sem I/O, testável com beat sintético em
`tools/test_music_engine.py`). Estados: `IDLE`, `BREAKDOWN`, `LOW_ENERGY`,
`GROOVE`, `BUILDUP`, `DROP`, `HIGH_ENERGY`.

- **Quantização:** DROP e IDLE entram na hora; as demais transições só no
  compasso (bar = 4 beats), com histerese de limiares e tempo mínimo por
  estado (4 beats; BREAKDOWN e DROP, 8). Trocas fracas entre
  LOW/GROOVE/HIGH esperam a frase (16 beats), salvo evidência forte
  (salto de 2 níveis, energia extrema ou persistência).
- **DROP antecipado por cue:** cue à frente com nome contendo
  `drop`/`chorus`/`refrão`/`climax` (case-insensitive) arma o drop
  (`drop_armed=true`, `beats_to_drop` decrescendo) até 32 beats antes; ao
  cruzar o beat exato do cue (`cue_pos`), dispara `DROP` + evento
  `drop_impact` com timestamp interpolado naquele beat. Sem `cue_pos`,
  usa o `cue_countdown` de um cue nomeado zerando. **Nomear os hot cues
  de drop no VirtualDJ é o que mais melhora a sincronia.**
- **DROP por impacto:** grave amostrado no downbeat muito acima da média
  dos graves nos beats do compasso anterior (salto ≥0,30 e nível ≥0,60,
  energia ≥58) dispara DROP naquele downbeat, com timestamp retroativo ao
  downbeat e cooldown. Comparar beat-com-beat (não média do compasso)
  evita falso drop pelo pulso normal do kick no groove.
- **BUILDUP:** nos 16–32 beats antes de um drop armado quando
  energia/trend/filter indicam, ou trend positivo sustentado combinado
  com filter highpass abrindo (`filter < 0,45` subindo para 0,5),
  `eq_low` cortado, cue de drop próximo ou
  `get_song_event next volume` maior que o atual. Breakdown forte
  (graves somem com médio presente) tem precedência sobre buildup armado.
- **BREAKDOWN:** graves somem com médio presente, ou energia baixa
  sustentada após trecho alto. **GROOVE:** energia média estável com
  kick. **HIGH_ENERGY:** alta sustentada (pós-drop). **LOW_ENERGY:** baixa
  sem ser breakdown. **IDLE:** nada tocando.

Eventos recentes em `events` (`{seq, type, beat, timestamp}`, `event_seq`
monotônico): `beat`, `bar`, `phrase`, `buildup_start`, `drop_impact`,
`breakdown_start`, `deck_change`, `track_change`, `silence_breath`,
`silence_breath_end`, `silence_start`, `silence_end`. A lista retém os importantes mesmo com beat/bar frequentes.

## Protocolo v3: silêncio, instrumentos, hand, autocalibração, análise

### Silêncio (`silence_stage` 0/1/2 + `silence` + eventos)

Detector conservador em dois estágios (Fase 10 — o Gabriel relatou
blackout falso entre batidas). Nível = **máximo** das fontes reais
presentes (consenso: silêncio só se todas concordam; uma fonte presa
no alto gera falso negativo, nunca blackout falso). Presença audível =
nível acima do limiar adaptativo **ou** onset (kick/snare/hat) ≥0,35 —
zera o cronômetro. A grade de kicks esperados conta beats inteiros
quietos sem onset (graça de 0,25 beat): 1 kick perdido = nada, entre
batidas nunca é silêncio. Estimativa sem fonte real não é evidência.

- **Estágio 1 "respiro"** (`silence_stage=1`, `silence=false`, evento
  `silence_breath`): ≥2 kicks perdidos + quieto contínuo ≥1,75 beat e
  ≥0,85 s. Visual: dim parcial (~35%), chase continua.
- **Estágio 2 "blackout"** (`silence_stage=2`, `silence=true`, evento
  `silence_start`): quieto contínuo **≥2,5 beats E ≥1,35 s** (o maior
  manda, calibrado por BPM) + ≥2 kicks perdidos. O clássico corte
  pré-drop de 2 beats vira no máximo respiro — de propósito.
- **Saída imediata** no retorno audível (sem tempo mínimo): respiro sai
  com onset ≥0,35, blackout com nível/onset forte; eventos
  `silence_breath_end`/`silence_end`. Parar de tocar encerra.
- `silence_stage` vai em `/music`, SSE e `/health`; cliente antigo só
  com `silence` continua funcionando (bool = estágio 2).

### Instrumentos (`instruments.{kick,snare,hat,bass,vocal}`, 0..1)

Envelopes com limiar de onset adaptativo por faixa (média móvel + desvio
dos últimos ~3,6 s de fluxo, z-score), ataque instantâneo e release
curto (kick ~0,14 s, snare ~0,16 s, hat ~0,09 s):

- **kick**: onset grave (fluxo 20–120 Hz no áudio real);
- **snare**: transitório médio-agudo (1200–6000 Hz) com gate pelo kick
  (×(1−0,6·kick)) — snare junto do kick aparece atenuado, não some;
- **hat**: agudo (6000–14000 Hz): onset fino + componente contínua
  (0,55×nível);
- **bass**: grave sustentado (lowpass do nível 40–250 Hz; não pulsa com
  o kick);
- **vocal**: médios sustentados (300–3400 Hz), atenuados ×(1−0,45·kick).

Fontes por prioridade: FFT do áudio real (fluxo explícito) > espectro de
8 bandas do VDJ (onset estimado da subida do nível, snare/hat ×0,85) >
low/mid/high (estimativa honesta, snare/hat ×0,5; no demo ×0,8). Sem
FFT, não se inventa onset fino: snare/hat seguem o nível médio/agudo.

### Hand (`hand.{filter,eq_low,eq_mid,eq_high,crossfader,deck_volume}`)

Mãos do DJ, espelhando os campos planos v2 de mesmo nome. `filter`,
`eq_*` e `deck_volume` vêm do **deck audível** (EQ/filter lidos a ~2 Hz
cada na thread média; `deck_volume` idem; `crossfader` é global).
Escala 0..1 (porcentagem/dB tolerados pelo parser): **filter 0,5 =
neutro**, abaixo = lowpass (quanto menor, mais fechado), acima =
highpass; **eq 0,5 ≈ flat** (0 = corte total, 1 = boost máximo);
**crossfader 0 = deck 1, 0,5 = centro, 1 = deck 2** (escala assumida do
VDJ, a confirmar no PC real); `deck_volume` já inclui o crossfader.
Campo sem fonte confiável vem `null` (ex.: demo só tem `filter`).

### Autocalibração (`auto_offset_ms`, `auto_offset_confidence`)

Só com áudio real + grid do VDJ. Para cada onset de kick ouvido, erro =
fase do grid naquele instante enrolada para ±meio beat, em ms.
**Sinal: positivo = o kick soou depois do beat do grid (áudio atrasado)
e a luz deve atrasar; o cliente SOMA `auto_offset_ms` ao offset manual.**
Publica a mediana robusta dos últimos ~16 kicks só com ≥8 amostras e
confiança ≥0,6 (confiança pela dispersão/IQR: IQR ~5 ms → ~0,91; fases
aleatórias → ~0). Sem áudio real, sem kicks há >20 s ou com dispersão
alta: `auto_offset_ms=null` (confiança continua publicada, 0..1).
Pressupõe kick no beat do grid; kick fora do beat vira dispersão e
derruba a confiança em vez de gerar offset errado. Troca de faixa/fonte
zera as amostras.

### Análise da faixa (`analysis.{ready,beats_to_drop,beats_to_silence,next_drop_beat}`)

A thread de metadados lê `get_filepath` do deck audível (fallback
`get_loaded_song 'fullpath'`, capability cache como os demais verbos).
**O caminho nunca vai no payload** — só os resultados em beats. Se o
arquivo local existir e houver decoder **sem dependência nova pesada**
(WAV via `wave` da stdlib, sempre; MP3/FLAC/OGG via `soundfile` ou
`miniaudio` **se já instalados** — o Bridge não instala nada por isto),
a faixa é analisada em thread de fundo com cache por
(path, mtime, tamanho, BPM, grid), sem travar a fusão: energia/grave por
compasso no grid conhecido (âncora beatpos↔posição; grave 20–180 Hz via
FFT com numpy, senão RMS total), drops prováveis = salto de grave/
energia num downbeat (snapado no múltiplo de 4), silêncios prováveis =
RMS muito baixo sustentado ≥2,5 beats e ≥1,35 s (segmento curto não
vira previsão; blips suaves ≤0,5 beat não partem silêncio longo). Sem decoder/arquivo/âncora
confiável: `ready=false` e nulls (o motivo vai no log do Bridge).

No payload: `next_drop_beat` (mantido visível até 0,5 beat após cruzar),
`beats_to_drop`/`beats_to_silence` até o próximo evento previsto (0 se já
dentro do silêncio previsto) e `next_silence_duration_beats` (duração/
restante do segmento). No cliente, a previsão agenda só o respiro no
início do segmento — blackout exige o detector confirmar estágio 2. Na máquina de estados a análise é só
**evidência**: arma `drop_armed`/`beats_to_drop` e dispara `drop_impact`
no beat previsto **apenas sem cue nomeado de drop** (cue nomeado sempre
manda) e com energia ≥55 confirmando o impacto.

### Demo

Ciclo coerente de 96 beats a 126 BPM, começando no buildup curto (primeiro
drop em ~4 s): DROP→HIGH (0–16), GROOVE (16–32), BREAKDOWN (32–48),
BUILDUP (48–60, filter abrindo), **SILÊNCIO rotulado de 4 beats (60–64,
cue "Silence")**, DROP→HIGH (64–80), LOW_ENERGY (80–88),
BUILDUP (88–96) → drop no downbeat do ciclo. Rótulo explícito em
`source`/`signal_quality`/`track_title`.

## Contrato JSON (campos novos por versão)

v2: `signal_quality`, `track_title`, `track_artist`,
`position_s`, `remain_s`, `total_s`, `song_pos`, `crossfader`,
`deck_volume`, `master_level`, `eq_low`, `eq_mid`, `eq_high`, `filter`
(float ou null; filter 0,5 = neutro), `next_cue_name`,
`beats_to_next_cue`, `beats_to_drop`, `drop_armed`, `energy_trend`
(−1..1), `phrase_beat` (0–15), `events`, `event_seq`.

v3: `protocol_version=3`, `silence` (bool, = estágio 2),
`silence_stage` (0/1/2; Fase 10), `instruments`
(`{kick,snare,hat,bass,vocal}` 0..1), `hand`
(`{filter,eq_low,eq_mid,eq_high,crossfader,deck_volume}` float ou null),
`auto_offset_ms` (float ou null; positivo = atrasar a luz, somar ao
offset manual), `auto_offset_confidence` (0..1), `analysis`
(`{ready,beats_to_drop,beats_to_silence,next_drop_beat,
next_silence_duration_beats}`; nulls sem análise). Campo sem fonte confiável vem `null`, nunca quebra o JSON.

## Verbos do VirtualDJ: confirmados × incertos

Fontes da pesquisa: lista oficial de verbos VDJScript da Atomix
(<https://virtualdj.com/manuals/virtualdj/appendix/vdjscriptverbs.html>)
e wiki do NetworkControlPlugin. Verbos de slider devolvem o valor em
query. Nenhum verbo de ação novo é usado como query (executaria a ação);
o único mantido é o `deck N play` que já existia na v1, e o play/pause
real é inferido pelo avanço do `get_beatpos`.

**Confirmados e usados:** `get_bpm`, `get_beatpos`, `get_volume`
(volume+crossfader aplicados), `crossfader`, `get_vu_meter` (sem deck =
master), `get_spectrum_band N` (`deck master ...`, 32 bandas padrão),
`eq_low/eq_mid/eq_high`, `filter`, `get_time elapsed/remain/total`,
`song_pos`, `cue_countdown` (+ `name`), `cue_pos N beats`, `cue_name N`,
`get_title`, `get_artist`, `get_activedeck`,
`get_song_event current|next volume`, `get_filepath` /
`get_loaded_song 'fullpath'` (caminho interno p/ análise; formato a
confirmar no PC real, capability cache protege).

**Confirmados mas não consultados** (redundantes com o beatpos ou fora do
orçamento): `get_bpm absolute` (só referência; o grid usa o BPM com
pitch), `get_beat`, `get_beat_num`, `get_phrase_num`, `get_bar`,
`songpos_remain`, `level`, `get_level`/`get_vu_meter_peak`, `has_cue`,
`get_cue`, `cue_countdown color`, `cue_countup`, `get_songlength`,
`get_key`, `get_pitch_value`, `get_leftdeck/rightdeck`,
`get_loop_in_time/get_loop_out_time`,
`get_song_event ... hasbeats|volume_end|remaining`, `effect_active`.

**Formato de retorno incerto no PC real** (parse tolerante + capability
cache): escala de `get_spectrum_band` e `get_vu_meter` (0..1, % ou dB —
o parser aceita os três), `get_song_event` (número solto ou composto),
`cue_countdown` (beats float), `cue_pos ... beats` (sintaxe exata),
`get_time` (ms documentado; parser aceita `mm:ss` e segundos),
`get_volume`/`crossfader`/`eq_*`/`filter` (0..1 assumido, % aceito).

**Capability cache:** se um verbo responde mas não parseia (ou status
HTTP ruim) 3 vezes seguidas, ele é pausado por 60 s e retentado, o campo vira
`null` e o log avisa em pt-BR (`disabled_verbs` no `/health`). Falha de
conexão não conta — sem VirtualDJ, nada é desligado.

## Limites honestos

- Sem cue nomeado de drop e sem áudio/espectro (`vdj` puro), o drop só é
  detectado por estimativa — a antecipação depende de cue nomeado ou de
  sinal de intensidade real. Nomear hot cues ("Drop", "Break") e deixar o
  áudio/espectro fluir é o caminho.
- A escala real do espectro/VU no PC pode exigir recalibração dos
  limiares de energia; o parser normaliza, mas não inventa dinâmica que o
  verbo não entregar.
- `get_song_event` depende da análise da música no VirtualDJ; sem análise
  ou com formato inesperado, o campo fica `null` e o buildup usa os
  outros sinais.
- Transições quantizadas no compasso podem atrasar até 1 bar uma mudança
  de estado (exceto DROP/IDLE) — é intencional, para não trocar no meio
  da frase.
- A auto-instalação via pip precisa de internet e permissão de escrita do
  Python; sem isso, o Bridge segue com espectro do VDJ.
- **Análise da faixa depende de decoder**: WAV funciona sempre; MP3/FLAC
  (formato típico da biblioteca) só com `soundfile` ou `miniaudio` já
  instalados no PC — sem eles, `analysis.ready=false`. Instalar um dos
  dois (`pip install soundfile`) liga a análise sem mudar o `.bat`.
- A âncora da análise (beatpos↔posição) tem erro da ordem da latência
  das queries; o snap no downbeat absorve erro pequeno, mas BPM errado
  no VDJ desloca as previsões ao longo da faixa.
- Autocalibração pressupõe kick no beat e onset de kick confiável no
  áudio; em breakdown sem kick ela congela e expira (null) em 20 s.
- Instrumentos sem FFT (espectro/bandas) são estimativas de nível, não
  separação de fontes: snare/hat vêm atenuados de propósito.
- Nada disso foi validado no PC real ainda: os testes rodam com mock do
  NetworkControlPlugin (ver abaixo). No primeiro uso real, conferir o log
  do Bridge (verbos desligados? análise pronta?) e o `/health`
  (`signal_quality`, `disabled_verbs`, `analysis_ready`,
  `auto_offset_ms`).

## Testes

```bash
python3 tools/test_music_engine.py
```

Cenários sintéticos da máquina de estados (erro de timing do
`drop_impact` medido em ms/beats), deck audível, parsers/capability,
silêncio com histerese (sem piscar no groove, mínimo, retorno forte),
instrumentos sintéticos, autocalibração com offset conhecido (±40/−35 ms
recuperados), análise com WAV sintético gerado no teste (drop/silêncio
detectados; MP3 sem decoder = `ready=false`), evidência da análise na
máquina (cue nomeado manda) e integração real: Bridge em demo e contra
mock do VirtualDJ (fallback `get_loaded_song` → WAV sintético, drop
previsto no beat exato, caminho ausente do payload) conferindo `/music`,
`/health`, SSE em `/events`, campos v3 e orçamento de queries.
Exit code 0 só se tudo passar.


## Diagnóstico (Fase 12)

- **Tecla D no jogo**: overlay com versão do Bridge, fonte/
  qualidade, estado + motivo, última transição, energia/bandas,
  fonte/confiança/score do drop, análise pronta ou motivo em
  português, dispositivo de áudio, verbos desligados e offsets.
- **Log exportável**: `festival-diagnostico.log` ao lado do
  `festival_bridge.py` (JSONL, rotaciona em 2 MB), também em
  `GET http://127.0.0.1:5001/diagnostico`. Cada transição vai com
  os sinais que a causaram. Se um drop cair errado, é esse arquivo
  (ou foto do overlay D) que identifica a hipótese.
- **Score de drop**: candidato em todo beat inteiro avaliado a
  +0,38 beat; salto de grave/energia relativo aos compassos
  anteriores, fluxo, kick, contexto de estado/silêncio/cue/análise.
  Cue nomeado à frente suprime impacto anterior (é hit de buildup);
  cue sem nome arma com confiança 0,58–0,72 e exige impacto.
- **Normalização adaptativa**: espectro do VirtualDJ em escala
  comprimida é expandido por pico lento (~30 s); picos do áudio
  real também decaem lento p/ não achatar a dinâmica.
- **Soundfile automático**: o pip do Bridge instala
  pyaudiowpatch+numpy+soundfile, então análise de MP3/FLAC liga
  sozinha; se não ligar, o motivo aparece no overlay D.

## Mapa automático da faixa (Fase 12.1, sem hotcue nomeado)

Caminho principal: arquivo do deck (os dois) -> decoder automático
(soundfile/miniaudio via pip, ffmpeg do sistema, WAV stdlib) ->
mapa estrutural completo em segundos, cache persistente
`.festival_analysis_cache.json` ao lado do Bridge (chave
caminho+tamanho+mtime+BPM, até 400 faixas). Segmentos por compasso
alimentam buildup/breakdown; drops do mapa agendam com antecedência.
Fallbacks: aprendizado ao vivo por compasso (antecipa em loop/
repetição) e detecção reativa multi-sinal. Tecla D mostra o caminho
ativo e o motivo quando o mapa não liga.
