# Festival Music Engine (Bridge v2)

O `bridge/festival_bridge.py` v2 lê a música direto do VirtualDJ (grid,
volumes, espectro, EQ/filter, cues) e, quando disponível, do áudio do
sistema (WASAPI loopback), e publica o estado musical para o jogo com
detecção de **BUILDUP / DROP / BREAKDOWN / GROOVE** sincronizada ao beat —
incluindo **antecipação do drop** pelos hot cues nomeados.

Endpoints (porta padrão 5001):

| Endpoint | O quê |
|---|---|
| `GET /music` | JSON do protocolo v2 (aditivo sobre a v1: todos os campos v1 continuam) |
| `GET /events` | SSE (`text/event-stream`): mesmo JSON a ~30 Hz + push imediato quando surge evento novo; heartbeat comentário a cada 10 s; CORS + `Access-Control-Allow-Private-Network` |
| `GET /health` | `{ok, source, signal_quality, musical_state, drop_armed, vdj_connected, audio_available, audio_signal, protocol_version, disabled_verbs, queries_total, event_seq}` |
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
backoff. Orçamento total medido em teste com mock: **~110 req/s** no pior
caso (sem áudio); com áudio WASAPI o espectro cai de ritmo (~90 req/s).

| Thread | Ritmo | Verbos |
|---|---|---|
| rápida | 30 Hz | `deck N get_beatpos` (decks 1/2), timestamp no ponto médio da query |
| média (rotativa) | cada item 2–4 Hz | `deck N get_volume`, `crossfader`, `get_vu_meter` (master), `deck master get_spectrum_band` em 8 bandas (1,4,7,10,14,18,23,28 de 32), `eq_low/eq_mid/eq_high/filter` do deck audível |
| lenta | 0,25–1 Hz por item | `deck N get_bpm` (com pitch — é ele que manda no grid), `deck N play`, `get_time elapsed/remain/total`, `song_pos`, `cue_countdown` + `cue_countdown name`, `get_song_event current/next volume`, `get_activedeck` |
| metadados | sob demanda (troca de deck ou ~10 s) | `get_title`, `get_artist`, `cue_pos N beats` + `cue_name N` (N=1..8) do deck audível |

Fusão a 50 Hz: projeta a fase do beatpos até o instante de publicação,
escolhe o deck audível (tocando ponderado por `get_volume`, que já inclui
o crossfader, com histerese — desafiante precisa estar >0,12 acima por
1,2 s para roubar; sem ping-pong em transição), calcula energia 0–100
(ataque rápido, release musical) e `energy_trend` (inclinação de ~3 s,
−1..1) e alimenta a máquina de estados.

### Áudio do sistema (WASAPI)

FFT com janela de 2048 e overlap, bandas low/mid/high com normalização
adaptativa por pico, fluxo espectral e onset de kick (grave salta + fluxo
alto, timestamp recuado de meia janela). Se `pyaudiowpatch`/`numpy`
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
`breakdown_start`, `deck_change`, `track_change`. A lista retém os
importantes mesmo com beat/bar frequentes.

### Demo

Ciclo coerente de 96 beats a 126 BPM, começando no buildup curto (primeiro
drop em ~4 s): DROP→HIGH (0–16), GROOVE (16–32), BREAKDOWN (32–48),
BUILDUP (48–64, filter abrindo), DROP→HIGH (64–80), LOW_ENERGY (80–88),
BUILDUP (88–96) → drop no downbeat do ciclo. Rótulo explícito em
`source`/`signal_quality`/`track_title`.

## Contrato JSON v2 (campos novos)

`protocol_version=2`, `signal_quality`, `track_title`, `track_artist`,
`position_s`, `remain_s`, `total_s`, `song_pos`, `crossfader`,
`deck_volume`, `master_level`, `eq_low`, `eq_mid`, `eq_high`, `filter`
(float ou null; filter 0,5 = neutro), `next_cue_name`,
`beats_to_next_cue`, `beats_to_drop`, `drop_armed`, `energy_trend`
(−1..1), `phrase_beat` (0–15), `events`, `event_seq`. Campo sem fonte
confiável vem `null`, nunca quebra o JSON.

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
`get_song_event current|next volume`.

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
HTTP ruim) 3 vezes seguidas, ele é desligado na sessão, o campo vira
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
- Nada disso foi validado no PC real ainda: os testes rodam com mock do
  NetworkControlPlugin (ver abaixo). No primeiro uso real, conferir o log
  do Bridge (verbos desligados?) e o `/health` (`signal_quality`,
  `disabled_verbs`).

## Testes

```bash
python3 tools/test_music_engine.py
```

Cenários sintéticos da máquina de estados (erro de timing do
`drop_impact` medido em ms/beats), deck audível, parsers/capability e
integração real: Bridge em demo e contra mock do VirtualDJ conferindo
`/music`, `/health`, SSE em `/events`, campos v2 e orçamento de queries.
Exit code 0 só se tudo passar.
