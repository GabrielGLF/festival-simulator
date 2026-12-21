# Performance e escalabilidade — Festival Simulator

Documento normativo para qualquer agente que for mexer neste projeto.
Ele existe porque em 17/12/2026, no PC do Gabriel (Windows 11,
RTX 5060, 16 GB), o diagnóstico **D** mostrou **FPS 13, 1% low 10,
frame médio 77,7 ms, pior frame 99 ms** no demo interno. A placa
sobra; o gargalo é a arquitetura de navegador. Este documento fixa
o orçamento, as regras e o caminho de evolução para o projeto
crescer sem voltar a esse ponto.

Regra-mãe do Gabriel: **otimização nunca é diminuição gráfica**.
Mesma imagem, mesmo detalhe, só mais leve. Se uma técnica muda a
imagem de forma visível, ela não entra sem decisão dele.

## 1. O stack e onde está o teto

- **Bevy 0.20.1** fixado (`Cargo.toml`, features mínimas, sem
  default), render via **wgpu** compilado para
  `wasm32-unknown-unknown`, publicado no GitHub Pages por Actions.
- Backend atual: **WebGL2** (feature `webgl2`). Consequências
  estruturais, não bugs:
  - **Sem compute shaders** e sem indirect draw no WebGL2
    (limitação do backend GLES/WebGL2 do wgpu). Logo, **sem GPU
    preprocessing/culling do Bevy**: extração, culling, ordenação
    de transparência e montagem de batches acontecem na **CPU, em
    uma thread** (o wasm roda single-thread aqui, ver §2).
  - Cada entidade visível custa CPU todo frame, mesmo quando o
    draw é instanciado: transform, visibilidade, fila de render.
    Entidade é o recurso escasso, não triângulo.
  - Transparência aditiva em HDR + MSAA4 é **fill**: cada cone de
    feixe, véu de névoa e halo rasteriza pixels em tela cheia com
    blending. Em 3,7 Mpx de canvas (teto atual, §4), algumas
    dezenas de superfícies grandes sobrepostas já dominam o frame
    da GPU, mesmo numa RTX 5060 — o caminho é ANGLE/WebGL2, não
    Vulkan/D3D12 nativo.
- **Batching automático do Bevy — só para opaco/alpha-mask**:
  entidades `Opaque3d`/`AlphaMask3d` com o mesmo `Handle<Mesh>`
  **e** o mesmo `Handle<Material>` viram um draw instanciado.
  **`Transparent3d` (`AlphaMode::Add`/`Blend`) NÃO faz batching**:
  é fase ordenada por distância, **1 draw por entidade**, mesmo
  com mesh/material compartilhados (verificado na fonte do
  bevy_pbr 0.20.1). Como quase todo o brilho da cena é aditivo,
  partícula/drone/mote transparente é draw individual + sort por
  frame. Comentário no código dizendo "batching instanciado"
  para aditivo está errado. Criar material por objeto também
  destrói o batching opaco silenciosamente.
- Post atual (`src/post.rs`): HDR, AgX, bloom aditivo com
  `max_mip_dimension` 1024, MSAA4, fog, **sem shadow maps**
  (blob shadows falsas). Isso é a imagem aprovada; não é o
  primeiro lugar para cortar.

## 2. Navegador, Pages e threads

- **WebGPU no Chrome/Windows** existe desde o Chrome 113 e exige
  contexto seguro (HTTPS ou localhost) — o Pages atende. Mas
  `navigator.gpu` existir não garante adapter:
  `requestAdapter()` pode resolver `null` (driver blocklisted,
  GPU não detectada). No Windows, o Chrome usa o adapter já
  alocado para o navegador e `powerPreference` não força a GPU
  dedicada; conferir em `chrome://gpu` qual GPU está ativa é
  parte do diagnóstico (§7).
- **No Bevy, `webgpu` substitui `webgl2` no mesmo build**: ligar
  a feature `webgpu` desliga o caminho WebGL2. Não existe
  fallback automático dentro de um único wasm. Fallback de
  verdade = **dual-build + loader JS** (§8).
- **GitHub Pages não permite headers customizados.** Sem
  COOP/COEP não há `crossOriginIsolated`, sem
  `SharedArrayBuffer`, **sem threads wasm**. Service worker
  injetando headers é gambiarra com risco para o SSE do Bridge
  (127.0.0.1:5001) e o Bevy no wasm é single-thread de qualquer
  forma. **Threads wasm não são o caminho deste projeto.**
- Canvas/DPR: o custo de fill cresce com o quadrado do
  `devicePixelRatio`. O `index.html` já limita o DPR para no
  máximo ~3,7 Mpx de render (≈1440p) e 1,5×. Em monitor 1080p
  não muda nada; em 1440p nativo o teto mal morde. Resolução
  interna acima do necessário é desperdício, não gráfico — mas
  baixar o teto abaixo do nativo **é** mudança de imagem e
  precisa de decisão do Gabriel.

## 3. Diagnóstico dos 13 FPS — hipóteses ranqueadas

Frame de 77,7 ms é ~4,7× o orçamento de 16,7 ms. Nenhuma causa
única pequena explica isso; é soma de custos estruturais.
Hipóteses, da mais para a menos provável, com como confirmar:

1. **Draws transparentes sem batching + CPU single-thread**:
   auditoria do código (17/12) contou ~3.200–3.600 draws/frame
   sem drones (~3.900–4.400 com), dos quais ~2.640 só das
   partículas aditivas do buraco negro, cada uma draw individual
   ordenado por distância. Entidades ~11 mil na v0.18 (multidão
   ~5,5 mil; após a multidão impostora da Fase 19, ~9,1 mil,
   com ~3,9 mil estáticas de palco/cenário). Sem GPU
   preprocessing no WebGL2, extração/culling/sort são CPU em uma
   thread: a RTX espera. *Confirmar:* toggles `?qa=` desligando
   partículas do BH / MSAA / metade das luzes, medindo ms no D.
2. **Fill transparente aditivo em HDR+MSAA4** no pico (drop):
   36 feixes × 3 camadas de cone + 18 lasers + halos + véus +
   bloom 1024 sobre canvas de até 3,7 Mpx, com overdraw estimado
   de 8–15× na região palco/céu (camadas gigantes double-sided
   rasterizam frente e verso). *Confirmar:* FPS
   melhora muito ao reduzir a janela do navegador pela metade
   (fill cai ~4×) sem mudar a cena.
3. **GPU errada ou sem aceleração no Chrome** (integrada,
   blocklist, aceleração de hardware desligada): explicaria
   frame alto mesmo em groove/demo. *Confirmar:* `chrome://gpu`
   mostrando a RTX 5060 como renderer WebGL e "Hardware
   accelerated" nos itens gráficos.
4. **Canvas maior que o necessário** (monitor 1440p/4K, zoom do
   navegador >100% inflando o DPR). *Confirmar:* anotar
   resolução do monitor e zoom; testar em janela 1080p.
5. **Contenção com VirtualDJ/Bridge/OBS** — improvável na foto
   (demo interno, Bridge desconectado), mas real no uso normal.
   *Confirmar:* comparar D no demo vs. tocando.
6. **Compilação de shader / primeiros segundos**: o medidor cobre
   ~10 s; se a foto foi logo após abrir, parte do pior frame é
   warm-up. *Confirmar:* esperar 30 s e reler o D.

O medidor D é a prova. Sem número do PC dele, ninguém inventa
FPS: QA headless em SwiftShader não é comparável e serve só
para imagem íntegra e ausência de panics.

## 4. Orçamento de performance (teto por frame)

Alvo: **60 FPS no PC do Gabriel** = 16,7 ms/frame, com margem.
Orçamento de trabalho: **≤12 ms** somando CPU do jogo +
submissão, deixando ~4,7 ms para navegador/compositor/VirtualDJ.
Quem estourar um teto precisa compensar em outro ou justificar
com medição no D.

| Recurso | Teto | Observação |
|---|---|---|
| Entidades vivas totais | **≤ 4.000** | Hoje ~11 mil (pré-Fase 19). Entidade é o recurso escasso no WebGL2. |
| Entidades animadas por frame | **≤ 1.500** | O resto: estático, chunk, shader ou atualização escalonada. |
| Draw calls visíveis | **≤ 800** | Contando batches, não objetos. Opaco mesmo mesh+material = 1 draw; **transparente = 1 draw por entidade, sempre**. |
| Draws transparentes | **≤ 300** | Hoje ~3,5 mil. Partícula aditiva individual é proibida acima de ~100 unidades: fundir em mesh dinâmico/bandas ou testar opaco unlit HDR. |
| Triângulos visíveis | **≤ 1,5 M** | Raramente é o gargalo aqui; não gastar à toa mesmo assim. |
| Superfícies transparentes grandes | **≤ 40 simultâneas** e overdraw total **≤ 3× a tela** | Cone/véu/halo apagado sai do raster (gating, §5). |
| Luzes reais (PBR) | **≤ 16**, sem shadow maps | Luz nova só trocando por outra ou provando custo no D. |
| Materiais únicos | **≤ 250** | Hoje ~550–650 (só a luz ~383, um por entidade animada; 250–400 updates/frame). Compartilhar por grupo. |
| Meshes únicos | **≤ 250** | Primitiva repetida reusa handle; variação vai no transform/atlas. |
| Alocação no caminho quente | **0 por frame** | Sem `format!`, `clone` de coleção, `String` nova em sistema de frame. |
| Upload de textura | **≤ 1 redraw pequeno/frame** | Telão/letreiro com buffer reusado e frame idêntico sem re-upload. |
| CPU por sistema | **≤ 1,5 ms** cada, **≤ 6 ms** somados | Medir antes de otimizar; sistema novo declara o custo esperado. |
| Canvas | **≤ 3,7 Mpx** (teto atual) | Baixar abaixo do nativo = decisão do Gabriel. |
| Wasm | **≤ 38 MB**, crescimento **≤ 150 KB/fase** | Hoje ~35,7 MB (Fase 18). Feature mínima no Cargo sempre. |

Orçamento por sistema (alvo após a Fase 19):

| Sistema | Entidades | Draws | Nota |
|---|---|---|---|
| Multidão impostora | ~63 | ~63 | 2.600 silhuetas em chunks; zero entidade por pessoa. |
| Drones + sparks | 880 | ≤ 12 | Próximo alvo de instancing customizado (§8). |
| Buraco negro | ≤ 800 | ≤ 40 | Hoje 2.645 entidades/~2.640 draws transparentes: fundir partículas em bandas/meshes dinâmicos é a correção nº 1. |
| Rig de luz (feixes/lasers/blinders) | ≤ 700 | ≤ 200 | Hoje ~1.619 entidades, 150–350 draws, ~383 materiais: compartilhar material por grupo, fundir motes por feixe. |
| Palco + esculturas | ≤ 600 | ≤ 250 | Hoje parte das ~3,9 mil estáticas: fundir por material; animação celeste é transform barato. |
| Cenário/parque | ≤ 600 | ≤ 200 | Longe e lento: atualização escalonada, batching agressivo, cull de verso nas camadas planas. |
| Telão/letreiros/post | ~10 | ~15 | Custo é fill e upload, não entidade. |
| **Total** | **≤ 4.000** | **≤ 800** | Margem para crescer sem renegociar tudo. |

## 5. Regras de escalabilidade (obrigatórias)

1. **Impostor/instancing/shader primeiro.** Multidão, partículas,
   drones, cristais, bandeiras: nunca entidade por objeto acima
   de ~200 unidades sem justificativa escrita e medição.
2. **Mesmo mesh + mesmo material** para tudo que repete. Variação
   por instância vai em transform, atlas, cor de vértice ou
   shader — não em material novo. E lembre: isso só batcha
   opaco/alpha-mask; **transparente nunca batcha** — brilho em
   massa se funde em poucos meshes dinâmicos ou vira opaco
   unlit HDR quando a acumulação aditiva não é o efeito.
3. **Gating de invisível:** efeito com contribuição <1/255 sai do
   raster (`Visibility::Hidden`), com ataque instantâneo no
   mesmo frame em que acende. Apagado não desenha, não anima,
   não marca material.
4. **Epsilon antes de `get_mut()`:** material/transform só é
   marcado alterado com mudança real acima da quantização.
   Reescrever o mesmo valor todo frame é upload disfarçado.
5. **Zero alocação no caminho quente:** buffers reusados com
   swap, texto em cache por faixa, comparação por componentes
   em vez de `format!`, query de URL lida uma vez.
6. **Atualização escalonada invisível:** longe/lento atualiza em
   frames alternados ou por banda; perto e no beat, todo frame.
   Se dá para ver a diferença, não é otimização, é corte.
7. **Emissivo é `unlit`:** superfície que só emite cor não roda o
   loop PBR das luzes. Cor HDR vai no `base_color`; textura uma
   amostragem só.
8. **Estático funde:** geometria que não se move vira poucos
   meshes grandes por material, não centenas de entidades.
9. **QA de performance junto do QA visual:** toda fase reporta
   entidades/draws/triângulos antes/depois e screenshots
   olhados provando imagem idêntica. FPS só com número do D no
   PC do Gabriel.
10. **Feature nova nasce com orçamento:** quem propõe declara
    entidades, draws, fill e CPU esperados contra a tabela do
    §4. Estourou, compensa ou espera a alavanca estrutural (§8).

## 6. O que nunca fazer

- Cortar resolução, MSAA, bloom, contagem de multidão/drones ou
  detalhe e chamar de otimização.
- Entidade por partícula/pessoa/drone "só por enquanto".
- Material ou mesh novo dentro de loop de spawn repetido.
- `get_mut()` incondicional em sistema de frame.
- Transparente grande sempre visível "porque o alfa é zero".
- Ligar shadow maps, prepass ou deferred sem medição e decisão.
- Trocar WebGL2 por WebGPU num build só, sem fallback (§8).
- Service worker de COOP/COEP para threads wasm (§2).
- Inventar número de FPS a partir de QA headless.

## 7. Como medir (protocolo do D)

1. F5 no endereço fixo, esperar ~30 s (warm-up de shader).
2. Tocar normalmente; apertar **D** e anotar FPS médio, 1% low,
   frame médio e pior frame **no drop com drones/lasers** e
   também em groove.
3. Anotar câmera, momento da música, resolução do monitor,
   zoom do navegador e se VirtualDJ/OBS estavam abertos.
4. Se FPS < 30 mesmo em groove: conferir `chrome://gpu`
   (renderer WebGL = RTX 5060? aceleração ligada?) e testar
   janela pela metade para separar fill de CPU (§3).
5. Comparar sempre o mesmo cenário antes/depois da mudança.

Instrumentação a adicionar quando houver folga: no D, contagem
de entidades/draws visíveis, pixels do canvas, backend ativo e
tempo de CPU de update vs. submissão. Sem isso, cada fase
otimiza no escuro.

## 8. Caminho de evolução (priorizado)

1. **Multidão impostora (Fase 19, em curso):** maior bloco de
   entidades some; pré-requisito para qualquer leitura de FPS.
2. **Fundir partículas aditivas (maior ROI, correção barata):**
   buraco negro em bandas radiais/meshes dinâmicos (−2.600
   draws), drones fundidos ou opaco unlit HDR (640→~4 draws),
   motes fundidos por feixe (288→36), materiais da luz
   compartilhados por grupo (~383→~80), `cull_mode` de verso nas
   camadas planas gigantes (metade do fill delas), luzes
   16→7–9 com ranges curtos, telão/letreiro adaptativos quando
   frame >33 ms. Validar com toggles `?qa=` medindo ms no D
   antes de refatorar no escuro.
3. **Instancing customizado** onde fundir não basta (drones com
   morph, sparks): buffer de instâncias, animação em lote na
   CPU ou shader. E **fundir estático do palco/cenário** por
   material (ganho é CPU de extração).
4. **WebGPU dual-build** (a alavanca grande): dois wasms, loader
   JS sonda `navigator.gpu?.requestAdapter()` e carrega o build
   WebGPU só com adapter válido, senão o WebGL2 atual. Exige
   editar `.github/workflows/deploy.yml` — o conector GitHub
   não escreve em workflows, então **o Gabriel edita esse
   arquivo manualmente uma vez** (ou autoriza outro caminho).
   Ganhos esperados: GPU preprocessing/culling, compute para
   partículas/multidão, submissão mais barata. Riscos: adapter
   nulo em driver blocklisted, diferenças visuais sutis de
   resolve MSAA/bloom — exige QA visual lado a lado antes de
   virar padrão.
5. **Build nativo Windows** como teto de referência: se um dia o
   navegador virar o limite absoluto, o mesmo código Bevy roda
   nativo com Vulkan/D3D12. Não é o produto (o ritual é F5),
   mas mede quanto o navegador custa.

## 9. Números atuais medidos no código

- Versão publicada: **0.18.0**; wasm **35.714.292 bytes**
  (`dist/show3d_bg.wasm`), perfil release opt-level 3 + LTO thin
  + codegen-units 1 + SIMD128/bulk-memory.
- Canvas: teto de ~3,7 Mpx e DPR ≤1,5 (`index.html`).
- Post: HDR + AgX + bloom mip 1024 + MSAA4, sem shadow maps
  (`src/post.rs`).
- Luzes reais: 16 no caminho PBR; emissivos principais já
  convertidos para `unlit` na Fase 17.
- Auditoria de código em 17/12 (snapshot já com Fase 19 local):
  ~9,1 mil entidades, ~3.200–3.600 draws/frame sem drones
  (~3.900–4.400 com), ~0,55–0,85 M triângulos (triângulo não é
  o gargalo), ~550–650 materiais, ~200–260 meshes, 16 luzes
  reais sem sombras, overdraw estimado de 8–15× no palco/céu.
  Buraco negro: 2.645 entidades/~2.640 draws transparentes.
  Luz: ~1.619 entidades, ~383 materiais. Estático
  palco/cenário: ~3,9 mil entidades. Estimativas de código,
  não contagem de runtime — a instrumentação do §7 fecha a
  lacuna. A Fase 19 local também já baixou o teto de canvas
  para ~2,35 Mpx e o bloom para mip 512 (frente paralela).
- Multidão impostora local (Fase 19, frente paralela): 2.600
  silhuetas, ~63 entidades/draws, ~20 mil triângulos.

## Fontes

- Bevy, features `webgl2`/`webgpu` (webgpu substitui webgl2 no
  mesmo build): https://docs.rs/bevy/latest/bevy/
- Bevy + WebGPU (compute e potencial de velocidade):
  https://bevy.org/news/bevy-webgpu/
- wgpu, limitações do backend WebGL2 (sem compute/indirect):
  https://wgpu.rs/doc/wgpu/struct.DownlevelFlags.html
- Chrome, WebGPU: suporte, contexto seguro, adapter nulo e
  limitação de adapter no Windows:
  https://developer.chrome.com/docs/web-platform/webgpu/troubleshooting-tips
- Bevy, batching/instancing automático (mesmo mesh+material):
  https://bevy.org/news/bevy-0-12/
- GitHub Pages sem headers customizados (logo sem COOP/COEP):
  https://dropto.run/blog/headers-static-site


## 10. Fase 20 — fusão executada (17/12/2026, v0.20.0)

Evidência que disparou: após a Fase 19, Gabriel mediu **FPS 16,
frame 63,2 ms, render 1920x945 DPR 1.00** no demo em BREAKDOWN —
multidão e resolução fora da equação, restando os draws
transparentes sem batching. Correções aplicadas, mesma imagem:

| Sistema | Antes | Depois |
|---|---|---|
| Buraco negro | 2.640 entidades / 2.638 draws | **24 / 22** (5 meshes dinâmicos de partículas + poeira fundida) |
| Drones + sparks | 880 entidades/draws | **7 draws** |
| Rig de luz | 1.619 entidades, 383 materiais, ~290–480 draws | **100 entidades, 60 materiais, ~68 draws** |
| Cenário/mainstage | primitivas estáticas individuais | fundidas por material, cull de verso em camadas planas |
| Multidão | ~63 draws (Fase 19) | idem |

Instrumentação no **D**: entidades visíveis, draws estimados
(transparente = 1/entidade; opaco agrupado por mesh+material),
transparentes separados e CPU do update (First..Last, média
móvel). Luzes reais mantidas em 16 — reduzir para 7–9 mudaria a
imagem, decisão do Gabriel se um dia quiser. Próximo número dele
no D fecha o diagnóstico: se draws ~≤800 e FPS ainda baixo, o
restante é fill (overdraw/MSAA) ou submissão, e a alavanca é
WebGPU dual-build (§8).

## 11. Fase 21 — fill, luzes, entidades, WebGPU preparado (17/12/2026, v0.21.0)

Evidência real do Gabriel após a Fase 20: **FPS 38, 1% low 25,
frame 26,1 ms, entidades 4.128, draws ~539 (transparentes 226),
CPU update 4,5 ms, render 1920x945, Bridge+VirtualDJ tocando**.
CPU e draws dentro do orçamento; os ~21 ms restantes são
GPU/fill/submissão no WebGL2. Auditoria de overdraw (câmera
frontal monumental, pico no drop): ~5,9 telas transparentes
rasterizadas + ~5 opacas/Mask por frame (estimativa ±30%).
Cortes aplicados, mesma leitura de imagem (QA olhado):

| Corte | Economia estimada |
|---|---|
| Quads da multidão recortados ao suporte alfa (braços y 0,70–1,0; corpo x 0,165–0,835; tampo) | **−1,6–1,7 telas** rasterizadas |
| Backdrop do buraco negro recortado à faixa visível acima do céu (resto era 100% rejeitado por profundidade) | −0,51 tela |
| Cards de haze: quad → disco (cantos alfa 0) | −0,24 tela |
| Overlay de cabinets do telão removido (matriz já vem no conteúdo; a emenda lia como dois painéis) | −0,12 tela Blend |
| Cones de feixe/laser + lentes/motes: cull de verso + rgb×2 | −0,10 tela |
| Flare do BH quad→disco, streak recortado ao suporte | −0,085 tela |
| Fóton/halo/jets/partículas do BH e drones/sparks: cull + ×2 | −0,03 tela |
| **Total** | **≈ −2,7 telas/frame (~45% do fill transparente)** |

Luzes: 15 clusterizáveis → **11** (removidos 2 spots de piso
mirados na multidão unlit e 2 rims de multidão redundantes com
o rim do atlas; laterais mantidas) e ranges encurtados com
compensação de intensidade p/ o grid de clusters do WebGL2
refinar (wash 105→65 m, spots cabine 70→48, laterais 95→55,
crowd key 55→42, spill 42→30, chave cabine 20→15). Bloom:
mip máximo 512→384 (−44% dos fragmentos intermediários) com
intensidade 0,35→0,37. MSAA4 mantido — sem prova de
equivalência visual, não troca.

Entidades: `main.rs` ganhou o mesmo `Batch` de
cenário/mainstage — ~2.350 primitivas estáticas opacas
(incl. ~1.172 do truss) fundidas por material em ~40
entidades; D esperado ~4.128 → ~1.800 (proxy: entidades com
mesh visível; ganho é CPU de extração/culling, draws opacos já
instanciavam).

Correção visual junto (captura real do Gabriel): telão como
**um painel contínuo** — fundo dos 12 programas virou campo
saturado full-bleed (antes quase preto = faixa morta), EQ
ocupa a altura toda, overlay de cabinets fora; multidão no
padrão Daft Punk — massa quase preta em silhueta, rim sutil do
campo só nas bordas, sem roupa colorida, celulares como
pontinhos brancos pequenos/discretos. Draws da multidão
mantidos ~63.

WebGPU: dual-build preparado e provado localmente — feature
`webgpu` no Cargo (build atual intocado sem a flag), loader JS
em `index.html` sondando `navigator.gpu` + existência do
arquivo, fallback WebGL2 com flag de sessão e watchdog,
`?backend=webgl2|webgpu` p/ A/B, backend no diagnóstico **D**.
Falta 1 passo manual do Gabriel: colar `tools/deploy-webgpu.yml`
em `.github/workflows/deploy.yml` (conector sem permissão de
workflows) — passo a passo em `docs/WEBGPU.md`. Sem isso o
site segue WebGL2 normalmente.

Restante opcional, só com evidência nova: compor nebulosas
num quad (−0,59 tela, perde drift relativo), assar camada de
piso redundante (−0,26), spots/halos em disco (−0,05), A/B
MSAA2 com prova visual. Próxima medição do Gabriel no D
(FPS/frame/entidades/draws/backend no drop com drones) fecha
o diagnóstico desta fase.


## 12. Fase 22 — buraco negro estável + painel dos drones

Buraco negro sem sync com a música (pedido do Gabriel: bloom no
kick atrapalhava): brilho constante contido (anel ~15 HDR no
pico antigo -> ~1,6), flare/streak praticamente desligados, sem
pulso/escala de beat, sem apagar no silêncio e sem tinte do
campo. Materiais constantes => epsilon da Fase 17 faz o
`set()` não re-subir nada após o primeiro frame; fill do céu
cai junto (menos HDR p/ o bloom processar). Painel dos drones
(tecla P): config/preview via JSON+seq lidos só quando mudam
(parse 1x por aplicar, fora do caminho quente); formações
customizadas reusam o mesmo morph/meshes fundidos (7 draws),
frase/desenho reamostrados p/ 640 pontos no parse. Custo de
frame: zero novo em regime.


## 13. Fase 23 — parque vivo (entorno) dentro do orçamento

Pedido do Gabriel: entorno bem vivo (montanha-russa perto,
roda-gigante, base de foguetes, dirigível, passarelas, torres,
fontes, arquibancadas) sem devolver o lag. Desenho seguindo §5:
estático fundido por material no mesmo padrão da Fase 20
(primitivas viram ~14 entidades, 1 draw/material); animação é
transform barato — roda 1 grupo + 12 cabines x2, trem 4x2,
foguete 3 + 8 baforadas de fumaça (esferas aditivas, gating
fora do lançamento), dirigível 5, beacons 2, fontes 2 jatos
aditivos. Total novo: ~55 entidades, ~50 draws dos quais ~12
transparentes — dentro dos tetos de 800/300 com folga. LED do
parque reusa FieldColors com epsilon (2 materiais animados).
A rodinha antiga do main.rs (12 cabines x3 entidades + raios)
foi removida, compensando parte do custo. QA determinístico:
`?qa=1,park=rocket|loop` força foguete subindo / trem no loop.


## 14. Fase 24 — lasers legíveis + haze/CO2 + flare dentro do orçamento

Pedido do Gabriel: lasers quase invisíveis, sem exagerar; névoa/
CO2 p/ o feixe atravessar; mais lasers na estrutura; flare
quando o laser bate na câmera. Custo declarado: +12 entidades
de laser (gated por contribuição, como sempre), +1 mesh de
motes de haze do feixe (300 octaedros fundidos), +1 mesh de
flare (2 quads, colapsado fora do alinhamento), +1 mesh de
núcleo de CO2 (8 cones) e 6 cartões verticais de haze dentro
do mesh de spots existente (zero draw novo). Pico estimado:
+15 draws transparentes sobre os ~539/226 medidos no D do
Gabriel (Fase 20) — segue dentro de 800/300. Fill novo é
fino por desenho: glow do laser 0,34 m de raio, cartões de
haze alfa 0,014-0,030 com ruído, motes de poucos px, flare só
no evento. QA determinístico: `?qa=1,...,co2=1` força os
jatos e `laser=flare` mira um laser na câmera p/ capturar o
flare. Fogo de palco: +2 draws fundidos (11 jatos x 3 camadas
+ fumaça) gated fora do pico e 3 luzes quentes só na salva
(clusterable segue <=16). Foguete/dirigível refeitos: +8 draws
opacos/transparentes gated, +1 luz pontual na decolagem,
texturas procedurais 512² geradas em código (zero download).
QA extra: `flame=1`, `park=rocket-pad|rocket-launch|blimp`.
FPS real continua sendo o número do D no PC dele.

## 15. Fase 25 — telao gigante, sem dirigivel

Telao 41,2x18,2 m -> 68x21,4 m (torre a torre): mesmo 1 draw
opaco unlit, area de fill opaco maior sobre backdrop que ja era
desenhado atras (sem overdraw novo relevante). Textura do
conteudo 512x256 -> 768x240 (matriz 128x40 celulas de 6 px):
redesenho a 20 Hz com buffers reusados, upload ~1,4x o de
antes. Dirigivel removido: -6 draws (casco, aneis/gondola,
lemes, faixa LED, janelas, nariz) e -1 textura 512² gerada.
Segue dentro de 800/300. FPS real e o numero do D no PC dele.


## 16. Fase 26 — referencia vermelha (densidade fundida)

Novo `src/reference.rs`: torres/painéis de nebulosa, line
arrays, banners, postes, passarela molhada, grades, arco do
telão, átomos, balões, torres de asa em truss, string lights e
caminhos de luz. Quase tudo entra em Batch opaco por material
(1 draw por material do módulo, ~35 draws novos estimados no
total) + 1 véu transparente fino sobre a passarela + painéis/
grades instanciados por mesh/material compartilhados. Balões e
átomos animam por transform (10 entidades). Multidão: 3.600
impostores + primeiro plano maior nos mesmos ~63 chunks/draws
(só triângulos a mais, sem entidade nova). Lasers do drop: 5
pares + banco extra a 0,38 e núcleo/glow menores = menos fill
transparente no pico. Wasm local ~35,92 MB (+~94 KB sobre a
Fase 25, dentro do teto de +150 KB/fase). Segue dentro de
800/300 pelos números do D da Fase 20 (~539/226) somados ao
delta declarado. FPS real continua sendo o número do D no PC
do Gabriel.


## 17. Fase 27 — iteracao rumo a referencia (material/densidade)

Criticos multiagente avaliaram a Fase 26 abaixo do estimado
inicial (densidade percebida ~44%: objetos fora do frame nao
contam). Fase 27 traz a densidade p/ dentro do frame: torres
maiores, asas LED anguladas, segunda fileira de postes/banners,
skyline em arcos, catwalk/fixtures/escadas, multidao 4.300 +
primeiro plano maior nos mesmos chunks, passarela mais larga,
nevoa em 3 camadas finas (+3 draws transparentes, alfa
0,038-0,062), telão W sem ecos em X, camera hero recuada.
Quase tudo Batch opaco fundido = 0 draw novo; transparente
liquido +3. Segue dentro de 800/300 pelos numeros do D.
Proximo salto documentado: WebGPU dual-build (passo manual no
workflow) e/ou assets reais p/ material fotografico.

## 18. Fase 28 — P0 do critico (menos transparente, mais leitura)

Camera hero baixa/perto, grades segmentadas em primeiro plano
(instanciadas, mesmo mesh/material), passarela estreita/escura,
atomo do piso menor. Fumaca de chama (44 octaedros, 1 draw
transparente) removida; chamas 11->6 jatos so no deck (mesmo
1 draw, menos vertices). Lasers: pares contidos (drop/high 3,
groove 2, Tunnel sem excecao de 9) e extra do drop so o par do
chao = 8 linhas no drop; feixes volumetricos mais grossos
(raio x2,8) com alfa menor e densidade menor (drop 0,50->0,28)
= ~10 cones legiveis em leque para fora, draws transparentes
do pico caem ~1/3. Telao preto/W afiado, eclipse com halo
cortado, multidao silhueta legivel, nebulosa do ceu vermelha
(mesmos 6 quads). Wasm local ~35,92 MB. Dentro de 800/300.
FPS real continua sendo o numero do D no PC do Gabriel.


## 19. Fase 29 — P0 restantes (telão/passarela/céu/torres)

Telão: base LED pontilhada + arco + W compostos sobre os 12
programas na mesma grade/textura/upload (CPU 5.120 células a
20 Hz, 0 draw novo). Passarela molhada e grades: textura opaca
reescrita (streaks/poças/átomo assados) e estrutura de grade
fundida nos Batch existentes (0 draw novo, véu transparente
existente com alfa menor). Céu: leque monumental de 5 pares
branco/vermelho em 1 entidade/mesh/material/draw transparente,
compensado por lasers/feixes de palco mais contidos (pico
líquido estimado -3 a -5 transparentes); eclipse maior na
mesma contagem de peças, BH estável sem sync/kick bloom.
Torres/planetas/observatórios: nebulosa vermelho profundo
(mesmas texturas/materiais). Multidão 5.000 impostores nos
mesmos ~63 chunks/draws, atlas com mipmaps manuais (+0,67 MB
GPU, cache de textura melhor na minificação). Wasm local
35.949.705 bytes (+29.201 sobre a Fase 28). Dentro de 800/300
pelos números do D somados ao delta declarado. FPS real
continua sendo o número do D no PC do Gabriel.

## 20. Fase 30 — telão de festival multicolorido

Pedido do Gabriel: vários formatos/desenhos/animações no telão
reagindo à batida e várias cores (a referência vermelha era só
referência). Telão: 18 programas (12 anteriores + átomo,
planeta, coração, nota, espiral, waveform; W/onda virou um
programa entre eles, na cor do campo) na mesma grade
128x40/textura 768x240/upload 20 Hz, buffers reusados, 0 draw
novo. Compósito sem desenho imposto: base LED pontilhada sempre
acesa + arco na cor do campo, teto suave anti-pastel pulsando
com kick/snare/hat. Cor: paleta de 8 cores por preset girando
por frase (16 beats tocando, 32 breakdown/idle), um campo
saturado por momento coerente entre telão/LEDs/feixes/lasers/
asas, acento de contraste +3 na roda. Big Room gira a roda
inteira (vermelho, laranja, magenta, roxo, azul, ciano, verde,
dourado). Dentro de 800/300; FPS real é o D no PC do Gabriel.

## 21. Fase 31 — remodelação completa (prancheta Sculta)

Palco (A: reference.rs/mainstage.rs), parque (B: park.rs) e
entorno (C: scenery.rs) remodelados desenhando cada prop na
Sculta (GPL-3.0, só prancheta em tools/sculta-*/; geometria
traduzida p/ primitivas Batch/meshkit, sem .glb no jogo),
mais o line array principal remodelado antes. Deltas
declarados pelas frentes: line array -14 draws/+42k tri;
A +1 draw/+49k tri; B +1 draw/+55k tri; C +6 draws/+105k
tri. Líquido: -6 draws, +251k triângulos sobre a última
medição real do D do Gabriel (Fase 20/21: ~539 draws, 226
transparentes, ~1.800 entidades) = ~533 draws estimados,
transparentes sem delta declarado (~226), entidades na
mesma ordem (~1,8 mil, props fundidos em Batch). Medicao
real no QA integrado (diagnostico D, groove hero cam17,
SwiftShader): 1.448 entidades, ~547 draws, 189
transparentes — abaixo do estimado e dos tetos; pico de
drop pode variar. Tetos:
800 draws / 300 transparentes / 1,5M tri / 4.000 entidades
— dentro, com a ressalva de que draws/tri são soma de
deltas declarados sobre medição antiga, não medição nova.
Wasm local 36.065.747 bytes (+115.228 sobre os 35.950.519
publicados da v0.30.0; line array local era 35.953.708).
Nada publicado nesta fase: pacote v0.31.0 preparado local.
FPS real continua sendo o número do D no PC do Gabriel
(RTX 5060) — sem promessa de 60.

## Público: teste A/B sem mudar a cena

A multidão normal continua com 5.000 silhuetas no campo e 268
no primeiro plano, com os mesmos planos cruzados, atlas, braços,
celulares, névoa e reação à música. As silhuetas opacas com recorte
usam um material específico: amostra o atlas, descarta o fundo e
aplica a mesma cor e névoa, sem montar o material completo de PBR.
Os corpos também são emitidos da frente para trás dentro de cada
lote (favorece a câmera principal). Não alteramos a quantidade de
luzes, bloom, MSAA, resolução ou a ponte com o VirtualDJ.

- `?look=eclipse&backend=webgpu`: render do público otimizado.
- `?look=eclipse&backend=webgpu&crowd=baseline`: render do público com o
  material original, mesma densidade e qualidade.
- `?look=eclipse&backend=webgpu&crowd=off`: isolamento do custo da
  multidão. Não é um preset para jogar. Use `backend=webgl2` para testar
  esse outro renderizador separadamente.

Aguarde o aquecimento, use a mesma resolução/zoom e a mesma câmera, e
aperte **D**. Compare FPS, tempo em ms e 1% low nas mesmas partes do
demo (ou da mesma faixa no VirtualDJ). Não compare números do
SwiftShader com os da RTX 5060. O script `tools/crowd_benchmark.py`
automatiza o teste no demo com os builds servidos por HTTP.
