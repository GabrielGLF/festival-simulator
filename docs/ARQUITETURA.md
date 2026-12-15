# Festival Simulator — Arquitetura (spec traduzida para Rust/Bevy)

Documento mestre de produto aprovado pelo Gabriel em 14/12/2026
("Festival Simulator — Master Project Specification v1.0"), com a stack
traduzida: em vez de Unreal Engine 5 + C++/C#, usamos **Rust + Bevy**
(cliente) e **Python** (Bridge), porque é a stack que conseguimos
compilar e testar de verdade a cada passo. Os sistemas da spec
(Music Engine, Energy Engine, Crowd em 3 níveis, Light Engine,
Camera Director, Bridge separado, protocolo de mensagens) são
mantidos integralmente; muda só a tecnologia de cada peça.

Hardware alvo: Windows 11, RTX 5060, 16 GB RAM, SSD 500 GB,
Hercules DJControl Inpulse 200, VirtualDJ Pro.

## Arquitetura

```
HERCULES DJCONTROL INPULSE 200
               |
               v
          VIRTUALDJ  ---- NetworkControlPlugin (HTTP :8080, /query)
               |                     |
               | áudio do sistema    | BPM / beatpos / play por deck
               v (WASAPI loopback)   v
          FESTIVAL BRIDGE (Python, PC do Gabriel, :5001)
               |  fusão das fontes + Energy Engine + estados musicais
               |  GET /music  (JSON music_update, ~20 Hz de fusão)
               v
          FESTIVAL SIMULATOR (Bevy)
               |  navegador hoje (WebAssembly/WebGL2);
               |  build nativo Windows no futuro (mesmo código Rust)
               +--> palco / telão / feixes / wash   (Light + Visual Engine)
               +--> multidão                        (Crowd Engine, fase 2)
               +--> câmeras                         (Camera Director, fase 4)
               +--> HUD (BPM, energia, estado, fonte)
```

Princípios herdados da spec: o simulador **só lê** o VirtualDJ (nunca
interfere na mixagem); se o VirtualDJ fechar, o jogo continua (demo
interno rotulado); sistemas modulares; MVP antes de expansões;
nada é dado como pronto sem teste.

## Tradução spec → nossa stack

| Spec original | Nossa implementação |
|---|---|
| Unreal Engine 5 (C++/Blueprint) | Bevy 0.20.1 (Rust), WebAssembly/WebGL2 hoje; nativo Windows depois |
| Festival Bridge em C#/.NET | `bridge/festival_bridge.py` (Python, só stdlib obrigatória) |
| UDP interno | HTTP local `GET /music` (JSON) com polling ~12 Hz + interpolação da fase no cliente. UDP/WebSocket só se a latência pedir |
| VirtualDJ SDK / OS2L | NetworkControlPlugin `/query` (já provado no DJ Remote). OS2L mapeado como alternativa futura (ver pesquisa) |
| WASAPI Loopback | pyaudiowpatch (opcional) + numpy FFT; sem os pacotes, energia estimada pelo beat |
| Niagara (VFX) | partículas próprias em Bevy (fases 4+) |
| Crowd instancing/LOD | instancing em Bevy (fase 2), 3 níveis como na spec |
| Protocolo JSON versionado | `music_update` v1 (abaixo) |

## Protocolo music_update v1

`GET http://127.0.0.1:5001/music` →

```json
{
  "protocol_version": 1,
  "type": "music_update",
  "timestamp": 1797290252.43,
  "source": "virtualdj",        // virtualdj | virtualdj+audio | audio | demo
  "playing": true,
  "bpm": 128.0,
  "beat_phase": 0.42,           // 0.0 = no beat, avança até 1.0
  "beat_number": 1234,
  "beat_detected": false,       // pulso perto do beat
  "low_energy": 0.81,           // 0..1 (kick/bass)
  "mid_energy": 0.54,           // 0..1 (melodia)
  "high_energy": 0.39,          // 0..1 (hi-hats/detalhes)
  "overall_energy": 0.62,       // 0..1
  "festival_energy": 64.0,      // 0..100 (Energy Engine)
  "musical_state": "GROOVE",    // IDLE LOW_ENERGY GROOVE BUILDUP DROP
                                // BREAKDOWN HIGH_ENERGY (+ INTRO/PRE_DROP/OUTRO futuros)
  "drop_detected": false,       // pulso no instante do drop
  "energy_estimated": true,     // true sem análise de áudio real
  "deck": 1,                    // deck ativo ou null
  "source_timestamp": 1797290252.40, // quando a fase foi lida na fonte
  "beat_age_ms": 31.2           // idade da leitura ao publicar
}
```

Regras: campos novos podem ser adicionados sem quebrar clientes
antigos; mudança incompatível sobe `protocol_version`.

**Sincronia (Fase 4)**: a fase lida na fonte vale para
`source_timestamp`; a fusão do Bridge projeta `beat_phase` até o
instante de publicação (`timestamp`) e o cliente projeta de novo pela
idade do dado (mesmo relógio do PC, `Date.now`) até o frame atual,
com ressincronização firme. Antes, 4 consultas HTTP sequenciais por
ciclo + polling lento entregavam a fase 100–250 ms velha e a luz
pousava depois do kick. Calibração fina manual no jogo: teclas
**[ ]** ajustam o atraso das luzes em passos de 10 ms (faixa
±300 ms, **0** zera), persistido em `localStorage` — compensa a
latência da saída de áudio de cada PC. Luz chegando antes do kick:
aperte **]**; chegando depois: **[**.

## Fontes de dados do Bridge (fallback automático)

1. **VirtualDJ** via NetworkControlPlugin: `deck N get_beatpos` a
   ~25–30 Hz com timestamp de leitura, `deck N play` a 2,5 Hz,
   `deck N get_bpm absolute` a 2 Hz. Fusão a 50 Hz projetando a fase.
   Deck ativo = deck tocando (se os dois, o de maior BPM — heurística
   simples de transição, a refinar com crossfader no futuro).
2. **Áudio do sistema** (WASAPI loopback, opcional): FFT 1024 amostras,
   bandas low 20–150 Hz / mid 150–2000 / high 2000–12000, normalização
   adaptativa, onset de grave → beat e BPM estimado. Quando presente,
   as energias são reais mesmo com o VirtualDJ como fonte de beat
   (`source: "virtualdj+audio"`).
3. **Demo**: beat sintético a 126 BPM, ciclo de 64 beats
   (intro/build/drop/breakdown), sempre rotulado.

Sem nenhuma fonte, o Bridge responde em demo; sem Bridge, o jogo entra
em demo interno rotulado no HUD. Nada trava.

## Pesquisa de API do VirtualDJ (14/12/2026)

**NetworkControlPlugin** — plugin oficial, exige VirtualDJ 2023+ e
licença Pro; instalado em Config → Extensions → Effects → Other e
ligado no painel Master → Master Effect → Auto-Start, com porta e
senha opcionais. Uso por GET: `/query?script=...` pede informação,
`/execute?script=...` executa VDJScript; a resposta é texto puro
(resultado da query, ou `true`/`false` no execute); senha via
`Authorization: Bearer ...` ou `&bearer=`.
Fonte: wiki oficial https://virtualdj.com/wiki/NetworkControlPlugin.html
— e é o mesmo caminho já provado no DJ Remote do Gabriel (porta 8080,
sem senha).

**Verbos de leitura (VDJScript)**:
- `get_bpm absolute` — usado em exemplo real de fórum via `/query`
  para ler o BPM do deck; `deck N get_bpm` também responde valor
  numérico (ex.: `127.999`). Fontes:
  https://virtualdj.com/forums/252055/VirtualDJ_Plugins/Where_is_the__Master_panel_in_the_Master_Effect_drop-down_under_the_Auto-Start_category__.html
  e https://github.com/monomadic/virtualdj-api-reference/commit/ede81c730d15462e1639e183abb6a0bf953b0848
- `get_beatpos` — posição atual em número de beats (pode ser negativa
  antes do downbeat); a parte fracionária é a fase do beat.
  Fonte: https://virtualdj.com/forums/238127/General_Discussion/Waltz_bpm-___phrase-_and_bar_counter.html
- `deck N play` como query true/false — **a validar no PC real**; se
  não parsear, o Bridge infere "tocando" pelo avanço do `get_beatpos`.
- Sem cache de script no plugin: milhares de requisições/s pesam na
  CPU; nosso ritmo (~40 req/s) é tranquilo.
  Fonte: https://virtualdj.com/forums/270884/VirtualDJ_Plugins/Network_Control_for_automated_deck_loading%2C_transitions%2C_Automix_and_sampler%3A_a_few_developer_questions.html

**OS2L (Open Sound to Light)** — protocolo aberto JSON-sobre-TCP para
software de DMX/iluminação (ex.: SoundSwitch). O software de luz é o
provedor do serviço e se anuncia via DNS-SD/Bonjour (`_os2l._tcp`); o
software de DJ conecta e manda mensagens a cada beat com `pos`
(número do beat), `bpm`, `change` e `strength` opcional, além de
eventos de botão. No VirtualDJ, ativa-se em Settings → Options →
OS2L = Yes, e ele passa a enviar BPM/beat (e, segundo relatos, arquivo,
posição e volume). Fontes: https://www.os2l.org/ e
https://blog.zzounds.com/2021/05/12/how-to-connect-soundswitch-with-virtual-dj/
Decisão: **não** usar OS2L agora — exige anunciar serviço DNS-SD no
Windows e o NetworkControl já entrega BPM+fase pelo caminho provado.
OS2L fica como alternativa se um dia quisermos push em vez de polling.

## O que já existe / estado por fase

- **Fase 0/1 (feito, verificado)**: Rust+Bevy compilando para wasm;
  mainstage open air ao entardecer (telão, torres LED, feixes, wash,
  roda-gigante, câmera de público com deriva, bloom/AgX). Carregamento
  verificado em Chrome headless sem panics; visual ainda não validado
  pelo Gabriel no PC dele.
- **FIRST BEAT (este marco)**: Bridge Python + protocolo v1 + cliente
  Bevy consumindo `/music` com interpolação de fase; telão pulsa no
  beat real, feixes/wash seguem a energia, HUD com BPM/estado/energia/
  fonte; demo interno sem Bridge. Testado nesta VM com Bridge em demo
  e com um mock do NetworkControlPlugin; **VirtualDJ real e WASAPI só
  o PC do Gabriel valida**.
- **Fase 2 — Crowd**: multidão instanciada em 3 níveis, chegando com a
  energia, pulando no beat, mãos/lanternas, reação a drop.
- **Fase 3 — Reactive+**: estados musicais completos (buildup/pre-drop
  por histórico), presets de luz por gênero, telão procedural reativo.
- **Fase 4 — Cinematic**: Camera Director (1ª pessoa DJ + cinematográficas
  + automático por evento), fogos/confete/fumaça/lasers, drop show.
- **Fase 5 — Polish**: build nativo Windows (RTX 5060), WebGPU,
  `wasm-opt`, configurações gráficas, testes longos.

## Fato verificado vs. a validar

Verificado aqui: compilação wasm; Bridge em demo (JSON válido, fase
avançando a 126 BPM, drop detectado no ciclo); Bridge contra mock do
NetworkControlPlugin (source=virtualdj, BPM/beat/deck corretos);
fallback sem VirtualDJ/áudio; carregamento do jogo em Chrome headless.

A validar no PC do Gabriel: respostas reais do VirtualDJ aos scripts
`get_bpm absolute` / `get_beatpos` / `play` (formato exato do texto);
captura WASAPI loopback com pyaudiowpatch; latência percebida do pulso
visual vs. música; desempenho visual na RTX 5060.

## Publicação e atualização (GitHub Pages)

- Repositório público `GabrielGLF/festival-simulator`; jogo servido em
  https://gabrielglf.github.io/festival-simulator/ (endereço fixo).
- Push na `main` dispara `.github/workflows/deploy.yml`: Rust stable +
  target `wasm32-unknown-unknown`, `cargo build --release`, glue com
  wasm-bindgen-cli 0.2.130 (mesma versão do `Cargo.lock`), site
  (`index.html` + `show3d.js` + `show3d_bg.wasm`) publicado via
  `configure-pages`/`upload-pages-artifact`/`deploy-pages`. O wasm não
  é versionado; o usuário atualiza o jogo com F5.
- A página pública (https) busca o Bridge em `http://127.0.0.1:5001`:
  o Bridge responde CORS completo e o cabeçalho
  `Access-Control-Allow-Private-Network: true` no preflight (Private
  Network Access do Chrome); `127.0.0.1` é contexto confiável, então
  não há bloqueio de mixed content.
- O Bridge se auto-atualiza ao iniciar a partir de
  `raw.githubusercontent.com/GabrielGLF/festival-simulator/main/bridge/festival_bridge.py`
  (valida conteúdo/compilação antes de trocar; qualquer falha mantém a
  versão atual). Lançador de dois cliques:
  `bridge/Festival Simulator.bat`.


## Fase 6 — Festival Music Engine (15/12/2026)

Sistema próprio de leitura musical em tempo real, detalhado em
[docs/MUSIC_ENGINE.md](MUSIC_ENGINE.md): Bridge v2 lê fundo o
VirtualDJ (deck audível, espectro/VU, EQ/filter, hot cues,
`get_song_event`), áudio WASAPI com auto-instalação, máquina de
estados com histerese quantizada no grid, drop antecipado por cue
nomeado e por impacto no downbeat, protocolo v2 aditivo e push SSE
(`GET /events`) com polling de fallback no cliente. Calibração
[ ] intacta. Testes em `tools/test_music_engine.py` (8/8, erro de
timing do drop 0,000 beats nos cenários simulados).
