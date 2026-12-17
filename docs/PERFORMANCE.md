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
- **Batching automático do Bevy**: entidades com o mesmo
  `Handle<Mesh>` **e** o mesmo `Handle<Material>` viram um draw
  instanciado. Mesh ou material diferente = draw separado. Criar
  material por objeto destrói o batching silenciosamente.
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

1. **CPU single-thread com ~11 mil entidades** (multidão antiga
   ~5,5 mil, partículas do buraco negro ~2,6 mil, drones+sparks
   880, rig de luz ~1,9 mil, cenário/palco o resto), cada uma
   com transform/extração/fila por frame, sem GPU preprocessing
   no WebGL2. *Confirmar:* FPS sobe muito com a multidão
   impostora (Fase 19, frente paralela: ~63 entidades/draws e
   ~20 mil triângulos no lugar de ~5,5 mil entidades/~0,76 M).
2. **Fill transparente aditivo em HDR+MSAA4** no pico (drop):
   36 feixes × 3 camadas de cone + 18 lasers + halos + véus +
   bloom 1024 sobre canvas de até 3,7 Mpx. *Confirmar:* FPS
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
| Draw calls visíveis | **≤ 800** | Contando batches, não objetos. Mesmo mesh+material = 1 draw. |
| Triângulos visíveis | **≤ 1,5 M** | Raramente é o gargalo aqui; não gastar à toa mesmo assim. |
| Superfícies transparentes grandes | **≤ 40 simultâneas** e overdraw total **≤ 3× a tela** | Cone/véu/halo apagado sai do raster (gating, §5). |
| Luzes reais (PBR) | **≤ 16**, sem shadow maps | Luz nova só trocando por outra ou provando custo no D. |
| Materiais únicos | **≤ 250** | Material por objeto quebra batching; compartilhar sempre. |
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
| Buraco negro | ≤ 800 | ≤ 40 | Partículas são o segundo maior bloco; fundir em poucos meshes. |
| Rig de luz (feixes/lasers/blinders) | ≤ 700 | ≤ 200 | Gating de apagado obrigatório; motes só em feixe aceso. |
| Palco + esculturas | ≤ 600 | ≤ 250 | Estático funde; animação celeste é transform barato. |
| Cenário/parque | ≤ 600 | ≤ 200 | Longe e lento: atualização escalonada, batching agressivo. |
| Telão/letreiros/post | ~10 | ~15 | Custo é fill e upload, não entidade. |
| **Total** | **≤ 4.000** | **≤ 800** | Margem para crescer sem renegociar tudo. |

## 5. Regras de escalabilidade (obrigatórias)

1. **Impostor/instancing/shader primeiro.** Multidão, partículas,
   drones, cristais, bandeiras: nunca entidade por objeto acima
   de ~200 unidades sem justificativa escrita e medição.
2. **Mesmo mesh + mesmo material** para tudo que repete. Variação
   por instância vai em transform, atlas, cor de vértice ou
   shader — não em material novo.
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
2. **Instancing customizado de drones/sparks e partículas do
   buraco negro:** 880 + ~2,6 mil entidades viram poucos draws
   com buffer de instâncias; animação continua na CPU em lote
   ou migra para shader. Maior ganho estrutural restante no
   WebGL2.
3. **Fundir estático do palco/cenário** por material e revisar
   superfícies transparentes grandes contra o teto de overdraw.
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
- Entidades estimadas pré-Fase 19: ~11 mil (multidão ~5,5 mil;
  buraco negro ~2,6 mil partículas; drones+sparks 880; rig de
  luz ~1,9 mil; palco/cenário o resto). São estimativas de
  código, não contagem de runtime — a instrumentação do §7
  fecha essa lacuna.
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
