# Diário técnico de evolução contínua

Registro de mudanças solicitadas a partir de 22/12/2026 às 02h13 BRT. Cada rodada inclui
motivação, referência, código, status e evidência (incluindo os limites da validação).
As versões anteriores aparecem nos PRs e na documentação específica; este diário não
atribui à rodada resultados de versões diferentes.

## Rodada 1 — 22/12/2026, 02h16 BRT — luz sobre a plateia

**Motivação:** em imagens reais da versão anterior, o público animado ficava quase
preto nos planos panorâmicos. A plateia precisava ser legível sem competir com o palco.
Inspirado nos washes de público do
[Bassrush Arizona](https://chauvetprofessional.com/news/luis-torres-creates-party-atmosphere-at-bassrush-arizona-with-164-chauvet-professional-fixtures/)
e na direção de [Matthew PJ Row](https://chauvetprofessional.com/news/matthew-pj-row-connecting-to-crowds-with-light/),
onde luz comunica conexão entre DJ e plateia e preserva contraste. Não copia ativos ou projetos desses shows.

**Mudanças:**
- Reequilíbrio das texturas procedurais da plateia: preenchimento escuro de roupa e
  detalhes de ombro/cabeça, preservando o contorno luminoso, geometria e máscara alfa.
- Intensidade base dos vértices da plateia aumentada sem alterar a distribuição,
  a densidade, o RNG, as poses ou os oito setores.
- Iluminação de dois planos (plateia e primeiro plano), com preenchimento neutro
  discreto complementado pela cor principal e cor de acento do palco. Silêncio e
  falso drop deixam ambiente mais baixo; groove, buildup e impactos confirmados têm
  intensidades distintas, preservando animação e contraste.
- Suavização e quantização dos tints em até 12,5 Hz, além de transições de estado;
  aproveita os materiais e texturas existentes. Nenhuma luz, entidade, draw call,
  nova amostra de textura ou passe gráfico. O código do shader não mudou.

- Regressões determinísticas de plateia, direção musical, fogos e layout do LED agora rodarão antes do build no pipeline de publicação.

**Arquivos:** `src/crowd.rs`, `src/crowd_lighting.rs`, `tests/test_show_models.sh`, `.github/workflows/deploy.yml`, `docs/EVOLUCAO.md`.

**Testes e estado:** candidata aprovada para publicação como alteração de baixo custo.
26 testes determinísticos Rust (5 da luz da plateia, 6 de movimento, 5 de direção musical,
6 de fogos, 3 do layout LED, 1 do painel) e 18 testes Node aprovados. Release WebGPU
com patches oficiais do projeto e `cargo check` WebGL2 passaram.
Em comparação de álgebra do shader inalterado, um interior de silhueta sob campo vermelho
(estimativa linear antes de tonemapping, não pixels capturados) passou de 0,000102 para
0,008970 de luminância; o limite de atualização de tints foi verificado.

A versão atual e a candidata carregaram o palco completo no Chrome isolado da nuvem
com SwiftShader WebGPU (640×360 para diagnóstico, câmera aérea, DROP simulado);
ambas emitiram HUD e sem falha fatal do renderer. O fetch do Bridge foi bloqueado
intencionalmente, por isso ambos mostraram erro de rede e demo interno.
As capturas GPU por software ficaram vazias em ambas; não servem como prova visual
nem benchmark. O PC pessoal permanece desligado; ainda não há validação real
na RTX 5060 desta rodada. A geometria, máscaras, dimensões, mips, shader e número
de materiais permanecem idênticos; a aprovação decorre desse orçamento de render
inalterado e dos testes de modelo/compilação/execução, não de alegação de FPS medido.
A nitidez nativa da versão publicada não foi alterada.

**Rastreabilidade da rodada 1:** PR #21, mesclado em 3fd18059d2d4e60969b4c3593e65507c9225a194.
GitHub Actions run 50980543743: build e deploy concluídos com sucesso.

## Rodada 2 — 22/12/2026, 02h24 BRT — câmera para o espetáculo aéreo

**Motivação:** a direção já escolhida musicalmente nem sempre enquadra fogos no céu
inteiro. A câmera próxima pode perder o ponto alto da explosão. Referências:
[produção multicâmera da Tomorrowland Freedom Stage](https://www.reddigitalcinema.com/beyond-cinema-stories/tomorrowland-multi-cam-live),
[produção Reggae Land 2026](https://www.blackmagicdesign.com/tw/media/release/20261029-01)
com planos amplos, câmera móvel e grua, e o [transmissor oficial da Tomorrowland](https://www.tomorrowland.com/article/tomorrowland-belgium-2024-live/).

**Mudanças:** quando um capítulo real de fogos já existente começa, o diretor automático
privilegia o plano frontal aberto (câmera 12, já usado nos registros reais da rodada
dos fogos) e mantém o enquadramento do céu até as brasas sumirem. Abertura suave de
0,75 beat, sem reiniciar/teleportar se o frontal já está ativo. Se houver entrada
musical durante o efeito, mantém o enquadramento e registra o drop, sem cortes
arbitrários. Câmera manual, FPV, revelação de grua em andamento, plano lateral
dedicado aos drones e silêncio/suspensão têm prioridade; não corta atrasado
depois de um desses enquadramentos acabar. Não cria nova câmera renderizada nem
mexe na posição existente de nenhum plano ou efeito. Seis testes de política
editorial foram adicionados ao conjunto do pipeline.

**Arquivos:** `src/light.rs`, `src/camera_sky.rs`, `tests/test_show_models.sh`,
`docs/EVOLUCAO.md`.

**Testes e estado:** 32 testes determinísticos Rust e 18 testes Node passaram;
release WebGPU com patches oficiais e `cargo check` WebGL2 também.
Teste controlado no Chrome da nuvem (WebGPU SwiftShader 640×360, capítulo
de crisântemos simulado): durante BREAKDOWN, a versão anterior indicou
"pista lateral" e a candidata "frontal aberto"; com câmera 3 manual a candidata
manteve "close da cabine". No DROP simulado, apresentou os enquadramentos
automático e manual previstos. Teste de tecla F no navegador headless não
registrou a troca de câmera tanto no original quanto na candidata; não foi
possível concluir a integração de entrada/FPV nesse ambiente. Os seis testes
de política incluem FPV/manual, retomada, falso drop e drones; as regras de
voo originais foram preservadas no código. Tentativa de injetar sinal
VirtualDJ sintético na nuvem não produziu HUD conectado, portanto a validação
integrada foi feita com o demo/fixture. Nenhuma medida nova de FPS na RTX nem
validação da apresentação ao vivo. Candidata de baixo custo com regras
determinísticas e comportamento de enquadramento confirmado.

**Rastreabilidade da rodada 2:** PR #22 mesclado em 1b2f1d4b510f225e26758bc429ad12658f837f98;
run 50981793237 concluído com sucesso; HTML e seis arquivos públicos
verificados HTTP 200 às 02h39 BRT. Rodada 1 verificada no site público às 02h31 BRT:
HTML apontava ao SHA correto e ambos JS/WASM (WebGPU/WebGL2), TikTok e aftermovie
retornaram HTTP 200 com os tipos de conteúdo previstos.

## Rodada 3 — 22/12/2026, 02h28 BRT — contraste entre fogos e feixes

**Motivação:** em um plano real da rodada de fogos, lasers verdes atravessam o céu
e disputam atenção com os rastros dourados. A direção de
[Nick Whitehouse](https://chauvetprofessional.com/news/nick-whitehouse-contrasting-light/)
enfatiza contrastes entre momentos e a de
[We Belong Here 2026](https://chauvetprofessional.com/news/chauvet-professional-helps-moshe-baskin-create-we-belong-here-festivals-engaging-vibe/)
equilibra os elementos de luz para que um não apague o outro. Aplicação independente
desses princípios no festival virtual, sem copiar o rig.

**Mudanças:** capítulo aéreo inicia um envelope rápido e termina com retorno suave.
Só os feixes apontados para cima têm intensidade reduzida gradualmente conforme
o ângulo, chegando a 48% do ganho original; leque branco do céu chega a 52%.
Todos os feixes horizontais e descendentes, incluindo os da plateia, mantêm
exatamente seu ritmo e intensidade. As quatro faixas de microtransientes têm
prioridade e ficam completamente intocadas, assim como o alinhamento retilíneo,
os padrões e movimento dos lasers, os washes, o LED central, a cor, o número de
feixes, materiais, geometrias e passes. Fora do capítulo e na retomada após
silêncio/aba suspensa, não há alteração do ganho. Nenhuma atualização adicional
de material, nenhum draw call novo; apenas fatores escalares nas atualizações
já existentes. Cinco regressões de contraste e recuperação no pipeline.

**Arquivos:** `src/light.rs`, `src/sky_light_balance.rs`,
`tests/test_show_models.sh`, `docs/EVOLUCAO.md`.

**Testes e estado:** 37 testes Rust, 18 Node; release WebGPU e check WebGL2
da rodada 3 passaram. As rodadas 3 e 4 foram testadas juntas: no demo DROP
com crisântemos e direção, a candidata em Chrome SwiftShader 640×360 informou
2 lasers base, 16 acentos sincronizados, 4 washes e 0 raios curvos, sem erro
fatal. Não havia sinal Bridge no fixture (micro=0); o modelo testa ganho
neutro e o código preserva os quatro slots micro. A calibração visual da
intensidade e as medidas na RTX ainda são pendentes.

## Rodada 4 — 22/12/2026, 02h30 BRT — alamedas com acabamento noturno

**Motivação:** os três acessos a atrações usam o mesmo piso genérico, com
quadriculado e linhas pouco legíveis. [Forbidden Forest](https://visual-architects.com/project/forbidden-forest/)
usa uma passagem de arcos iluminados para orientar o público;
[BlueDot](https://visual-architects.com/project/bluedot-festival/) explora uma
identidade cósmica e marcos geométricos de orientação. A proposta abaixo
reinterpreta esses princípios no piso original sem instalar novas estruturas.

**Mudanças:** placas de pedra escura com variação por peça, juntas com
microchanfro e granulação não repetitiva, canais embutidos de borda, pontos âmbar
com iluminação difusa desenhada no material, faixas de orientação verde-azuladas
segmentadas e discretas, marca orbital central e chevrons nos dois sentidos.
Todas as três entradas permanecem nas mesmas posições/dimensões. O mapa de
256×384 RGBA partilhado e opaco continua com a mesma resolução, um material
unlit, a mesma malha e os mesmos lotes. Alteração de cor gerada uma única vez
na inicialização, sem iluminação física adicional, shaders, texturas,
entidades ou trabalho por frame. Quatro regressões determinísticas adicionadas.

**Arquivos:** `src/park/promenade.rs`, `src/promenade_surface.rs`,
`tests/test_show_models.sh`, `docs/EVOLUCAO.md`.

**Testes e estado:** textura final isolada inspecionada em comparação lado a lado
com a anterior (mapas de cor diretamente gerados, não render 3D nem benchmark).
A intensidade dos pontos e da marca orbital foi refinada após inspeção.
41 testes Rust (37 anteriores + 4 do piso), 18 Node, release WebGPU e check WebGL2
passaram. Inicialização do palco completo no Chrome SwiftShader com fixture de
fogos/DROP completada sem erro fatal. Composição final e FPS na RTX ainda
pendentes; não foi alterada a resolução do festival. Rodadas 3 e 4 preparadas
para a mesma publicação, sem perder o registro individual.


**Rastreabilidade das rodadas 3 e 4:** PR #23, candidata exata
eec8b01c469f53791d91fd0e6d1ba279edf00ccc, mesclado às 02h39 BRT em
cddbb4665b171fe13c65877d422a55529c7e9723, run 50982986421 concluído.
Publicado e verificado às 02h48 BRT (HTML e seis arquivos públicos HTTP 200).

## Rodada 5 — 22/12/2026, 02h33 BRT — eco musical nos LEDs da arquitetura

**Motivação:** microataques do baixo, sintetizadores, caixa e agudos já aparecem
nos quatro raios dedicados e nas bordas do telão. As placas laterais e contornos
do palco ainda dependiam sobretudo do chase por beat e instrumentos gerais.
Referências: [AMF 2016](https://www.robe.cz/news/hands-in-the-air-for-robe-at-amsterdam-music-festival-2016)
combina pixel effects e luzes rápidas; [Perry's Stage no Lollapalooza](https://chauvetprofessional.com/news/chris-lisle-accents-angles-at-lollapalooza-perrys-stage-with-chauvet-professional/)
usa chase por seções; [Dystopia Festival](https://chauvetprofessional.com/news/concept-k-creates-total-environment-at-dystopia-festival-with-chauvet-professional/)
combina efeitos de pixels e luzes móveis para imersão techno.

**Mudanças:** os microtransientes já recebidos pelo Bridge alimentam quatro
grupos de acentos, um por slot dos lasers micro. Dois painéis de cada lado
respondem a ataques diferentes; contornos existentes seguem seus grupos
de materiais. Graves âmbar, médios violeta, agudos ciano, usando exatamente
a função de cor do laser micro. O ataque mais recente de cada slot prevalece
e rolls acelerados distribuem os acentos sem esperar o próximo kick. Mantém
a estrutura de segurança do show: não toca nos grupos centrais ou na faixa
larga da cabine, não compete com impacto e blackout, não cria drop/beat,
não reativa dados antigos. O pico adicional é limitado a 18% nos painéis e
14% nos contornos (antes de tonemapping), sem elevar a luz em um ponto
originalmente apagado. O ganho não muda sem microataque válido. Sem novas
entidades, assets, nós ou draw calls; usa a atualização de materiais existente.
Cinco testes determinísticos de cor, limites, agrupamento, deduplicação e guardas.

**Arquivos:** `src/light.rs`, `src/architectural_accents.rs`,
`tests/test_show_models.sh`, `tests/micro-contract/{Cargo.toml,Cargo.lock,src/lib.rs,pcm_fixture.py}`,
`.github/workflows/deploy.yml`, `docs/EVOLUCAO.md`.

**Testes e estado:** 46 modelos Rust passaram; além disso, foi criado um teste
de contrato que usa o parser real de áudio e a lógica nova de acentos,
sem Bevy/GPU. Os 13 testes de contrato (incluem 5 testes de acentos já
contados nos modelos) passaram; foi executado também com os dois fixtures
do detector PCM real, com o trecho acelerando sem depender de kick:
13 ataques distintos de banda média e 28 quadros de acentos; 13 ataques de
banda aguda e 27 quadros de acentos (snapshots simulados de 30 Hz,
não frames de render). Pacotes inválidos, antigos e silêncio ficam neutros.
O contrato básico passou a rodar no CI; o gerador PCM opcional fica
em `tests/micro-contract/pcm_fixture.py`. A validação integrada com áudio
VirtualDJ ao vivo, a calibração de intensidade e o FPS na RTX continuam
pendentes; estes testes provam a cadeia de sinal/modelo, não o visual final.

## Rodada 6 — 22/12/2026, 02h34 BRT — continuidade de fase dos LEDs

**Motivação:** revisão do controle dos LEDs encontrou um caso matemático real:
`fract()` em Rust mantém o sinal de um número negativo. Na entrada de uma
música, num seek ou quando o offset de uma luminária antecede a primeira
batida, a onda cúbica (1 - fase)³ podia ficar acima da intensidade planejada.
Para fase -0,75, o fator anterior era 5,359375 em vez de 0,421875.

**Mudanças:** normalização circular das fases e coordenadas de textura,
incluindo distância mínima entre UVs além da volta (inclusive quando o valor
anterior é negativo). Fora desse caso-limite, as fases positivas mantêm
exatamente os resultados anteriores. Nenhuma alteração de beat, sincronismo,
programas, texturas, geometria, material ou draw calls; só cálculo do chase.
Cinco testes determinísticos cobrem 10.000 amostras de fase positiva,
fases negativas, limite de brilho, passagem pela borda e valores inválidos.

**Arquivos:** `src/light.rs`, `src/led_chase_phase.rs`,
`tests/test_show_models.sh`, `docs/EVOLUCAO.md`.

**Testes e estado:** 51 testes determinísticos Rust (46 anteriores + 5), 13 testes
de contrato de áudio (incluem 5 repetidos) e 18 Node aprovados. Release WebGPU,
check WebGL2 e smoke com BUILDUP em beat 0,05 no Chrome SwiftShader passaram
(HUD frontal monumental, 2 lasers base, 8 acentos, 2 washes, 0 curvas).
Trata-se de um caso de limite confirmado por cálculo e regressão; não atribui
a ele bugs visuais sem reproduzi-los. A nuvem não serve como medição de FPS
nem comprovação visual mantida em GPU pessoal.


**Rastreabilidade das rodadas 5 e 6:** PR #24 candidato
319eea74f87a391fee33c3d53b3866d1a76ea194, mesclado em
2619db8ce475e30404fd4aa23ff56d5a583bf27a às 02h48 BRT. Run 50984284019:
modelos e novo contrato de áudio no CI aprovados, build/deploy em andamento.

## Rodada 7 — 22/12/2026, 02h37 BRT — atmosfera do céu integrada à narrativa musical

**Motivação:** o cenário já tem três auroras em movimento e nebulosas, mas as
auroras permaneciam independentes do clima musical. A produção virtual de
[Lightning in a Bottle](https://chauvetprofessional.com/news/heather-shaw-liberating-vision/)
explorou paisagens imersivas com luzes reativas; a entrevista
[Going Beyond the Stage](https://chauvetprofessional.com/news/going-beyond-the-stage/)
distingue a iluminação ambiente como apoio, sem tomar a frente do palco.
A direção de [Gem and Jam](https://chauvetprofessional.com/news/cody-lisle-makes-gem-and-jam-festival-stage-glow-with-chauvet/)
explora superfícies de brilho difuso e cor. Princípios adaptados ao tema cósmico
do festival original.

**Mudanças:** três auroras já existentes ganham uma modulação lenta de
intensidade e uma mistura discreta com a paleta de acento do show. Breakdown
favorece profundidade azul; buildup ganha corpo gradualmente junto da energia;
drop deixa a dianteira óptica para lasers e fogos; silêncio/falso drop usa
ambiente mais escuro e frio. Sem pulsar o céu inteiro a cada kick. Mantém as
três famílias de cor originais, os mesmos movimentos, texturas, geometria,
materiais e passe. A modulação é incorporada ao loop de atualização
de emissivos que já existia; não adiciona nenhuma atualização de material nem
afeta o restante da cenografia. Cinco testes para limites, contraste dos
capítulos, silêncio, estabilidade e identidade das cores.

**Arquivos:** `src/scenery.rs`, `src/sky_mood.rs`,
`tests/test_show_models.sh`, `docs/EVOLUCAO.md`.

**Testes e estado:** 56 modelos Rust, release WebGPU e check WebGL2 passaram.
Inicialização de palco completo com o lote 7/8 em fixture de fogos/DROP na
nuvem (SwiftShader) passou, mantendo ausência de raios curvos e HUD/frontal
aberto. Intensidade visual da aurora deve ser refinada com a GPU real,
não com screenshots de software.

## Rodada 8 — 22/12/2026, 02h38 BRT — rastros de fumaça residual dos fogos

**Motivação:** o efeito de fogos já tem seis desenhos, rastros e brilhos;
os dois slots reservados de fumaça usavam o mesmo halo radial dos pontos
luminosos. A fumaça não tem por que parecer um círculo regular. Referências
visuais: [Tomorrowland Mainstage 2024 – Fireworks](https://store.tomorrowland.com/en-int/collections/wall-art/products/mainstage-2024-fireworks)
e [galeria EDC 2018](https://www.insomniac.com/photos/2018-05-18-19-20-edc-las-vegas/75470/).
O trabalho trata somente da aparência digital já presente na cena.

**Mudanças:** textura de alpha própria para as duas fumaças residuais de cada
capítulo, com múltiplos lóbulos irregulares, textura procedural suave e
borda completamente transparente. Os primeiros instantes recebem um reflexo
sutil da cor do respectivo estouro e depois retornam ao cinza quente discreto.
Mantém os tiles anteriores de centelha e rastro com os mesmos 64×64 texels e
a mesma função original, sem mudar trama, cores das estrelas ou coreografia.
Atlas passa de 128×64 para 192×64 RGBA8, aumento de 16 KiB no nível base
(com mesma única amostra), sem nova textura/material, malha, partícula,
slot, entidade ou draw call. A textura é gerada só na inicialização.
Três regressões de intervalos UV, transparência/bordas e irregularidade.

**Arquivos:** `src/firework_smoke.rs`, `src/fireworks_render.rs`,
`src/firework_canvas.rs`, `tests/test_show_models.sh`, `docs/EVOLUCAO.md`.

**Testes e estado:** 59 modelos Rust, release WebGPU e check WebGL2 passaram.
O mapa de alpha foi gerado isoladamente e inspecionado lado a lado com o halo
anterior; foi refinado uma segunda vez para uma silhueta nebulosa e não
geométrica. Candidata completa 7/8 carregou no Chrome SwiftShader em fixture
de crisântemos e DROP, HUD frontal aberto, 2 lasers base, 16 acentos,
4 washes, 0 curvas. Sem alegar render visual real na GPU de software.
A aparência da composição em câmera real deve ser revisada na RTX.

## Rodada 9 — 22/12/2026, 02h41 BRT — dois novos programas de símbolos no telão

**Motivação:** Gabriel prefere símbolos e animações variadas, sem uma história
literal imposta ou elementos deslocados. A produção de
[Hardwell Symphonic](https://www.robe.cz/news/robe-gets-symphonic-for-hardwell)
usa composições geométricas com contornos em pixels; o
[Yuma Tent em Coachella](https://chauvetprofessional.com/news/chauvet-professional-helps-steve-lieberman-create-club-atmosphere-at-coachellas-yuma-tent/)
privilegia contraste e padrões legíveis. As artes abaixo são originais e não
reproduzem símbolos, logos ou ativos desses eventos.

**Mudanças:** SIGILO (emblema geométrico monumental central, asas ópticas,
recortes e contornos que respiram com a música) e ALFABETO ORBITAL (cinco
glifos grandes em composição simétrica, animação alternada nos grupos de
kick, médios e agudos/hi-hats) elevam o catálogo de 24 para 26 programas.
Os 24 originais e seus identificadores permanecem; as novas opções entram
nas famílias musicais conforme o caráter do desenho, sem alterar o motor de
troca/transição, duração dos planos, centro do retângulo seguro, LED expandido
ou overlays micro/TikTok. Sem texturas, vídeos, sprites, materiais ou
render passes extras; cada quadro pinta uma das opções no grid existente.
Regressões de simetria, limites de brilho, preenchimento e animação; o
verificador de layout agora dimensiona sua lista pelo número de programas.

**Arquivos:** `src/led_varied.rs`, `src/main.rs`, `tools/qa_led_layout.py`,
`tests/test_show_models.sh`, `docs/EVOLUCAO.md`.

**Testes e estado:** 61 modelos Rust passaram. Ambos os mapas LED 768×240
gerados pelo compositor real foram visualmente inspecionados; o SIGILO foi
redesenhado para um glifo em X com recorte (mais distinto do losango)
e o ALFABETO passou de sete formas parcialmente recortadas para cinco
inteiras. Medição isolada de composição CPU na nuvem: SIGILO 0,228 ms/quadro,
ALFABETO ORBITAL 0,195 ms/quadro, média das famílias 0,218 ms/quadro.
Comparação adicional em duas execuções consecutivas (mesmo ambiente e 50
iterações por programa): 24 programas anteriores, média das famílias 0,218
ms/quadro; 26 programas, 0,224 ms/quadro. Diferença 0,006 ms/quadro na
composição isolada, não é FPS do jogo. Release WebGPU e check WebGL2 passaram.
Qualidade ao vivo e desempenho na RTX ainda precisam de inspeção.

## Rodada 10 — 22/12/2026, 02h42 BRT — atrações com movimento natural

**Motivação:** nos brinquedos, a intensidade musical multiplicava a velocidade
da roda e o avanço do trem (inclusive uma redução grande no silêncio), por
isso a trajetória do trem podia parecer em câmera lenta durante uma pausa.
O [EDC Las Vegas](https://www.insomniac.com/magazine/magic-moments-of-edc-las-vegas/)
apresenta a roda como vista panorâmica e momento de pausa em relação à pista;
o [EDC Orlando](https://www.insomniac.com/magazine/a-beginners-guide-to-edc-orlando-2016/)
apresenta brinquedos como experiências independentes da apresentação musical.

**Mudanças:** a roda segue seu relógio mecânico original em rotação constante;
o carrinho segue a velocidade já calculada pela subida/descida/tração no
trilho virtual, sem mudar de marcha por causa do kick. A energia e o silêncio
continuam comandando as luzes decorativas através dos mesmos dois materiais
compartilhados, com intensidade suave e limitada. Não altera posição, forma,
trilhagem, velocidade básica ou quantidade das atrações, nem adiciona malhas,
luzes, passes ou draws. Três regressões de relógio independente de FPS,
avanço pela velocidade e resposta das luzes.

**Arquivos:** `src/park.rs`, `src/midway_motion.rs`,
`tests/test_show_models.sh`, `docs/EVOLUCAO.md`.

**Testes e estado:** 64 modelos Rust e 18 testes Node aprovados. Os 13 testes
do contrato de áudio (5 repetidos) também passaram com os fixtures PCM.
Release WebGPU e check WebGL2 passaram no conjunto final; smoke do palco
completo em fixture DROP + crisântemos + SIGILO (programa 24) no Chrome
SwiftShader confirmou entrada e HUD: frontal aberto, 2 lasers base, 16
acentos, 4 washes, 0 curvas, sem erro fatal. Isso não é medição RTX nem
visual com música real. O efeito é puramente visual/virtual; inspeção final
na GPU pessoal ainda pendente.

**Rastreabilidade das rodadas 7–10:** candidata de QA acumulada na branch
`feature/continuous-immersive-candidate` (código inicialmente verificado em
3403e5f39adebb916bdccde4ccefa68e69ccce29), sem merge enquanto os lotes
anteriores publicam. Alterações visuais precisam de revisão final; a
composição e os contratos foram testados como descrito.

## Rodada 11 — 22/12/2026, 02h48 BRT — plateia reage a partes vocais

**Motivação:** numa pausa melódica de um show real, a multidão pode levantar
as mãos cantando, mesmo sem kick forte. A cobertura de
[EDC Mexico](https://www.insomniac.com/magazine/48-hours-at-edc-mexico/)
relata momentos coletivos desse tipo e o produtor de trance
[Dennis Sheperd](https://www.insomniac.com/music/track-of-the-day-dennis-sheperd-summer/)
descreve a participação vocal da plateia durante breakdowns.

**Mudanças:** um envelope lento do sinal aproximado de vocal do Bridge
eleva os braços e acrescenta suave balanço nas oito regiões já animadas
durante breakdown/groove, alternando intensidades para não parecer uma
multidão mecânica. Não inventa um drop, salto, fala ou áudio de plateia;
não interpreta letras. Variação inexistente em silêncio, retorno de aba,
falso drop, buildup e impacto (esses momentos preservam a coreografia
anterior). Usa os mesmos oito valores de movimento e mesmas malhas,
sem animação individual, material, geometria, textura, draw ou atualização
por pessoa adicional. Dois testes determinísticos de resposta vocal,
sem fake-drop e sem substituir os movimentos previstos.

**Arquivos:** `src/crowd_motion.rs`, `src/crowd.rs`, `docs/EVOLUCAO.md`.

**Testes e estado:** 66 modelos Rust passaram; release WebGPU desta rodada
compilou. As rodadas 11/12 foram testadas juntas em fixtures de breakdown
com vocal 0 e 0,95 no Chrome SwiftShader; ambas abriram sem travamento/
erro fatal, mas as capturas foram idênticas por limitação do ambiente de
software. A reação vocal é validada pelo modelo, não por uma imagem real.

## Rodada 12 — 22/12/2026, 02h49 BRT — resposta de luz dos celulares

**Motivação:** nas apresentações coletivas, como o momento vocal relatado
no [EDC Mexico](https://www.insomniac.com/magazine/48-hours-at-edc-mexico/),
a plateia é parte do espetáculo. Os celulares virtuais já se movimentam
junto da multidão, mas seu brilho não refletia o novo gesto vocal dos setores.

**Mudanças:** mantém as telas de celular discretas, neutras e legíveis,
ajustando apenas a intensidade dos oito materiais já existentes junto da
resposta lenta de braços do mesmo setor. A luz levantada durante o canto
se distribui progressivamente em vez de um flash global. Ganho adicional
limitado, menor que 0,09 na intensidade de base típica de breakdown,
sem aumentar a quantidade/tamanho de telas ou alterar ritmo do drop.
Fora do trecho vocal é exatamente a fórmula anterior; desligado permanece
apagado. Nenhuma entidade, malha, material, textura, draw ou passe novo.
Regressão de neutralidade, limite e preservação do brilho original.

**Arquivos:** `src/crowd_motion.rs`, `src/crowd.rs`, `docs/EVOLUCAO.md`.

**Testes e estado:** 67 modelos Rust, release WebGPU e check WebGL2
passaram; fixtures vocais abriram sem erro fatal. A fórmula sem vocal foi
comparada exatamente ao ganho anterior e com limites de intensidade.
A apresentação visual ainda precisa de inspeção na RTX.

## Rodada 13 — 22/12/2026, 02h50 BRT — direção cromática contínua

**Motivação:** o show troca paletas por capítulos de 16 ou 32 beats.
Quando o estado musical muda entre esses dois grupos, o índice da paleta
podia saltar instantaneamente mesmo num trecho suave. A direção de
[Nick Whitehouse](https://chauvetprofessional.com/news/nick-whitehouse-contrasting-light/)
valoriza a mudança musical intencional, não tudo ao mesmo tempo; a produção
[Gig on the Beach](https://www.robe.cz/news/gig-on-the-beach) explora as camadas
de luz e cores de acordo com o clima da música.

**Mudanças:** uma única decisão cromática é calculada no diretor e reutilizada
pelos lasers, feixes, LEDs e outras superfícies que já recebem FieldColors.
Mantém as paletas, seus índices e a transição autorada anterior dentro
do mesmo grupo; apenas atravessar entre 16/32 beats passa a dissolver
por um beat. Se o drop é confirmado, permite o corte de cor imediatamente.
Em falso drop, segura a cor e retoma sem salto; ao retornar de aba/seek,
descarta transição antiga. O filtro do DJ continua aplicado em tempo real
depois da edição, sem atraso adicional do knob; a troca manual de preset e
pausa conservam a resposta original. Nenhum material, shader,
malha, draw call ou luz novo; reduz cálculo duplicado das cores base
em três sistemas existentes. Cinco regressões de fronteira de capítulo,
impacto real, falso, seek e preservação da paleta original.

**Arquivos:** `src/light.rs`, `src/color_editor.rs`,
`tests/test_show_models.sh`, `docs/EVOLUCAO.md`.

**Testes e estado:** 72 modelos Rust, release WebGPU e check WebGL2
passaram. A candidata completa das rodadas 7–14 também carregou os seis
fixtures de fogos no Chrome SwiftShader em 640×360; sem erro fatal.
As capturas de software continuam idênticas e não comprovam a aparência
do palco. A transição de cor se mantém validada pelo modelo e por compilação;
calibração real pendente.

## Rodada 14 — 22/12/2026, 02h51 BRT — protocolo de validação visual e desempenho

**Motivação:** a nuvem usa SwiftShader sem RTX; o usuário quer nitidez em
1080p e 60 FPS reais. Não se deve confundir captura de mapa LED, testes
de modelo ou HUD com uma inspeção visual e de FPS no hardware dele.

**Mudanças:** o verificador Chromium isolado agora inclui os dois novos
programas 24/25, captura dos seis estilos de fogos no plano 12 e dois
enquadramentos de plateia em breakdown (vocal baixo/alto). Pode conferir
apenas os fogos (`--mode=sky`), plateia (`--mode=crowd`), LED ou desempenho.
Acrescenta gate opcional `--strict`: exclusivamente WebGPU hardware
NVIDIA em 1920×1080 nativo; mínimo 58 FPS (tolerância de medição para
monitor de 60 Hz), p95 máximo 20 ms, raros quadros >50 ms e perda máxima
de 3% sobre a versão basal comparada. Não habilita redução de resolução
quando usado em modo estrito. Os JSONs de intervalos e capturas ficam
locais para inspeção; o teste não instala nada nem mexe no navegador
principal. Nenhuma alteração ao jogo em produção.

**Arquivo:** `tools/test_led_perf.cjs`.

**Testes e estado:** sintaxe validada em Node e opções de captura
testadas em Chrome SwiftShader 640×360 (seis estilos de fogos
e duas cenas de vocal). Todos carregaram; as imagens capturadas eram
idênticas, portanto não servem de prova visual. O verificador foi
refinado para comparar hashes das capturas: em hardware exige arquivos
distintos, em software marca o resultado inconclusivo. A tentativa
diagnóstica isolada de leitura direta da textura do GPU e um teste
de injeção de pacotes frescos no browser de software também expiraram;
nenhum código de diagnóstico entrou na produção. Execução física
pendente porque o computador pessoal está desligado. O roteiro é para
verificar, não uma alegação antecipada de que as novas versões passaram
na RTX.

## Rodada 15 — 22/12/2026, retomada 12h15 BRT — DJ incentiva o público

**Motivação:** nas interações do [EDC Mexico 2019](https://www.insomniac.com/magazine/the-best-of-edc-mexico-2019/), o DJ não apenas opera o equipamento: incentiva as mãos para cima. O avatar virtual pode reagir sem fingir rastrear mãos reais.

**Mudanças:** gesto da mão livre no fim de antecipação confiável, num impacto confirmado ou em trecho vocal ocasional de breakdown. Cabeça e tronco acompanham sutilmente; mão no jog permanece no equipamento. Fader/filtro têm prioridade, cancelando a amplitude extra; falso drop, pausa, retorno de aba e seek limpam gestos. Preserva o IK de comprimento fixo, malhas, materiais, entidades e draw calls.

**Arquivos:** `src/dj_gesture.rs`, `src/dj_performance.rs`, `src/main.rs`, `tests/test_show_models.sh`.

**Status:** candidata separada, sujeita à inspeção visual na câmera próxima da cabine na RTX, sem publicação automática.

## Rodada 16 — 22/12/2026, retomada 12h16 BRT — medidores de áudio do mixer

**Motivação:** o [manual de saída do mixer DJM](https://downloads.support.alphatheta.com/manuals/dj-mixers/DJM-V5/html/en/000DJM-V5_IM_01_EN_DRI1965-A_en/Audio_output/Audio_output.htm) distingue medição do master e de canais. Os indicadores virtuais devem responder à intensidade, não pulsar artificialmente a cada beat. Nosso Bridge só entrega a análise master, portanto não são medidores calibrados nem telemetria individual dos decks.

**Mudanças:** medidores existentes usam nível e ataque espectral de áudio válido (oito bandas); ausência de kick não inventa pulso, silêncio retorna ao mínimo. Fallback anterior preservado quando o espectro estiver indisponível. Mantém os sete segmentos, a ênfase visual do crossfader e tempos de subida/queda. Nenhuma nova entidade, geometria, material ou draw call.

**Arquivos:** `src/dj_meter.rs`, `src/dj_performance.rs`, `tests/test_show_models.sh`.

**Status:** candidata separada; inspeção na cabine e áudio real ainda necessários.

## Validação persistente da candidata — 22/12/2026, 12h16 BRT

`candidate-check.yml` executa testes e produz os mesmos binários WebGL2/WebGPU da produção, mas somente em branch de QA, sem deploy ao site. Gera artefato com revisão exata para validação na RTX e evita perder código/compilação se a nuvem for reiniciada.

**Verificações locais da candidata 15–16:** 80 testes determinísticos em Rust e 18 testes Node aprovados. Compilação integral dos dois backends ainda não certificada na revisão reconstruída; workflow separado executará este passo. O PR #25 (rodadas 7–14) foi integrado em 3e0b4d26acd2d12cf42739d91f953bcc1a023795 às 12h10 BRT; execução 51091765712 em publicação.

## Rodada 17 — 22/12/2026, 12h45 BRT — reflexo cinematográfico coerente com a câmera

**Motivação:** as câmeras do Freedom Stage de Tomorrowland foram operadas
pela Epic Cinema com foco na imagem semelhante à visão presencial
([RED, relato da equipe](https://www.reddigitalcinema.com/beyond-cinema-stories/tomorrowland-multi-cam-live)).
A documentação de [efeitos ópticos da Unreal Engine](https://dev.epicgames.com/documentation/en-us/unreal-engine/add-post-process-volumes)
também descreve o flare como reflexo de luz que entra na lente. No festival,
a intensidade do reflexo era escolhida pela proximidade do raio à câmera,
independentemente da orientação da lente. Um raio atrás da câmera podia
aparecer como um risco brilhante na frente, inclusive em movimento FPV.

**Mudanças:** a escolha do único reflexo já existente passa a considerar
a incidência frontal. A intensidade original é preservada para luz
diretamente à frente; dissolve suavemente durante a virada de câmera e
não seleciona luz de trás. Não há replay do reflexo enquanto a música
se ressincroniza após aba oculta. Preserva a forma, cor, tamanho, limite
de brilho, seleção por proximidade, efeitos originais do palco, tomadas,
controles manuais e todas as torres. Não altera os raios visíveis, seus
movimentos ou sincronização musical; não adiciona malhas, materiais,
entidades, passes, amostras de textura nem draw calls. Um produto escalar
e uma interpolação polinomial por candidato ativo; rejeita cedo os de trás.

**Arquivos:** `src/light.rs`, `src/camera_flare.rs`,
`tests/test_show_models.sh`, `.github/workflows/candidate-optics.yml`.

**Testes/estado:** 76 testes Rust modelos (4 novos: fonte de trás,
intensidade original frontal, 1000 passos de rotação contínua e prioridade
da luz frontal), 18 Node aprovados. Build WebGL2 e WebGPU isolado em CI
pendente; não há medição RTX nem comprovação visual. Candidata separada
das rodadas 15–16 do [PR #26](https://github.com/GabrielGLF/festival-simulator/pull/26),
sem publicação automática. Na integração preservar as entradas 15–16
antes da 17 e unir os modelos de regressão nas duas branches.

## Rodada 18 — 22/12/2026, 13h15 BRT — aftermovie não perde o drop real

**Motivação:** o [aftermovie oficial de Tomorrowland Brasil 2025](https://press.brasil.tomorrowland.com/the-official-tomorrowland-brasil-2025-aftermovie)
é construído em torno de momentos marcantes do evento. No simulador, uma
previsão falsa podia abrir um clipe sem impacto e bloquear o drop verdadeiro
nos 15,5 segundos seguintes. O recorte também podia terminar precisamente
quando o impacto finalmente chegava. Corrigir a seleção editorial é mais
importante que adicionar mais efeitos ao vídeo.

**Mudanças:** o drop confirmado pelo diretor pode iniciar gravação mesmo
dentro do intervalo entre clipes; previsões, picos e viradas continuam
sujeitos ao intervalo normal. Se o impacto chega no final de um clipe ativo,
marca-o antes da finalização e estende sua cauda musical sem exceder os
14 s já permitidos. Se o gravador estiver finalizando um clipe, mantém
somente o drop fresco por até 750 ms; pausa/silêncio limpa a pendência.
Preserva o máximo de três clipes, ordem cronológica no vídeo exportado,
áudio loopback explícito, captura da aba autorizada e 1080p/30 FPS no
arquivo exportado. Não grava continuamente nem muda o renderizador 3D;
a lógica nova funciona apenas com a ferramenta de captura ativada.

**Arquivos:** `public/aftermovie_moments.mjs`,
`public/aftermovie_ui.mjs`, `tests/aftermovie_moments.test.mjs`,
`tests/test_aftermovie_browser.py`, `.github/workflows/candidate-aftermovie.yml`.

**Testes/estado:** 21 testes Node (3 novos: drop durante cooldown,
cauda limitada e pendência com expiração) e sintaxe JS/Python aprovados.
Teste Chromium local bloqueado por binário ausente e CDN de instalação
HTTP 403. Adicionado cenário de integração em Chromium no CI: falso
buildup, confirmação real em ~11 s e exportação dos dois trechos;
o cenário original também roda. Valida dimensões de vídeo e presença
do áudio sintético com ffprobe. Build isolado WebGL2/WebGPU e teste
browser pendentes. Não alegar captura de VirtualDJ real. Candidata
separada de #26 e #27; preservar as entradas 15–17 na integração.

**Verificação 13h45 BRT:** a primeira execução de CI (51106852168)
aprovou os 72 modelos Rust, os 13 testes de contrato e os 21 Node.
O Chromium realizou os dois cenários de gravação, com um e dois clipes,
e exportou `festival-aftermovie.webm` em ambos. A etapa seguinte falhou
porque o runner não tem o executável ffprobe; os builds foram saltados.
O verificador usa agora a biblioteca PyAV 19.1.0 apenas no ambiente
isolado de CI ([wheels oficiais](https://pypi.org/project/av/19.1.0/)),
decodificando o vídeo, verificando 1920×1080, duração mínima e quadro de
áudio. Playwright fixado em 1.66.1, a versão comprovada. Nenhuma alteração
adicional no simulador. Nova execução pendente.

**Validação concluída 14h45 BRT:** CI 51113478937 aprovado integralmente.
Chromium confirmou os dois cenários, exportou WebM 1920×1080 e PyAV
decodificou áudio e vídeo: cenário normal 98 quadros/3,23 s;
cenário de drop real após previsão falsa 385 quadros/12,85 s.
WebGPU e WebGL2 aprovados. PR #28 integrado em
`1be34667190da30c5749f3fe3e4f18142c9f48c2`, publicação em andamento.

## Rodada 19 — 22/12/2026, 13h45 BRT — validação integrada da cabine e óptica

**Motivação:** uma única sessão na RTX deve testar as melhorias juntas,
não em versões dispersas. Na produção real, o enquadramento do DJ e
a iluminação precisam funcionar em conjunto (referência da equipe
[FD Productions, livestream Tomorrowland](https://fdproductions.be/en/cases/livestreams/tomorrowland-livestreams-2/)).

**Mudanças:** integrei as rodadas 15–17 em uma candidata baseada no PR #26,
com as duas câmeras próximas da cabine, os reflexos ópticos e todas as
regressões. O roteiro `tools/test_led_perf.cjs` ganhou opção `--mode=dj`:
captura vocal baixo/alto no mesmo beat e nas câmeras 3 e 10,
depois dois níveis de análise de áudio simulada aceitos pelo HUD na câmera 3.
Compara hashes como proteção contra capturas congeladas, mas exige
inspeção humana das poses, mãos/CDJ e medidores. O modo completo continua
incluindo comparações nativas 1080p e gate estrito de FPS. O artefato da
candidata inclui o roteiro em `qa/test_led_perf.cjs`, só no pacote isolado.
Não acrescenta campos nem custo ao renderizador em produção.

**Testes/estado:** 84 testes Rust modelos, 18 Node e sintaxe do roteiro
aprovados. Os builds isolados dos PRs #26 e #27 foram aprovados
(51093321322 e 51099947136). Compilação conjunta 51113742222 aprovada;
prova visual e FPS da RTX/VirtualDJ real ainda pendentes. PR #28
inclui a rodada 18 independente (captura de aftermovie); manter as entradas
por ordem após integração, inclusive se ela for publicada primeiro.

**Integração 14h47 BRT:** candidata recomposta sobre a versão que contém
a correção do aftermovie (rodada 18). Nenhuma modificação adicional de
renderização. Reexecutar os testes de ambos os componentes, gerar o
pacote atualizado e validar em uma única sessão RTX antes da publicação
das rodadas 15–17 e 19.

## Rodada 20 — 22/12/2026, 15h15 BRT — movimento dos feixes sem saltos de fase

**Motivação:** no [Global Gathering](https://www.robe.cz/news/robe-goes-global),
os moving heads acompanham o groove durante longos sets, e a direção
musical de [Theis Wermuth](https://chauvetprofessional.com/news/the-musicality-of-light/)
combina movimento, cor e intensidade como partes da música. Na simulação,
a posição angular dos 36 moving heads era derivada por
`beat_total * rate`. Ao alternar estado musical ou preset depois de
muitos beats, a mudança de velocidade também alterava instantaneamente
a fase de todos os feixes. Isso contradizia a intenção de movimento
contínuo de uma mesma luminária.

**Mudanças:** um relógio de fase comum mantém a posição e integra apenas
o avanço real do beat, com a velocidade média entre duas amostras. A fase
permanece limitada a um ciclo e não reconta correções pequenas para trás.
Resync, seek, pausa e amostra inválida não executam o movimento perdido em
um único frame. O padrão inicial e os fixtures fixos são preservados.
Mantém as três famílias/posições das luminárias, cadências por estado,
amplitudes e aberturas, acentos de kick, microtransientes, lasers retos
e torres, efeitos ópticos, câmeras, cores e intensidade. Não suaviza
nem atrasa o pulso musical. Nenhuma entidade, luz, draw, material ou
upload novo; um cálculo escalar por frame, fora do loop das 36 luminárias.

**Arquivos:** `src/light.rs`, `src/beam_sweep_clock.rs`,
`tests/test_show_models.sh`.

**Testes/estado:** 90 modelos Rust (6 novos), 21 Node aprovados. No
fixture isolado de troca de velocidade no beat 12345.31→12345.34,
o deslocamento da fase antiga é ~1,50 rad; o novo ~0,074 rad sem salto.
Não são ângulos físicos da cabeça nem medidas de FPS. Testes incluem
ritmo fixo original, 30/120 amostras por segundo, pause/seek, jitter e
entrada inválida. Build candidato integral em CI e inspeção visual
na RTX ainda pendentes; não publicado. Integrada à mesma candidata
#26 sobre a rodada 18 já publicada em 1be34667190da30c5749f3fe3e4f18142c9f48c2
(CI de produção 51127385980 conferido; oito módulos HTTP 200 e arquivos
do aftermovie idênticos aos testados).
## Rodada 21 — 22/12/2026, 15h45 BRT — recuperação do sinal musical SSE

**Motivação:** a produção [CK Productions em Tomorrowland](https://ckproductions.tv/portfolio/tomorrowland/)
descreve a necessidade de sincronizar controladores de efeitos e luz;
o festival virtual depende do sinal push do Bridge a ~30 Hz para
reagir sem uma espera adicional. A conexão EventSource podia permanecer
aberta sem enviar eventos, ficando indefinidamente relegada ao polling.
Além disso, callbacks de uma conexão já substituída referenciavam a
variável global e poderiam fechar a conexão nova. A especificação
[HTML/EventSource](https://html.spec.whatwg.org/multipage/server-sent-events.html)
define o fechamento explícito e o mecanismo de reconexão.

**Mudanças:** cada conexão identifica seus próprios callbacks; qualquer
frame ou erro tardio de fonte antiga é ignorado. Um watchdog de 1 Hz
fecha conexão que não entrega JSON musical há >=3 s, inclusive durante
handshake travado, e reconecta com backoff de 500 ms até 5 s, voltando
a 500 ms apenas quando chegam dados musicais. Não repete a última
batida ou altera seq até chegar novo frame. A página oculta não dispara
watchdog; ao retornar verifica a fonte, preservando o epoch de resume
e a proteção contra replay do Rust. O polling HTTP existente e o demo
continuam funcionando durante a recuperação. Sem mudança no Bridge
do Windows, WASM, lasers, animações, materiais ou renderização.

**Arquivos:** `index.html`, `tests/bridge_sse_watchdog.test.mjs`,
`.github/workflows/candidate-stream.yml`.

**Testes/estado:** 26 Node (5 novos: fluxo saudável 20 mensagens, stream
travado, callback antigo, backoff até 5 s, aba oculta/retorno) e bootstrap
de visibilidade aprovados. Testes exercitam o script real em VM com
EventSource/relógio controlados; não medem latência real do VirtualDJ.
CI WebGL2/WebGPU e contrato pendentes; branch independente
sobre a rodada 18 publicada. Não publicar antes da aprovação da
compilação e dos testes. Após integração preservar ordem 15–21 no
diário da candidata visual #26.

**Regressão adicional:** `tests/test_bridge_sse_browser.py` usa Chromium
real em CI e servidor HTTP sintético na mesma rota /events. Entrega
duas mensagens, mantém o socket aberto e travado, exige nova conexão
entregando a terceira mensagem; verifica sequência e exatamente duas
conexões. A nuvem local não contém Chromium executável, portanto o
teste fica no CI. Sem conexão ao VirtualDJ ou uso do PC pessoal.

**Verificação 16h15 BRT:** CI 51140161526 aprovou modelos, contrato,
26 testes Node e bootstrap, mas o Chromium não recebeu as duas mensagens
iniciais e os builds foram pulados. A fixture agora serve o HTML de teste
por um servidor HTTP real sem interceptação Playwright, mantendo duas
origens localhost, exatamente a rota /events, e registra erros/requisições
e estado inicial em caso de falha. O runtime não foi alterado nesta
correção de teste. Ainda não publicar; nova execução pendente.

**Verificação 16h24 BRT:** CI 51146291007 passou integralmente: 26 Node,
modelos Rust e contrato, visibilidade e Chromium com HTTP real (2 conexões,
3 frames ordenados; recuperação do socket sem encerrar pelo servidor).
Builds WebGL2/WebGPU aprovados. PR #29 integrado a main em
f2478c175a30b47bb9dafb1361d76204d9d82621, publicação Pages em andamento.
Candidata visual #26 recomposta com o mesmo índice HTML, sem alterar
a implementação visual das rodadas 15–17,19–20. A inspeção visual e FPS
na RTX continua obrigatória para publicar a candidata visual.

**Rodada 21 publicada 16h35 BRT:** revisão f2478c175a30b47bb9dafb1361d76204d9d82621,
CI 51148363482 aprovado. HTML público e bloco SSE idêntico à candidata,
oito módulos HTTP 200. Candidata integrada #26 8a23e8ce, CI 51148502027
aprovado; teste visual RTX ainda pendente.

## Rodada 22 — 22/12/2026, 16h45 BRT — cabeças móveis fisicamente coerentes

**Motivação:** exemplos de produção como [Amsterdam Music Festival](https://www.robe.cz/news/amsterdam-music-festival-energises-with-robe)
e [Transmission Elysium](https://www.robe.cz/news/robe-transmitted-to-the-netherlands)
usam conjuntos de moving heads em posições distintas, com feixes que
partem da direção dos aparelhos reais. Auditoria do nosso palco
encontrou três grupos (16 + 8 + 12 = 36 aparelhos), mas a sincronização
da rotação das cabeças visíveis usava um array fixo de apenas 26 posições.
Dez aparelhos do último grupo ficavam imóveis mesmo quando seus feixes
se moviam, especialmente perceptível nas câmeras próximas do público.

**Mudanças:** inventário único de 36 slots, compartilhado entre criação
das três fileiras e sincronismo visual. Cada cabeça segue exclusivamente
a rotação de seu próprio pivô, inclusive IDs 26–35. Slot ausente
mantém a orientação anterior em vez de forçar identidade. Sem entidades,
luzes, feixes, materiais, drawcalls ou shaders novos; mesmo itinerário
de música/câmeras e nenhuma mudança em brilho, laser, conteúdo LED ou
fogo. Dez transformações de cabeças anteriormente estáticas podem passar
a atualizar, portanto avaliar custo e aparência na RTX, não inferir FPS.

**Arquivos:** `src/main.rs`, `src/fixture_slots.rs`, `tests/test_show_models.sh`.
**Estado:** candidata agregada a #26; 3 regressões novas de inventário,
ordem arbitrária e IDs fora da faixa. CI completo e verificação de
geometria/câmeras na RTX pendentes; não publicada.

**Verificação local:** 93 modelos Rust aprovados (90 anteriores + 3),
26 testes Node e bootstrap da visibilidade aprovados. O teste estático
também conferiu que a criação usa as três constantes e a função de
sincronismo usa os slots; não é captura do feixe real. A candidata
continua usando o CI de ambos os renderizadores.

**Rodada 22:** CI 51152798193 aprovado em 84712b1f, ambos os builds,
testes e navegador SSE. Artefato 17588271055. Inspeção dos 36 aparelhos
e desempenho na RTX pendentes.

## Rodada 23 — 22/12/2026, 17h15 BRT — dois novos emblemas no telão

**Motivação:** Gabriel prefere uma biblioteca de temas e símbolos
musicais, em vez de uma narrativa fixa com anéis. [Vision Impossible](https://vision-impossible.nl/vjing-live-operating/)
(EDC e Transmission) cria conteúdos para diferentes estilos, e
[Disclosure / NOVAK](https://www.novak.uk/our-work/disclosure) demonstra
o valor de uma silhueta que se reconhece de longe. Como adaptação
original (sem copiar o logo dos artistas), dois temas visuais novos:

- **Máscara Astral:** máscara geométrica facetada e centralizada, olhos
  que respondem ao kick, detalhes das faces ligados a médios e barras
  laterais aos agudos/hi-hats.
- **Fênix:** pássaro de cobre e âmbar, asas que se abrem com a batida,
  penas articuladas em camadas e bordas que acendem nos agudos.

Os dois ficam dentro do mesmo retângulo útil do LED, preservando
a simetria horizontal e a orientação vertical correta. Não substituem
nem renomeiam os 26 programas anteriores. Máscara em passagens de
respiro, groove, buildup e drop; fênix em buildup, high e drop.
Dissolve, paletas globais, luzes, lasers retos, DJ e TikTok preservados.
Usam a matriz existente de 128×40, mesmo material e textura, sem novo
mesh, entidade, draw ou upload por quadro. O custo de composição pode
variar, portanto a RTX continua sendo o gate de publicação.

**Arquivos:** `src/led_varied.rs`, `src/main.rs`,
`tools/test_led_entrypoint.py`, `tools/test_led_perf.cjs`.
**Validação:** 95 modelos Rust aprovados (2 novos testes cobrindo ambos
os símbolos em três tamanhos, quatro instantes, simetria, limites,
centro visual e resposta de áudio a beat fixo). 26 Node aprovados.
O extrator do pintor real produziu as 28 imagens: os 26 programas
anteriores são byte a byte iguais no fixture, os novos foram inspecionados
e revisados para corrigir a orientação vertical e reforçar as silhuetas.
Composição de CPU isolada ~0,264 e ~0,281 ms/quadro nos novos temas;
o conjunto ~0,259 ms/quadro versus ~0,219 ms na rodada anterior em
execuções consecutivas (variação de máquina, não FPS de render).
Não é teste de GPU ou VirtualDJ. Incluídos os IDs 26 e 27 nos roteiros
de inspeção de navegador e RTX. Candidata #26; CI e inspeção real pendentes.
## Rodada 24 — 22/12/2026, 17h45 BRT — polling musical não fica travado

**Motivação:** quando o streaming push falha, o fallback /music mantém
a sincronização enquanto o SSE se recupera. O código antigo
[`ehttp 0.5`](https://docs.rs/crate/ehttp/0.5.0) guardava um booleano
inflight até retorno da chamada; uma resposta HTTP que jamais terminava
impedia tentativas novas. O usuário ficava sem áudio reativo nesse caminho.
O [Fetch Standard](https://fetch.spec.whatwg.org/) prevê cancelamento
explícito do request por sinal de abort.

**Mudanças:** navegador passa a realizar o polling solicitado pelo Rust
por um único fetch abortável, com deadline de 750 ms inclusive para
corpo incompleto. O slot é liberado ao expirar, e callbacks antigos
nunca escrevem no slot novo. Apenas o último resultado, com idade
<180 ms desde recebimento, pode ser consumido uma vez. SSE novo cancela
o fallback; troca para aba oculta também cancela e limpa o resultado.
O contador de SSE não é alterado por polling, portanto o Rust continua
distinguindo push e fallback. O intervalo e critérios originais do Rust
(40 ms enquanto conectado, 1 s sem Bridge; fallback após 1 s sem SSE,
demo após 2,5 s) e o caminho nativo anterior são mantidos. Sem mudança
em Bridge Windows, detectores musicais, materiais, entidades, resolução,
drawcalls nem processamento visual; a leitura do inbox web agora usa
o import JS em vez de mutex. Nenhum pedido HTTP novo quando o SSE está
estável além do comportamento inicial já existente.

**Arquivos:** `index.html`, `src/music.rs`,
`tests/bridge_http_fallback.test.mjs`, `tools/test_visibility_bootstrap.mjs`,
`tests/test_bridge_http_browser.py`, `.github/workflows/candidate-poll.yml`.
**Testes:** 31 Node (5 novos: deadline, corpo incompleto, callbacks
atrasados, prioridade SSE, visibilidade, erro HTTP); regressão da
visibilidade aprovada (mock corrigido para aceitar múltiplos listeners,
como o DOM real). Sintaxe Python aprovada. Teste Chrome de servidor
sintético real e ambos builds aguardam CI. Sem teste de VirtualDJ real.
Não publicar antes de confirmar CI completo, preservar main e recompor
a candidata visual após publicação.

**Verificação 18h03 BRT:** CI 51165583125 passou todos os testes,
Chromium real confirmou recuperação de resposta HTTP incompleta e
prioridade SSE, além de ambos builds. PR #30 integrado ao main em
1fb9027c179b1277878e2f6240fccad205eef974; publicação em andamento.
Candidata visual #26 recomposta com os arquivos exatos do fallback,
incluindo CI para ambas as regressões de transporte. Rodada 23
já compilada em 3a3d65c8 (CI 51159302232), ainda requer RTX.

**Rodada 24 publicada 18h12 BRT:** revisão 1fb9027c179b1277878e2f6240fccad205eef974,
CI de produção 51169219635 aprovado. Oito módulos HTTP 200;
bloco HTTP/SSE idêntico e imports do polling nos dois renderizadores.
Candidata integrada 93df5d5d (CI 51169351241) também aprovada.

## Rodada 25 — 22/12/2026, 18h15 BRT — direção VJ com troca de temas musical

**Motivação:** em software VJ profissional como [Resolume Beat Snap](https://resolume.com/support/en/7/clips),
o início de um clipe pode esperar uma batida, sem atrasar os efeitos
animados dentro dele. A equipe [Vision Impossible, EDC Quantum Valley](https://vision-impossible.nl/project/edc-las-vegas-2025/)
combina conteúdo customizado com operação ao vivo. Na nossa implementação,
a classificação da música podia mudar entre GROOVE e HIGH_ENERGY a cada
amostra e recomeçar os dissolves antes de terminar; pequenas correções
de fase também podiam alternar entre os slots adjacentes.

**Mudanças:** um seletor leve separa troca de tema de animação musical.
Ao pedir mudança ordinária de família, a nova precisa permanecer
estável até a primeira batida inteira após pelo menos meio beat
(espera entre 0,5 e 1,5 beats, não aplicada ao kick/LED/laser).
Oscilações curtas mantêm o tema atual em movimento. As trocas programadas
de slots de 8/16 beats continuam imediatas; pequenas correções de fase
para trás não reexibem o slot anterior. Drop confirmado entra na primeira
atualização, sem dissolve ao mudar para família Drop; hold cancela
pendência. Pausa, seek, retomada, silêncio e sobreposição TikTok continuam
com ressincronização limpa. Mantém os 28 temas, conteúdo, dimensões
e cadência dos efeitos por frequência e microtransientes. Não cria
entidade, textura, drawcall, material ou repaint adicional; decide
apenas o tema pintado. Não alterar a intensidade do drop ou silenciar
o show para mascarar o problema.

**Arquivos:** `src/screen_cue_gate.rs`, `src/main.rs`,
`tests/test_show_models.sh`, `tools/qa_led_layout.py`,
`.github/workflows/candidate-check.yml`.
**Testes:** 101 modelos Rust (6 novos), 31 Node e bootstrap visibilidade
aprovados. Exercício do pintor extraído do código real: estados alternando
a cada 0,1 beat não reiniciam o tema, mas pixels continuam animados; mudança
estável no beat inteiro, drop sem dissolve, hold e resume corretos.
Comparação de 28 PPM fixos: byte a byte idênticos à revisão anterior.
Composição CPU média isolada ~0,237–0,249 ms contra ~0,229 ms em execução
separada (não GPU/FPS, variação de carga); teste do pintor agora no CI.
Candidata #26, ambos builds e RTX/VirtualDJ pendentes; não publicada.

**Rodada 25:** CI 51171855100 aprovado em 28f7560e, pintor real
confirmou estabilidade, animação, troca musical e corte de drop;
ambos os builds aprovados. CPU isolada no runner ~0,216 ms/quadro.
Candidata ainda não publicada; teste RTX pendente.

## Rodada 26 — 22/12/2026, 18h45 BRT — feixes com três camadas espectrais

**Motivação:** [Transmission Elysium](https://www.robe.cz/news/robe-transmitted-to-the-netherlands)
coloca luz em torres e estruturas elevadas para criar camadas e
contraste espacial. [Gryffin / Julien Reux](https://chauvetprofessional.com/news/seamless-looks-for-gryffin-by-julien-reux-with-chauvet-professional-and-4wall/)
explora camadas por tipo de luminária para acompanhar a música.
Na nossa versão, o mesmo campo cromático alimentava as 36 cabeças
móveis. Lasers e LED reagiam aos microtransientes, mas as volumétricas
e suas lentes não diferenciavam os ataques rápidos por frequência.

**Mudanças:** acentos de áudio reais (micro_hits) agora repercutem em
três grupos físicos existentes: graves âmbar na truss que aponta para
a plateia; médios violeta na truss interna; agudos/hi-hats azul-gelo
na fileira de chão voltada ao céu. Acento aplicado depois da suavização
de base, sem deixar a cauda do suavizador atrasar as notas seguintes.
Amostra recente ganha por grupo; nenhum ataque significa saída
exatamente anterior. A camada altera cromaticidade do feixe, lente
e gobo/reflexo juntos, com blend máximo 0,53, pico linear preservado
e alpha inalterado; não altera ganho, geometria, visibilidade ou gate.
A cromaticidade ainda pode variar a luminância percebida: revisar
exposição do palco/plateia na RTX. Blackout, espera pré-drop,
impacto forte, assinaturas de laser e fogos preservam o look anterior.
Não acrescenta luz, entidade, drawcall, material, textura nem passe;
há pequenas alterações nas atualizações de materiais existentes.
Novo teste isolado de inspeção `--mode=beam` (incluído em all) com
pacotes sintéticos de 43 ms, três frequências e estado sem acentos.
Não é um modo novo no festival nem teste de áudio real.

**Arquivos:** `src/beam_spectral.rs`, `src/light.rs`,
`src/fixture_slots.rs`, `tests/test_show_models.sh`,
`tools/test_led_perf.cjs`.
**Testes locais:** 105 modelos Rust (4 novos mais mapeamento completo
das 36 cabeças no teste de inventário), 31 Node, visibilidade e
sintaxe do roteiro aprovados. Testes cobrem cor por grupo, pico/alpha,
resultados escuros sem luz inventada, ataques recentes e ausência de
cauda. Não há medida RTX/FPS; ambos builds e inspeção visual pendentes.
Candidata integrada #26, não publicada.


### Validação integrada das rodadas 15–17, 19–20, 22–23, 25–26 — 22/12, 19h32 BRT

PR #26 incorporada em main, commit `e6ea6e837470f27cda4a32385a39cef8c43e7433`;
árvore idêntica à candidata `9f6bc074d4a1c9563c6958945eb68e8a6408f3b1`.
CI 51178026092 aprovado (105 modelos Rust, 31 Node, 13 contratos,
Chromium, CPU do pintor, WebGL2 e WebGPU). Artefato 17598256985 conferido
pelo SHA256. RTX 5060 real, Chrome 159 WebGPU NVIDIA Blackwell, sem fallback,
1920x1080, em sessão isolada com áudio sintético e sem VirtualDJ real.

28 capturas distintas (10 programas do telão, 6 fogos, 2 público,
4 feixes e 6 DJ). Inspeção: máscara e fênix centralizadas, fogos
enquadrados, gesto DJ de braço confirmado em duas câmeras; medidor
sutil nessa distância, plateia ainda escura em breakdown. Sem erro de runtime.
Execução 20 s: aérea 58,40 FPS, FPV 60,00 FPS. Repetição all:
aérea 57,65 FPS, abaixo do limiar de 58; por isso não liberada naquele ponto.
A/B 30 s: estoque aérea 55,23 FPS (p95 33,3 ms, 1 intervalo >50 ms),
candidata aérea 59,67 (16,8 ms, 0), FPV incluindo transições 53,80
(33,3 ms, 0). Controle publicado separado: aérea 59,73 e FPV 59,50.
Repetição final imediatamente após controle, strict por 30 s:
**59,999 FPS aérea e 59,999 FPS FPV/transições; p95 16,8 ms e zero
intervalos >50 ms em ambas**. Comparação indica variação entre
sessões, não garantia universal de 60 FPS, especialmente com VirtualDJ
real. Pipeline, resolução e palco preservados. Aprovada após repetição;
deploy GitHub Pages 51187254229 iniciado.

## Rodada 27 — 22/12/2026, 19h15 BRT — aftermovie sem imagens congeladas

**Motivação:** [Aftermovie oficial EDC 2024](https://www.insomniac.com/video/edc-las-vegas-2024-aftermovie/):
o destaque deve preservar o momento de verdade, não a tela parada.
No simulador o HUD transmite cerca de 20 amostras/s, mas o extrator de
momentos podia continuar usando energia e contagem antigas por tempo
indefinido caso o render travasse. [MDN MediaRecorder](https://developer.mozilla.org/en-US/docs/Web/API/MediaRecorder/dataavailable_event)
documenta que os intervalos e callbacks de captura podem sofrer atrasos.

**Mudanças:** verifica monotonicamente a idade do HUD e do próprio
intervalo de captura, com tolerância de 1,25 s para picos breves.
Descarta somente o trecho ativo contaminado por congelamento,
mantendo os trechos anteriores e a sessão de captura. Limpa a pendência
de drop e reestabelece baseline no primeiro HUD da retomada, sem
reexibir um drop histórico; a confirmação seguinte pode gravar
normalmente. Encerramento manual também verifica a atualidade.
Mantém seleção de três melhores momentos, exportação 1080p, áudio
opt-in, cooldown e comportamento com silêncio. Nenhum recurso
adicional de renderização; apenas uma marca temporal do HUD e
verificação no timer já existente enquanto Aftermovie está ativo.

**Arquivos:** `index.html`, `public/aftermovie_moments.mjs`,
`public/aftermovie_ui.mjs`, `tests/aftermovie_moments.test.mjs`,
`tests/test_aftermovie_browser.py`, `.github/workflows/candidate-aftermovie-fresh.yml`.
**Testes locais:** 32 Node, bootstrap de visibilidade e sintaxe Python
aprovados. Novo cenário Chromium congela HUD durante trecho com
mais de 2 s, verifica descarte, não replay do drop durante retomada
e captura do próximo drop confirmado; saída 1080p com áudio sintético
será decodificada junto aos cenários anterior normal e drop tardio.
Ambos builds e Chromium pendentes; sem teste de RTX/VirtualDJ real.
Candidata isolada, não publicada.


**CI da candidata isolada:** 51183976000 aprovado, incluindo Chromium real
com HUD congelado e retomado, drop tardio e captura normal, exportação
decodificável em 1920x1080 com áudio sintético; ambos builds aprovados.
PR #31, revisão `3d6f5c767b8637a154d9c9a744dccd6fe7c8308a`.
Reintegrada à main visual validada na RTX, sem mudança em Rust,
com rerun de todos os testes e ambos builds.

## Rodada 28 — 22/12/2026, 19h45 BRT — leitura da plateia nas câmeras

**Motivação:** nas capturas reais da RTX da rodada 26, a plateia ainda
fica quase preta em breakdown, apesar de melhorias anteriores na
wash. O multiplicador linear de cor dos vértices (1,35) aplicado a
uma textura sRGB escura e ao tint sRGB deixa o produto final muito
baixo. Referências de cobertura de público e câmera:
[Rocking The Daisies](https://www.robe.cz/news/robe-rocks-the-daisies-in-sa)
e [Goldrush](https://chauvetprofessional.com/news/luis-torres-reflects-wide-range-of-artists-at-goldrush-with-chauvet-professional/).

**Mudanças:** exposição pré-calculada dos mesmos cartões da multidão
varia com a distância do palco (2,82x primeira fila, 2,46x fundos,
2,10–1,96x silhuetas em primeiro plano). A exposição linear agora faz
parte dos vértices existentes, mantendo os mesmos personagens,
colunas de textura, máscaras, materiais, contagens, mãos e celulares.
Reduz apenas o piso de Quiet e Hold para preservar contraste no
silêncio e falso drop; em breakdown e frases ativas o público
deve ganhar presença sem disputar a tela com o palco. Sem luz,
drawcall, shader, atualização por quadro ou geometria adicional.
Não altera o palco nem a direção musical.

**Arquivos:** `src/crowd.rs`, `src/crowd_lighting.rs`,
`tools/test_led_perf.cjs`, `.github/workflows/candidate-crowd-readability.yml`.
**Testes locais:** 106 modelos Rust (novo modelo de ganho linear
limitado, ordenação da profundidade e relação quiet/breakdown),
32 Node, bootstrap e sintaxe QA. Novo cenário `--mode=crowd-contrast`
permite comparação A/B das câmeras aérea e pista lateral com
breakdown e drop fixos. Testes de cor são estimativas matemáticas,
não prova de luminância real. Candidata aguardando builds e
comparação de imagens/performance na RTX, não publicada.

**CI inicial:** 51189984651 aprovado, artefato 17603022828; aguarda comparação real RTX.

## Rodada 29 — 22/12/2026, 20h15 BRT — publicação sem quebrar HTML em cache

**Motivação:** ao verificar a publicação 27, confirmei HTTP 404 nos
quatro módulos da revisão 26 imediatamente após nova publicação.
O GitHub Pages serve HTML e arquivos estáticos com cache; um visitante
com HTML anterior ainda pode solicitar suas URLs por revisão e ficar
sem os WASM. Referências: [HTTP caching (MDN)](https://developer.mozilla.org/en-US/docs/Web/HTTP/Guides/Caching)
e [limites do GitHub Pages](https://docs.github.com/en/pages/getting-started-with-github-pages/github-pages-limits).

**Mudanças:** a publicação preserva os recursos completos de **uma**
revisão anterior já publicada com sucesso, a partir do artefato
`github-pages` do próprio Actions, sem requisições no site público,
sem recriar os WASM antigos e sem mudar o HTML atual. Verifica SHA,
referências do index antigo, 13 módulos/recursos obrigatórios,
magic WASM, arquivos regulares, ausência de duplicatas e limites de
64 MiB/arquivo, 160 MiB/revisão. Copia apenas ativos de nome seguro
da revisão exata; não extrai caminhos arbitrários, não retém gerações
mais antigas e não deixa revisão parcial. Se artefato expirou ou
estiver incompleto, publica somente a versão nova com aviso no CI.
Não cria outro modo, não altera renderização, resolução, câmera,
FPS, Bridge ou show, e não exige reload de uma sessão em execução.

**Arquivos:** `tools/retain_pages_revision.py`,
`tests/test_retain_pages_revision.py`, `.github/workflows/deploy.yml`,
`.github/workflows/candidate-pages-retention.yml`.
**Testes locais:** três testes Python (incluindo múltiplos casos de
erro, trajetória de arquivo, duplicata, symlink e WASM inválido),
32 Node; artefato real 17602078412, SHA256 conferido, 13 ativos
preservados integralmente (86.043.760 bytes). Tamanho combinado
estimado ~172 MB, bem abaixo do limite de 1 GB. CI isolado inclui
download e retenção real com token de leitura, mais os dois builds
e testes de regressão. Ainda não publicada.


**Publicada:** deploy 51198636227 confirmado. 13 recursos de cada revisão responderam HTTP 200, quatro módulos 3D byte a byte iguais.

## Rodada 30 — 22/12/2026, 20h45 BRT — recuperação do WebGPU após falha temporária

**Motivação:** em testes anteriores a RTX manteve 60 FPS com WebGPU e
o caminho WebGL2 não produziu uma medição válida. O fallback de
emergência deixava a chave de sessão `festivalWebgpuFailed=1`
indefinidamente, inclusive depois de F5 ou atualização do festival.
A rejeição assíncrona de `init()` também virava rejeição sem tratamento,
e a verificação HEAD do módulo tinha espera ilimitada. Recuperar o
renderer rápido é importante para não confundir uma falha de inicialização
com uma regressão do show. Referências: [sessionStorage](https://developer.mozilla.org/en-US/docs/Web/API/Window/sessionStorage) e [AbortController](https://developer.mozilla.org/en-US/docs/Web/API/AbortController) (MDN).

**Mudanças:** fallback automático continua uma única vez e preserva
canvas/URL, mas a preferência por WebGL2 tem validade de 120 segundos
e corresponde à revisão exata do módulo; na próxima navegação depois
do prazo, ou ao carregar outra revisão, a sonda volta a tentar WebGPU.
Não há recarga periódica nem troca automática de volta durante o set.
Suporta armazenamento de sessão bloqueado com marcador transitório de
navegação, removido após consumo, evitando loop infinito. Falhas
simultâneas não pedem múltiplos reloads. Rejeição assíncrona anterior ao
primeiro HUD aciona a recuperação ou mostra erro claro em modo forçado.
HEAD abortável em 2,5 s para escapar de download travado; não registra
falha de GPU nesse caso. Backend forçado para QA permanece forçado.

**Arquivos:** `index.html`, `tests/backend_recovery.test.mjs`,
`tests/test_backend_recovery_browser.py`,
`.github/workflows/candidate-gpu-recovery.yml`.
**Testes locais:** 35 Node (3 novos: TTL, revisão, valores inválidos,
armazenamento bloqueado), bootstrap visibilidade e sintaxe Python
aprovados. Cenário Chromium com módulos sintéticos verifica falha
assíncrona, recuperação, TTL, troca de revisão, storage bloqueado, HEAD
travado e modo forçado. Não altera códigos Rust, materiais, show,
drawcalls, AA, resolução ou custo por frame. Não testado com falha
real de GPU/VirtualDJ. Candidata isolada aguardando CI.

**CI:** 51201104781 aprovado, incluindo Chromium real de navegação com módulos sintéticos e ambos builds. PR #34 incorporada à main (4be35871), publicação em andamento.

## Rodada 31 — 22/12/2026, 21h16 BRT — ajuste fino de exposição e silhuetas da plateia

**Motivação:** teste A/B da rodada 28 na RTX 5060 real mostrou
melhora grande de leitura, mas o drop ficou uniforme demais e
expôs faixas pretas horizontais nos cartões de público. Na câmera
lateral a placa horizontal de preenchimento tinha 92% da largura
nominal do personagem, embora o raio da cabeça fosse ~10%.
Referência de luz para enquadramento da multidão:
[Goldrush (CHAUVET)](https://chauvetprofessional.com/news/luis-torres-reflects-wide-range-of-artists-at-goldrush-with-chauvet-professional/)
e [Rocking The Daisies (Robe)](https://www.robe.cz/news/robe-rocks-the-daisies-in-sa).

**Evidência A/B da rodada 28, não publicada:** candidata exata
fd4787cd, RTX 5060 Blackwell nativa 1920x1080, Chrome isolado,
WebGPU não fallback. Oito imagens comparáveis em cenas sintéticas
fixas. Recortes de público (luma JPEG 0.299R+0.587G+0.114B, escala
0–255, não luminância física): cam5 breakdown média 0,59→1,49,
drop 3,68→17,23; cam7 breakdown 0,38→3,88, drop 11,71→36,45.
O excesso no drop foi visível nas imagens: cartões artificiais
claros e faixas horizontais. A candidata não foi publicada.

**Mudanças:** mantém o ganho de vértices de breakdown e a proteção
do silêncio da rodada 28, mas suaviza a luz de High/Drop, reduzindo
saturação e pico do tint e mantendo o primeiro plano mais escuro.
Encurta a terceira placa horizontal existente para caber dentro da
cabeça e eleva de 0,86 a 0,915 da altura; largura e profundidade
derivam do raio exato de cada uma das oito silhuetas e da relação
0,60 entre os dois cartões verticais. A hipótese é eliminar faixas
que extrapolam a cabeça sem perder a cobertura no ângulo aéreo;
confirmar visualmente. Zero novas entidades, materiais, vértices,
triângulos, drawcalls, shaders, texturas ou atualizações por frame.
Menor área da placa horizontal potencialmente reduz overdraw,
mas não atribuir FPS antes de medir.

**Arquivos:** `src/crowd.rs`, `src/crowd_lighting.rs`.
**Testes locais:** 108 modelos Rust (dois novos: placa cabe dentro
da cabeça, contraste e limite de exposição do drop), 35 Node,
visibilidade, retenção Python e sintaxe QA aprovados.
Candidata atualizada em PR #32; repetir as oito capturas e benchmark
na RTX antes de publicar as rodadas 28 e 31 juntas.

### Validação final integrada das rodadas 28 e 31 — 22/12, 21h39 BRT

PR #32 publicada em `6f02de679257e66ac8fb2ec7afe25c324d5d3b05`,
deploy 51208817198 confirmado, HTML e oito ativos da revisão nova
HTTP 200, quatro gráficos da revisão anterior também disponíveis.
CI 51206520071 aprovou 108 modelos, 35 Node, pintor e ambos builds.
Artefato 17610552829 conferido SHA256, fonte exata 1fd9d0ab.
Quatro capturas finais RTX 5060, Blackwell WebGPU 1080p nativo,
comparadas às oito anteriores. As faixas horizontais largas
desapareceram visualmente e o drop deixou de parecer uma superfície
uniforme. ROI JPEG média final cam5 breakdown 1,66/drop 11,86,
cam7 breakdown 4,29/drop 27,61 (escala 0–255, não luma física).
Em teste de 30 s, candidata aérea 59,77 FPS e FPV 59,87 FPS;
repetição 20 s 58,55/59,85 FPS. p95 16,8 ms e zero intervalos >50 ms
em ambas as execuções. Controle 30 s teve pausa anormal (43,83 FPS),
não atribuir ganho causal. Testes de áudio sintético, não VirtualDJ
real. Rodadas 29 e 30 também publicadas, retenção confirmada por
26/16 recursos HTTP 200 e quatro módulos 3D idênticos byte a byte
nas alterações de infraestrutura. 31 rodadas publicadas.

## Rodada 32 — 22/12/2026, 21h45 BRT — direção de câmera com memória editorial

**Motivação:** em shows reais, o enquadramento alterna sensação de
escala, público e intérprete, não apenas câmeras escolhidas ao acaso.
[UNITE with Tomorrowland e Sónar](https://www.disguise.one/en/insights/case-studies/sonar-and-tomorrowland)
combina sinais ao vivo de câmeras e DJs; [Jonathan Healey, Ross Video](https://www.rossvideo.com/blog/prepared-for-the-unexpected-jonathan-healeys-approach-to-live-video/)
descreve a direção musical por detalhes, timing e composição.
O nosso seletor anteriormente evitava só as últimas duas posições,
mas podia repetir a mesma família de enquadramento muitas vezes.

**Mudanças:** histórico compacto de quatro cortes efetivos,
penalizando repetição de posição, família (frontal, aérea, lateral,
público, DJ, drone, hero, FPV) e mesmo lado. Desempate aleatório
mantido; a escolha nunca sai do pool musical original. Holds não
contam como cortes novos. Nenhuma mudança nos planos/posições,
nas durações, na grua, no FPV protegido, no drop confirmado, nos
fogos, no manual nem na trajetória da câmera. Um corte de drone
agendado para a próxima barra agora expira se a apresentação
acabar ou se a barra passar (tolerância 0,75 beat), se houver seek,
pausa, retorno de aba, hold, antecipação/drop, impacto ou manual.
Não tenta exibir o drone depois que seu momento passou. Se o pool
só tem um plano, preserva a intenção original. Sem alocação por
quadro, nova câmera, shader, draw calls ou geometria; só seleção
editorial nos cortes e guarda do cue pendente.

**Arquivos:** `src/camera_editor.rs`, `src/light.rs`,
`tests/test_show_models.sh`, `tools/test_led_perf.cjs`,
`.github/workflows/candidate-camera-editor.yml`.
**Testes locais:** 113 modelos Rust (5 novos), 35 Node, bootstrap
visibilidade, retenção Python e sintaxe QA. Novo teste isolado
`--mode=director`: 67 s de groove/high/breakdown/drop sintéticos,
registra timeline e captura enquadramentos reais sem forçar câmera.
Aguarda builds; comparar câmera e FPS na RTX antes de publicar.

### Evidência parcial RTX da rodada 32 — 22/12, 22h10 BRT

CI 51211588622 aprovado; artefato 17612846961 de hash conferido.
Comparação das sequências reais de renderização, 67 s de áudio
sintético, RTX 5060 WebGPU Blackwell 1080p nativo. Estoque:
9 entradas de câmera, 6 ângulos distintos; candidata:
9 entradas, **8 ângulos distintos**, incluindo hero, cabine,
órbita, multidão e pista de celulares. Drop abre frontalmente.
Capturas distintas e inspecionadas, nenhum erro do renderer.
A sessão de benchmark de FPS perdeu conexão com o PC antes de
gerar medidas. Portanto, não publicada; não há afirmação de FPS.

## Rodada 33 — 22/12/2026, 22h15 BRT — movimento de câmera contínuo entre decks

**Motivação:** o ângulo não deve avançar ou retroceder a trajetória
inteira quando uma música muda de posição ou o Bridge encaixa a
fase do beat. O relógio anterior calculava a idade de cada câmera
diretamente pela diferença do contador absoluto. Um seek para
frente podia expirar instantaneamente um hold manual; para trás
podia travar a direção até retornar ao antigo contador.
Referências: [produção de música ao vivo da Ross](https://www.rossvideo.com/industries/live-events-staging/)
e [câmeras a cabo para eventos](https://www.rossvideo.com/company/media/news-releases/ross-video-acquires-eagleeye-from-sec-swiss-expands-cable-camera-portfolio/)
inspiram movimento planejado/contínuo.

**Mudanças:** relógio visual pequeno, monotônico, acumula beats
efetivamente transcorridos durante reprodução. Ressincronização,
seek maior, pausa e correção PLL para trás não atravessam a
trajetória de uma vez. Limite meio beat por frame em correção
moderada. Idade de plano, duração manual, cooldown FPV automático
e preferência temporária por cabine usam esse relógio; barras,
frases, previsão e confirmação musical continuam no clock original.
Inicialização e poses QA de beat fixo preservadas. Reancoragem
descarta corte pendente e previsão de grua; a próxima amostra
regular volta à direção, sem replay de barra perdida.
A trajetória FPV existente e transições mantêm seu próprio
mecanismo, não redefinidas. Nenhuma outra câmera ou custo de render.

**Arquivos:** `src/camera_clock.rs`, `src/light.rs`,
`tests/test_show_models.sh`, `tools/test_led_perf.cjs`.
**Testes locais:** 118 modelos Rust (5 novos: clock normal,
seek/resume/pausa, jitter, hold/cooldown, correção limitada),
35 Node, visibilidade, retenção Python e sintaxe QA.
Novo cenário `--mode=seek-camera` com pacote Bridge sintético:
escolhe ângulo manual e simula avanços/retrocessos de deck com
salto de fase; verifica que o hold e a composição sobrevivem.
Candidata #35 incorpora rodada 33; aguarda CI e RTX de ambas.

## Rodada 34 — 22/12/2026, 22h45 BRT — cancelada pelo pedido do Gabriel

A proposta de montagem editorial do Aftermovie passou pelo CI
51221426921, mas não foi publicada; o recurso inteiro foi removido
na rodada 35. Nenhum código de captura/exportação permanece nesta
candidata.

## Rodada 35 — 22/12/2026, 23h00 BRT — remoção do Aftermovie

**Decisão do Gabriel:** "Tira esse aftermovie do festival, n curti".
Remoção completa da interface do canto, do atalho Alt+Shift+M,
da captura de tela/áudio, exportação e respectivos módulos e CSS.
A proposta editorial da rodada 34 não será publicada. Os arquivos
antigos também deixam de ser empacotados ou preservados nas revisões
anteriores do Pages; a retenção dos nove módulos de render/TikTok
continua. Código Rust, efeitos visuais, Bridge, palco, câmera e
TikTok intactos. Não reintroduzir o recurso sem pedido explícito.
**Validação:** teste estático de entrada e arquivos, regressão de
retenção das revisões com/sem a função antiga, demais testes Node e
visibilidade. CI com Chromium real e renderer simulado verifica
ausência de requisições, UI, captura e atalho, preservando HUD e
TikTok demo. Sem alteração no código GPU; não é nova medição RTX.

## Rodada 36 — 22/12/2026, 23h18 BRT — pulseiras LED sincronizadas

**Pedido:** item 1 aprovado por Gabriel às 23h15 (itens aprovados
1, 3, 4, 5, 6; sem Floating Sky). Referência: [PixMob no Amsterdam
Music Festival](https://www.pixmob.com/projects/amsterdam-music-festival).
A plateia participa da iluminação, sem confundir pulseiras com
telefones ou adicionar pontos flutuantes.

**Mudanças:** pulseiras aplicadas aos próprios punhos dos braços
erguidos por UV e transformação idênticas às cartas de braços;
apenas espectadores das coortes que permanecem presentes. Oito
setores físicos, até 64 pulseiras por setor: máximo 512 pulseiras,
4096 vértices, 2048 triângulos, oito malhas/materiais agrupados.
Reutiliza célula ociosa do atlas existente; sem entidade ou luz
por pessoa, nova textura ou passagem de render. Ondas frente-fundo,
alternância lateral, percurso periférico em alta energia;
cores do campo/acento atual, impacto branco apenas por envelope
do drop confirmado. Hold restringe brilho, silêncio/retorno
reseta, braços abaixados ocultam as pulseiras. Atualização de
material limitada a 12,5 Hz. Telefones, RNG e colocação original
intactos. Custo GPU adicional pequeno, mas não zero (8 batches);
não publicar antes do comparativo RTX a 1080p nativo.

**Arquivos:** `src/crowd.rs`, `src/crowd_wristbands.rs`,
`tests/test_show_models.sh`.
**Testes:** sete novos modelos (geometria no punho, orçamento,
ondas espaciais, alternância, hold/drop confirmado, reset/cadência,
braços abaixados/entradas inválidas), 125 modelos Rust no checkout
isolado, 28 Node, 4 retenção, visibilidade. Sem Cargo Bevy local
offline; CI WebGL2/WebGPU e validação visual/RTX pendentes.

Refino da onda: padrões lateral (groove), frente–fundo
(build/drop), órbita (high), oito testes novos aprovados (126
modelos no checkout isolado). QA `--mode=wristbands` em 3 ângulos
frontal/aéreo/lateral, sequência Bridge sintética breakdown/high/
build/drop confirmado/silêncio, captura para conferir vínculo
com punho, visibilidade e distribuição. Aguardando RTX.

## Rodada 37 — 22/12/2026, 23h20 BRT — controles VirtualDJ integrados ao show

**Pedido:** item 6, direção de show através dos controles do DJ.
Referências oficiais: [NetworkControlPlugin](https://virtualdj.com/wiki/NetworkControlPlugin.html),
[VDJScript](https://virtualdj.com/manuals/virtualdj/appendix/vdjscriptverbs.html).
O Bridge já usa NetworkControlPlugin e o endpoint GET /query,
não se presume OS2L ou leitura de controles inexistentes.

**Mudanças:** Bridge candidato 0.17.0 (protocolo 3 permanece)
campo opcional control_detail, thread com até oito leituras/s
adicionais, fora do relógio de beat; consultas documentadas de
ColorFX, confirmação e tamanho de loop, FX ativo, volumes reais
dos decks durante transição, sem /execute, instalação ou alteração
de áudio. Validade de 1,25s, associação deck/source/playing,
fallback antigo e ausência quando plugin/campo indisponível;
FX desconhecido não é inventado. Moving heads já existentes
respondem com concentração/expansão e acentos limitados; prioridade
exclusiva de impactos confirmados, blackout, hold, céu e retomada.
Não adiciona geometria, material, luz ou passe.
**Arquivos:** bridge/festival_bridge.py, bridge/README.md,
src/dj_control.rs, src/music.rs, src/light.rs, src/main.rs,
tests/test_dj_control_bridge.py, tests/micro-contract/src/lib.rs.
**Testes:** seis Python, inclusive processo Bridge real com HTTP
local VirtualDJ simulado (somente GET /query; filtro 0,84, loop 1/4,
FX e overlap 0,6, hand/audio preservados). 17 Rust micro-contract
(quatro novos), idade/formato/fallback. A versão Windows real
ainda não testada; não publicar até validação Bridge/RTX e
procedimento de atualização verificado. 

## Rodada 38 — 22/12/2026, 23h20 BRT — identidade musical adaptativa

**Pedido:** item 5, estética hipnótica/industrial/melódica/monumental
inspirada em psytrance, techno, progressive e big room; não é um
classificador de gênero definitivo, e BPM isolado não decide.
Referência: [UNVRS Ibiza, High Scream/Disguise](https://www.disguise.one/en/insights/case-study/unvrs-ibizas-closing-party-creates-sunrise-spectacular-help-disguise).
**Mudanças:** confiança por características audíveis, média
de frases de 16 beats, dois votos estáveis, fallback neutro
quando ambíguo, preserva teclas manuais, hold/drop/seek e QA.
Curadoria de dois a cada três programas legais; terceiro
mantém rotação integral. Paleta por capítulo limitada a 42%,
varredura 0,83–1,14x, sem ativos/draws novos. Não interrompe
clipe atual ao mudar estilo, registra programa real ativo.
**Arquivos:** src/show_character.rs, src/light.rs, src/main.rs,
tests/test_show_models.sh, tools/qa_led_layout.py.
**Testes:** 11 modelos, quatro fixtures distintas no mesmo beat
(hipnótico máscara astral, industrial tecido solar, melódico
cortina boreal, monumental losango), testes de clip/hold.
Integração ainda candidata, sem inferência de gênero garantida
nem medição RTX.

## Rodada 39 — 22/12/2026, 23h20 BRT — projeção mapeada do palco

**Pedido:** item 3. Referência [Coachella e mapeamento Disguise](https://www.disguise.one/en/insights/case-study/disguise-helps-put-junior-h-centre-stage-coachella).
A arte atual do telão ecoa nas quatro asas físicas do palco,
com recortes/reflexos coerentes, e motiva acentos em pilares/anéis.
**Mudanças:** substitui textura estática 256×512 (512 KiB) das
asas por atlas dinâmico 128×80 (40 KiB), amostra grid real 128×40
sem repintar telão, no mesmo commit de imagem e cadência existente,
suprime pixels quantizados idênticos. Quatro resumos de cor
alimentam trim já existente, preservando limite de pico e
microtransientes/chase. Textos, presentes e comentários continuam
somente no telão principal, laterais sem duplicar palavras.
Sem novas malhas, materiais, entidades, luzes ou passes.
**Arquivos:** src/projection_mapping.rs, src/stage_projection.rs,
src/main.rs, src/light.rs, tests/test_show_models.sh,
tools/bench_projection_mapping.rs.
**Testes:** seis modelos (seams/recortes, tipografia, gifts,
limites de pico/dark/centro, entrada inválida); 1200 quadros
CPU isolado mediana 0,092 ms/p95 0,137 ms mudando, repetido
0,083/0,128 ms sem upload. Preview 28 temas do painter real
em mock frontal, não é screenshot da RTX. Limite ~0,78 MiB/s
a 20 Hz. Aguardar visual e GPU integrados.

Refino de tipografia: projeção lateral fica neutra/abstrata durante
dissolve de um tema tipográfico, evitando que palavras vazem por
0,55 s ao tema seguinte; sétimo teste determinístico aprovado.

## Rodada 40 — 22/12/2026, 23h21 BRT — três ilusões holográficas 3D

**Pedido:** item 4, profundidade tridimensional no telão original.
Referência [HOLO / Eric Prydz](https://www.ericprydz.com/), sem
copiar conteúdo de shows reais. Três novas animações originais:
Holocristal, Saturno 3D e Nó Quântico (IDs 28–30, 31 programas).
Holocristal: herói em cristal sólido de seis lados, facetas
iluminadas/sombreadas, bordas polidas e satélites menores.
Saturno: planeta esférico com profundidade analítica, anel
inclinado com oclusão diante/atrás do planeta, sombra e luas.
Nó Quântico: dois toros 3D metálicos entrelaçados com perspectiva
e buffer de profundidade comum. Escala adaptativa conserva
margem de 2 células nas poses de maior kick, render no grid
original 128×40, textura empacotada 768×240 intacta. Cenas
raras nas famílias musicais apropriadas, sem novo palco, sem
laser curvo, sem geometria/material/entidade/passe adicional.
Ilusão de profundidade renderizada no telão, não holograma físico.
**Arquivos:** src/led_holographic.rs, src/main.rs,
tests/test_show_models.sh, tools/qa_led_layout.py,
tools/test_led_entrypoint.py, tools/test_led_perf.cjs.
**Testes isolados:** cinco novos modelos; 64 posições de kick,
centro e margem, animação musical, wrap e oclusão; 28 PPM
originais byte-idênticos versus baseline na mesma fixture.
CPU painter/expansão: 0,253 ms cristal, 0,207 Saturno, 0,275 nó;
ciclo 0,256 ms vs 0,230 de controle variável (nuvem, não RTX).
Quatro poses de cada tema revisadas, contraste material refinado.
Integração + validação real na RTX pendentes. A proposta de
Floating Sky permanece excluída por decisão do Gabriel.

### Validação integrada das rodadas 36–40

149 modelos Rust, 28 testes Node, 17 micro-contract Rust,
seis testes Python Bridge, quatro testes retenção e bootstrap
de visibilidade aprovados localmente. Painter real (CPU nuvem):
31 programas; média por ciclos 0,255 ms/quadro na amostra
integrada de 30 iterações, holocristal 0,201, Saturno 0,193,
nó 0,221 ms. QA estática de ângulos/controles pronta:
`--mode=wristbands`, `--mode=dj-control` e lista completa
de programas, incluindo os três novos. Testes GPU em PC do Gabriel
ainda pendentes, portanto candidata isolada, não publicada.
Controle de referência integrado: 28/28 PPM dos programas originais
forçados, byte-idênticos à candidata anterior. Mesma carga CPU
0,240 ms/quadro baseline contra 0,255 ms/quadro integrado
(painter + expansão somente; variação de host, não FPS).

## Rodada 41 — 22/12/2026, 23h45 BRT — smoke visual do artefato real

**Motivação:** os cinco diferenciais e as 31 artes passaram nos
modelos, painter CPU e compilação, mas a RTX está desligada.
Antes de publicar, buscar evidência adicional executando o
WASM real em Chromium com renderização por software numa
validação GitHub isolada, sem usar o PC/Bridge de Gabriel.
**Mudanças:** teste com duas matrizes de backend, WebGPU e
WebGL2, baixando o artefato exato do CI 51227426954
(revisão 40f6a382…) sem recompilar. Três temas 3D forçados,
HUD DROP, canvas 960×540 exclusivo para QA software,
imagem não vazia, cores variadas, TikTok presente e
Aftermovie ausente. Evidência PNG, JSON e erros guardados.
Se candidato falhar, tenta controle anterior (revisão
2303c2dc…, CI 51224223152) no mesmo backend. Não confunde
falha do ambiente software com regressão automaticamente.
Nenhum arquivo de produção alterado nem perfil gráfico do
usuário reduzido. Artefato ainda candidato e sem medição RTX.
**Arquivos:** tools/test_software_scene_smoke.py e
.github/workflows/qa-five-software.yml; QA independente
na branch qa/five-features-software.

### Evidência da primeira matriz — 22/12, 23h47 BRT

CI 51231117732 usou o WASM exato compilado. WebGL2 em Chromium
software passou nos três temas: 28, 29, 30, 960×540, HUD DROP,
câmera aérea, zero page errors; fração de pixels luminosos na
área útil 34,4%, 34,6%, 34,0%, respectivamente; imagens reais
inspecionadas, temas centrados, palco, crowd, LEDs e lasers
visíveis, nenhuma interface de Aftermovie. Artefato de PNG/JSON
17620496311 (SHA256 96ba017eda06e8a942364a8140c79cf40a03ff43bcd43e871c182d01f1325924).
WebGPU forçado com adapter CPU retornou HUD mas canvas preto
tanto na candidata quanto no controle anterior (programa 13),
sem page error; não se atribui a nova versão nem se afirma
validação WebGPU/RTX. Evidência 17619054526.
Segunda matriz amplia teste: seleção automática de backend
(no mesmo ambiente CPU), comparação crowd frontal/lateral
em HIGH e quatro estéticas musicais com QA forçado; não é
teste de performance, IA de gênero ou VirtualDJ real.

### Evidência estendida — 22/12, 23h55 BRT

CI 51231899840: **3/3 empregos aprovados**. O bootstrap sem
forçar backend escolheu WebGL2 automaticamente no ambiente
CPU e renderizou Saturno 3D (artefato 17619649143).
Quatro estéticas QA forçadas renderizaram a cena real, HUD
confirmou hipnótica/industrial/melódica/monumental com telas
distintas, mesma câmera e beat fixo (artefato 17621465011,
SHA256 3a6d8a0f73b0d5a72bc68b9c9f055ab1f8809fa05a5acb75e907b1e20b720edf).
Comparativo HIGH frontal/lateral da candidata e controle
anterior, quatro capturas renderizadas (artefato
17620383017, SHA256 0ba929d9c8baac421682af6f5f36b2e087791c3bd36b0ebabda0ba02e90b9e73).
Platéia e palco permanecem estáveis, mas pulseiras ainda
discretas nas tomadas amplas de 960×540; não afirmar que a
onda visual foi validada. Refinar legibilidade em tomada
próxima e avaliar envelope depois de tempo para animação
se estabilizar. O mapeamento foi validado no painter mas
a extensão de padrões nas alas ainda merece ajuste visual.
Estéticas têm telas distintas porém as cores do palco ainda
ficam próximas no mesmo capítulo; é oportunidade de
refino artístico. Software WebGL2 é evidência de render,
não medição RTX, controle de VirtualDJ real nem garantia
de qualidade visual final. Nenhuma revisão de produção
alterada/publicada neste check.

## Rodada 42 — 23/12/2026, 00h15 BRT — pulseiras legíveis à distância

**Motivação:** as capturas reais da rodada 41 mostraram que
as pulseiras de LED estavam discretas demais em plano aberto.
A área do difusor foi ampliada dentro da própria silhueta do
braço (0,0031–0,0039 UV² vs. 0,0021 UV², sem deslocar a mão).
O núcleo maior e a cobertura alfa preservada nos mips ajudam
a não perder o brilho em pixels pequenos. A onda de groove,
build, high e drop tem crista mais luminosa e vales definidos;
breakdown e hold mantêm os mesmos envelopes/luminância, e
silêncio/resume continuam apagando imediatamente. White crest
de impacto depende da confirmação anterior, não de previsão.

**Orçamento:** os mesmos 8 lotes, teto 512 bandas, duas faces
por banda, 4096 vértices/2048 triângulos, mesma textura/atlas e
cadência de materiais. Nenhum objeto, luz ou passagem de render
novo. Não altera o corpo, braços, celulares, lasers ou tela.

**Validação:** dois novos testes de geometria e contraste,
junto às oito verificações existentes. Para saber se é de fato
visível, QA isolado permite comparação da própria revisão
com/sem pulseiras (`qa=1,wristbands=off`, apenas ferramenta de
teste, não opção do festival). O script de Chromium espera por
HUDs reais distintos para maturar a animação mesmo em software,
em vez de depender só de um segundo de relógio. CI e comparação
visual em andamento; publicação depende de teste na RTX e VDJ.

### Validação inicial — 23/12, 00h26 BRT

CI 51235864112 aprovado: dez testes de pulseiras (incluindo
os dois novos), modelos de todo o show, Chromium real para
transporte/reconexão e remoção, builds WebGL2/WebGPU. Artefato
17623215409, SHA256 43370dc36e9f2e6d4abe7c8af80ef2dc2fb87c7e19adf028ee2842781a180f80.
O primeiro comparativo maduro em software (51236001230)
excedeu 120 s **no controle anterior**: cada frame levou
aproximadamente 7,9 s na câmera lateral. Isso não indica
regressão da candidata. Ajustado o teste para 12 HUDs reais
(aprox. 0,6 s de evolução de pose em software, vs 1,2 s),
teto de 240 s e registro da contagem atingida. A comparação
segue aguardando evidência de imagem; sem publicação.

### Resultado visual — 23/12, 00h35 BRT

A primeira matriz de 24 HUDs reais **passou na frontal**
(51236001230, artefato 17622792041, SHA256
b19c3f2aec281f4390c7267dd5320e105f2a6041e17ce7a1f830bc93c8f5198f).
A segunda matriz 51237739165 **2/2 aprovada**, com 12 HUDs
em cada uma das seis capturas reais WebGL2, 960×540; mesma
cena, câmera, beat e estado HIGH. Os logs confirmam 371
pulseiras na plateia reduzida de QA (31/46/64/64/53/62/24/27
por setor), mesmas contagens antes/depois; zero no controle
com pulseiras desligadas. Sem Aftermovie; TikTok preservado.
Inspecionei os PNGs (SHA256 verificados): frontal 17623331883
(ea1e9d976e341514e6b026aca1bcfe9bf1f4667326d29e5908dc5bd445cca40a),
lateral 17622378991
(e1d23c750387c3f9616228e586e7929cda0f7ad9c7e1b372dd179065aab134a3).
Pontos luminosos mais legíveis nos braços, especialmente no
lado direito frontal e pista lateral: em regiões fixas da
plateia (sem corredor/HUD), contagem de pixels RGB máximo
>=100 mudou 78 → 205 (off 18) na frente e 66 → 226
(off 36) na lateral; repetição frontal 24 HUDs, 100 → 220
(off 21). Essa é medida de brilho da região, **não** contagem
isolada de pulseiras, pois o tempo de render também altera
outros efeitos. Visual permanece discreto/realista, sem
pretender prova de coreografia musical ou FPS na RTX. Não
houve nova publicação; aguardam testes da GPU e VDJ real.

## Rodada 43 — 23/12/2026, 00h45 BRT — imagem nas quatro alas

**Motivação:** nas capturas da rodada 41, as alas pareciam
faixas opacas, e as artes do telão não se destacavam nelas.
No código, o material multiplicava a textura por um ganho
de apenas 0,28 vezes o envelope musical; além disso, as
microbatidas aplicavam tintura forte sobre os pixels já
coloridos da arte. A textura em si escurecia todo o recorte.

**Mudança:** a resposta de display das alas agora levanta
meios-tons conservando matiz, preto exato e teto 0,95 no
atlas; o ganho linear é neutro, limitado a 1,12, com o
mesmo envelope de master, chase, filtro, EQ e apagamento.
Microataques ainda ecoam na ala correspondente, mas só
com leve viés de cor e teto 1,25. Material unlit começa no
preto e não recebe atualização separada de emissive plano;
os frisos mantêm sua rotina original e limite de brilho.

**Invariantes:** mesmas quatro alas, mesma geometria,
materiais, textura 128×80 (40.960 bytes), atualização
apenas quando o atlas muda, sem luzes/draws/passes novos.
O recorte vertical continua ajustado à altura física e as
palavras, comentários e presentes ficam na tela principal.
As 31 artes, câmeras e elementos do palco não são alterados.
Nove testes de modelo, incluindo dois novos para ganho,
matiz, silêncio, EQ, microataques e teto de brilho; teste
de render comparativo em Chromium será feito no candidato
antes de validar na RTX. Não publicado.

### Resultado — 23/12, 00h58 BRT

CI 51240619275 aprovado (nove testes de mapeamento,
modelos do show, Chromium de transporte/removal e builds
WebGL2/WebGPU). Artefato 17623463660, SHA256
3e2c9429a2fd3ea613d7658e0f6dda3e3713d4010ca9e722804b57166810c691.
Comparação real em Chromium software 51240685578: **3/3
jobs aprovados**, seis PNGs com câmera, beat e estado
idênticos, três HUDs distintos para iniciar o painter.
Inspecionados e ZIPs verificados por SHA256: anéis
17624646505 (f75eff43bc834e93e59868430956ad194f0b952fff0945ff447c959f5cbb7929),
holocristal 17625315599 (8520a086cb3b95eef5de74b28e3612020d67e9a16f038e942c6656b792f5818a),
tipografia 17625385224 (f6ea0c2d45b9db98a28e639db8fb4fbb64b865ea88ae199d07f181c3842115ce).
As quatro alas passam a mostrar acentos mais legíveis,
principalmente nos anéis verdes/vermelhos; o cristal, que
naturalmente tem mais espaço preto, continua discreto
sem preencher a cena artificialmente. A palavra permanece
no telão, não há réplica da tipografia nas alas. Contagem
de pixels saturados e luminosos (máximo RGB >=100 e
máx-mín >=65) em regiões fixas das alas: anéis 2620 → 3945
(+50,6%); holocristal 1878 → 2107 (+12,2%); tipografia
2292 → 2351 (+2,6%). Essas regiões incluem estrutura e
outros efeitos, não são medição de luminância exclusiva do
material. Centro preservado visualmente; sem Aftermovie,
TikTok presente e contagem de pulseiras QA 371 intacta.
Sem afirmação de FPS, performance RTX ou live VirtualDJ;
versão continua isolada para aprovação no PC do Gabriel.

## Rodada 44 — 23/12/2026, 01h15 BRT — identidade de cores por música

**Motivação:** as quatro estéticas renderizadas na rodada 41
escolhiam formas distintas no telão, mas todas tinham uma
iluminação verde muito parecida na mesma frase da música.
A autoria do estilo misturava apenas 42% sobre o capítulo
base, e girava uma única lista de cores para os dois lados.

**Mudança:** quatro pares autorais com quatro capítulos
cada, em vez de cores quase indistintas:
- hipnótica: verde ácido/ciano com UV roxo/magenta;
- industrial: azul aço com vermelho/rubi;
- melódica: violeta/índigo com rosa/pêssego;
- monumental: brasas laranja/âmbar com dourado.

O estilo assentado tem 78% de influência na cor de campo
e 72% no acento (mantém parte da rotação automática); a
normalização preserva o pico exato de cada cor de entrada,
não aumenta a intensidade máxima do fixture. Preset manual
continua passando pela rota anterior sem esse tratamento;
neutro retorna o par original exatamente e ambiguidade não
inventa um gênero. A seleção por duas frases, os fades, as
proteções contra drops falsos/pausa/seek e a velocidade
musical não mudam. Mesmos 31 programas, sem novos objetos,
materiais, textura ou passagem de renderização.

**Testes:** três casos adicionais com distância cromática
entre os quatro estilos no mesmo capítulo verde,
preservação exata de pico/preto/neutro e congelamento de
pesos durante cue protegido. Comparativo no WASM real
usará mesmo programa (3), câmera (5), beat e estado para
isolar as diferenças de paleta, mais preset manual e neutro
como controles. Candidata ainda não publicada.

### Resultado visual — 23/12, 01h25 BRT

CI 51245205388 aprovado (14/14 testes do editor de caráter,
todas as regressões de modelo, Chromium transporte/remoção,
release WASM WebGPU/WebGL2). Artefato 17626473137 SHA256
307c26ea437069e4d7b19300d16e088a961a6dffe7d7566a78e52b8e3600609a.
QA 51245274088 **6/6 empregos aprovados, 12 PNGs reais**,
identidade comparada com o mesmo anel (programa 3), cam5,
GROOVE, beat100.15, 3 HUDs e 960×540 software. Todos os
ZIPs verificados e imagens inspecionadas. Antes, os quatro
estilos tinham verde dominante (52–58% dos pixels
saturados/luminosos do interior do telão). Agora:
hipnótica: 75,5% verde, magenta 17,5%; industrial: 56,8%
azul e 34,6% vermelho; melódica: 46,9% violeta e 43,6%
vermelho/pêssego; monumental: 92,6% laranja/âmbar. A
medição usa ROI (315,232,645,329), HSV S>=0,55 e V>=0,34;
confirma identidade naquele frame, não o reconhecimento
real de gênero. Os frisos e feixes também mudam de cor.
Preset manual 1/Tech House com caráter forçado e neutro
mantiveram os tons da versão anterior visualmente; manual
70,6% azul em ambas, neutro 56,9% verde em ambas. As
pequenas diferenças de frames vêm de tempo de render,
sem promessa de igualdade pixel a pixel. Não há novo
objeto, nem mudança de posição do palco/telão. Sem
Aftermovie, TikTok presente em todos. Artefatos:
- hipnótica 17626790691, edd3cb300e04803a365b129439aa3da5f3aece4155bf51894579d475b5ea3733
- industrial 17626588061, 1c2173d2fc994e624011711251f3f5fe0b95d3b3e5ce862ead830134f9d8095c
- melódica 17625688042, 6302407d5eaf2f8e094dccb479c26164c03985ab1a3047af807715ca675a72b0
- monumental 17627165006, ebf251c5d8a9dcdbe94364461d819125e817f0282f7d818ceabc893c3adb050c
- manual 17625423461, 13451a9df104f567277aed9161d7d0dc57ac89e4e82c5826a2c4d5c054b24f13
- neutro 17625148912, 2d7c1403ef5220c220fefd04ce13cd0eb922d37d0d835a7c29f6f09d90ad3c11
Candidata ainda não publicada. RTX e VirtualDJ real pendentes.

## Rodada 45 — 23/12/2026, 01h45 BRT — Bridge até o navegador real

**Motivação:** a nova telemetria de controles já tinha
testes do parser, processo Bridge e modelos Rust isolados,
mas faltava provar o percurso inteiro por EventSource com
uma fonte de VirtualDJ simulada. Antes de mexer em novos
efeitos, ampliar a qualidade dos testes da candidata.

**QA somente:** teste `tests/test_bridge_control_e2e.py` e
workflow isolado, com artefato WASM exato do CI 51245205388
(revisão b0454f3…) e Bridge 0.17.0 do mesmo commit, não
recompilados. A fixture imita exclusivamente GET /query
do plugin em localhost, sem tocar em arquivos/áudio/PC do
Gabriel, sem auto-update/pip. O Bridge é um processo real;
o EventSource é o navegador real (não injeção de JSON).
Cenários: filtro 84%, loop 1/4, FX ligado e overlap 60%;
controles explicitamente desligados; passagem ao deck 2
com filtro 16%, loop 2 e sem overlap antigo; verbos
opcionais indisponíveis mas batida viva; reinício do Bridge
e reconexão no mesmo navegador. Nenhum drop inventado no
fixture estável. Teste de WASM usa a mesma compilação, mas
configuração de QA software 640×360 sem crowd, não é
qualidade/FPS de produção; exige HUD de controle válido,
indisponível e recuperado em atualizações reais distintas.
Nenhum código de produção alterado.

**Evidência local inicial:** 6/6 testes Python existentes;
artefato exato baixado e digest confirmado. Fixture e Bridge
reais por /music passaram nas 5 fases em ambiente cloud
(165 GET /query, todos somente leitura, GROOVE nos 5;
controle válido, off, troca, null e retorno). Ainda não
afirmar navegador/WASM até o CI concluir. Sem publicação.

### Resultado ponta a ponta — 23/12, 01h48 BRT

CI 51250045877 **2/2 PASS**. Transporte: cinco fases pelo
EventSource real, seq 4→13→28→31→41, 773 GET /query
somente leitura. Após reiniciar o próprio Bridge, o navegador
se reconectou sem recarregar a página. WASM real: quatro
trocas renderizadas, seq 175→298→352→381; HUD
control_detail_live true→true→false→true, incluindo
controle opcional inválido com relógio de batida ainda
ativo e retorno após reinício. Deck 2 nunca carregou o
loop/FX/overlap antigo do deck 1. Todas as nove observações
sintéticas com drop=false, contador de drops do motor 0,
2070 GET /query somente leitura no teste WASM e zero
page errors em ambas. Source virtualdj, vdj+spectrum, BPM
126, **fixture, não VirtualDJ real**. PNG real inspecionado:
palco e HUD renderizam após recuperação, QA WebGL2/CPU
640×360 sem crowd. ZIPs baixados e SHA256 conferidos:
transport 17628091259 (7e2162100a85561a432d02ae6576714aea3d97653d1b29ed9c665ae2cd068393),
WASM 17628521554 (7a016f89873f0afb6118d21073c1d9ad71751051175679c7501b4b334c79759a).
Isso verifica a cadeia e o fallback da integração em
ambiente isolado; não é captura WASAPI, plugin Windows,
classificação de música real nem benchmark RTX. Nenhuma
alteração de código de produção ou publicação.

## Rodada 46 — 23/12/2026, 01h50 BRT — PCM estéreo até os efeitos

**Motivação:** confirmar a solicitação de microbatidas e
sintetizadores rápidos no caminho real, não apenas um
JSON inventado. A versão candidata continua a mesma.

**QA:** endpoint PyAudio falso exclusivo do teste fornece
PCM estéreo 16-bit/48 kHz em blocos de 1024, sem dispositivo
de áudio real. Executa o `_audio_capture_loop` original,
com FFT, bandas, MicroRhythm, fusão, Bridge, SSE e navegador
reais. Testa graves/altos distribuídos entre canais,
sequência acelerada de 13 notas médias e 13 agudas (sem
bater nova batida grave), silêncio digital, captura parada
e retomada. No transporte, deduplica sequências reais
recebidas e exige >=10 ataques de cada grupo, intervalo
mínimo <75 ms e nenhum drop no trecho. No WASM exato,
busca telemetrias ao vivo e contador de micro-feixes reais
(`qa=1,lights=1`), ausência em silêncio/fonte antiga e
retorno do áudio. Nenhum hardware, arquivos de música,
credenciais, alteração de produção ou publicação.

**Evidência local:** PCM sintético atravessou o loop real e
`/music`: graves/altos simultâneos 0,9512/0,8036 nas
bandas corretas, 13/13 notas médias e 13/13 agudas, mínimo
47,0 ms observado, nenhum drop nos dois trechos; zero PCM
apagou os envelopes e os microataques, captura parada
expirou o campo mantendo o relógio VDJ; retorno recuperou
os canais. 579 requisições à fonte simulada. Navegador
e WASM ainda serão validados no CI isolado. Sem alegar
captura WASAPI Windows ou FPS do Gabriel.

### Resultado — 23/12, 01h54 BRT

CI 51250850567 **4/4 aprovado** (dois testes de controle
anteriores e dois de áudio). No navegador real por SSE,
**13/13 notas médias e 13/13 agudas** únicas, intervalo
mínimo estimado 47 ms, nenhuma detecção de drop durante
as rajadas. Idade do onset + amostra no pacote recebido
entre 9,2–43,5 ms nos médios e 4,0–45,6 ms nos agudos;
não é medição de atraso até o pixel na RTX. WASM real
confirmou áudio ativo, micro-laser 1 em ambos os grupos,
zero micro-lasers em PCM zero e amostra expirada, batida
VDJ permaneceu viva, retomada de áudio aceita; drops do
HUD = 0 em seis fases. Captura real do jogo inspeccionada
na configuração de QA CPU 640×360 sem crowd. ZIPs com
SHA256 verificados: áudio-transporte 17628935545
(14e2296dda34068bcc2446e0890768ebdec7be5e8e6d245c8c13f344326c1f95),
áudio-WASM 17628109571
(bd82d90dc6c5834b6296c2a5cb6c7f3ab9e80dcd66eb390994cb1b2d02bfe0d4).
**Achado adicional:** o transporte rápido captou um evento
`drop_impact` no beat 46 durante a expiração/alternância
PCM → espectro VDJ constante (sem drop na faixa fixture),
razão salto de grave 0,13→1,00, energia +27. Contador WASM
mais lento não viu o mesmo evento naquela execução. Isso
é uma falha genuína de comparação entre escalas de duas
fontes, não uma das 26 notas rápidas. Próxima rodada:
recalibrar histórico de impacto no handoff sem perder
relógio, cues nomeados ou retorno de silêncio genuíno.
Não publicar antes dessa correção e validação na RTX.

## Rodada 47 — 23/12/2026, 01h56 BRT — troca de fonte não é um drop

**Bug reproduzido:** na rodada 46, o Bridge confirmou um
drop quando o PCM quieto/parado deu lugar ao espectro VDJ
constante. Os níveis pertenciam a escalas de normalização
diferentes: incremento aparente 0,13→1,00 e +27 de energia.
Os dois medidores não representavam uma mudança da música.

**Correção Bridge 0.17.1 (protocolo 3):** cada amostra de
energia é associada a seu domínio real (PCM, espectro,
estimativa ou demo). Ao trocar domínio, a máquina descarta
somente o histórico comparativo de grave/energia,
candidatos pendentes e trecho de compasso incompleto;
recolhe três tempos comparáveis antes de qualificar novo
impacto reativo. Mantém relógio, serial de evento, BPM,
cues nomeados e pulso válido já confirmado. Tendência
reinicia só o histórico de evidência; aprendizado por
faixa separa seus medidores e ignora barra parcial.
Se o endpoint PCM continua sendo amostrado em silêncio e
o nível VDJ também é quieto, mantém a evidência PCM para
que a volta genuína do grave possa continuar sendo drop.
Se VDJ indica sinal alto enquanto PCM não tem sinal,
continua fallback normal sem anunciar impacto por troca
de medidor. Seek não fica preso ao limite antigo. Campo
diagnóstico energy_domain aditivo. Nenhuma alteração Rust,
visual, lasers, efeitos ou modo do festival.

**Validação local:** 6/6 novos testes de handoff (reprodução
determinística, impacto legítimo na mesma escala e após
rebase, cue nomeado/impacto já confirmado, seek e retorno
de silêncio genuíno); 18/18 cenários Music Engine completos;
6/6 testes de controles, 3/3 micro-ritmo. Teste PCM real
com Bridge 0.17.1 e mock VDJ: 13 médias + 13 agudas,
mínimo 47 ms, nada de drop; PCM→espectro→PCM sem evento
drop_impact, incluindo 3 s de observação após retorno;
780 consultas somente leitura. Novo CI exato e QA
Chromium farão a mesma verificação. Não publicado;
Windows, RTX e VirtualDJ reais ainda pendentes.

### Resultado — 23/12, 02h07 BRT

CI 51251757617 aprovado (seis regressões de handoff e
controles, modelos Rust, testes reais Chromium de
transporte/removal e builds WebGL2/WebGPU). Artefato
17629710335 SHA256
10eb7e5bd982426f0e5e59f4021dd068efdddd1be28b0f2b293d657798ed3f30.
Comparado byte a byte com o site b0454f3 anterior: 12/12
arquivos presentes, 11/11 idênticos inclusive ambos WASM,
JS e assets; apenas revision.txt mudou. Nenhuma regressão
gráfica devida a esta correção de Python.
QA real 51251817234 **4/4 PASS**. Bridge 0.17.1 com
mesma PCM e VDJ fake: transporte novamente 13/13 notas
médias + 13/13 agudas, mínimo 47 ms, zero drops durante
os trechos. Domínio PCM → espectro (PCM zero conflitante
com VDJ alto e captura parada) → PCM: drop=false e lista
de drop_impact vazia em cada fase, inclusive após 3 s de
espera extra. WASM real recebeu cada fase; micro-laser=1
nos médios e agudos, micro=0 em silêncio/sem captura,
áudio live false ao expirar e true no retorno, contador
de drops=0 em sete observações. Controles de deck e
reconexão também passaram. ZIPs conferidos:
- áudio-transporte 17628759399, 459cdc7d5acca63868051ecd378050f971cd34fd126c3f165f73219e4bcd4690
- áudio-WASM 17629840131, f23373b7f3b01af09af0f0db94dec27ffbfeb1d8644e0b46e20156671dc420be
- controle-transporte 17629186698, 907ee136f32309b5c4e866bcc66d73abedf5b1cee91ac8220ed2b5c2313e6e6c
- controle-WASM 17629570479, 86c99531e2cd101e31965ae5db4e8673325039416f895827897cde2b8acd8406
O PNG recuperado mostra palco e wave no telão em QA
WebGL2 640×360 sem crowd. Correção comprovada no cenário
que revelou o falso drop, sem suprimir os microataques
ou o drop legítimo de mesma fonte nos testes. Não é uma
promessa universal de zero falsos positivos nem medição
no Windows/RTX ou VirtualDJ real. Candidata isolada.

## Rodada 48 — 23/12, 02h15 BRT — gate real de performance

**Achado:** `qa=1` nas rotinas de captura facilita testes
em software, mas muda o render: 3500 dos 5000 NPCs,
MSAA desligado e mip de bloom 256 em vez de 384. Logo,
não se deve usar o antigo `--mode=perf --strict` como
prova de 60 FPS na qualidade normal. As capturas e
testes em QA anteriores continuam válidos no escopo
de correção visual, não são este benchmark de produção.

**QA somente:** novo modo `prod-perf` navega no site
com tamanho nativo 1920×1080 e SEM parâmetro qa,
isolamento gráfico, redução de crowd ou desligar
antialiasing. Verifica o adapter real do Bevy (RTX
5060), além da sonda WebGPU, canvas e perfil. Testa
wide e FPV em baseline **e** candidata, close e diretor
na candidata, por entradas V/C/F normais e sequência de
cinco estados (groove, build com micro-ataques, drop
confirmado, high, breakdown), com telemetria sintética
não invasiva e controles opcionais. Mede rAF e amostras
distintas de frame_ms do motor, estatística geral e por
fase, não só um pico médio. Aceite: >=58 FPS, p95 <=20 ms,
limite de travadas >50 ms, cobertura do motor e dos cinco
estados, nenhum decréscimo >3% no mesmo plano vs baseline.
Candidato e baseline precisam SHA completo (revision.txt
ou arquivo de Pages versionado). Perfil de Chrome isolado
com áudio desligado, sem acesso ao Bridge/VDJ real e sem
interferir no Chrome do Gabriel. `--visible` para teste de
janela real; `--strict` agora rejeita modos QA leves.
`fit-all` captura os 31 temas em teste de enquadramento.

**Artefato baseline:** deploy exato 8ca2f7bc, ZIP 17618495514
SHA256 1eccc7ebe748e4275ba6f37301c5163cd3e1163de5c58759935d2e53b90489f4.
Root HTML baixado e comparado ao site no ar, mesmo
SHA256 409c6e42b3d963cf55f6bac6b2a647293ef751d0b09ad113f671ef9ed04816a3.
Candidata c9cc1ea1, ZIP 17629710335 (digest registrado
na rodada 47). Autoteste de seis casos do gate aprovados
localmente, sintaxe Node e rejeição de strict leve também.
CI de software irá comprovar a rota normal em candidato
e Pages baseline, 640×360 **só para fumaça de correção**, sem
medir performance. Sem nova alteração de produção ou
publicação. Gate RTX real permanece pendente.

Comando (no PC com RTX, após obter pastas de artefatos
exatos e script QA):
```
node test_led_perf.cjs CANDIDATE LIVE --mode=prod-perf --strict --visible --seconds=30 --expected-new=c9cc1ea1a11bb4a72a36a88438f289a7f0afcdac --expected-stock=8ca2f7bc4e7ebfd33cb1404cb171a0ca4b82796e --manifest=qa_release_manifest.json --out=aceite-rtx
```


### Resultado — 23/12, 02h21 BRT

CI 51254856539 **2/2 PASS**. Chromium WebGL2 software
executou as duas revisões no URL normal sem QA (qa="",
crowd="", flags="", scale=1, aa=msaa, isolate=[]). O
HUD recebeu GROOVE/128 BPM e espectro sintético; capturas
reais de ambos os sites a 640×360, inspecionadas. Candidata
reportou 439 pulseiras no público normal (51,63,64,64,64,
64,33,36 por setor) vs 371 no público reduzido de QA,
confirmando a densidade normal; artefatos candidatos
17630671300 SHA256 b159082bc46844f9855f8a4b9fdef3c1b04ea12d568951671f01ef2141b6d233
e baseline 17630007056 SHA256
6ed6f6ae1f964574ee8e7472f1e3fd5f90ea0fd81058fa4ab0da6f88a3a5458e.
Nenhum FPS de GPU inferido a partir do software.
WebGPU do site no ar também comparado byte a byte com
o pacote Pages (SHA256 160f07e816cee28ea6e646bcf283332bdc5b70e3356df4c01d43ad4dc78b1188).

Acrescentei manifesto Exato `tools/qa_release_manifest.json`
com SHA256 e tamanho de cada um dos 12 arquivos da
candidata e 10 do baseline (incluindo caminho de cada
asset). `--strict` exige o manifesto; `--verify-only`
confere todo o pacote sem abrir navegador, e rejeita
qualquer byte divergente. Teste local 12/10 arquivos
aprovados e rejeição proposital de SHA incorreto. Se o
ZIP curto do baseline expirar, as URLs públicas e seus
SHA256 no manifesto permitem reconstruir as mesmas
entradas enquanto a revisão continuar no Pages.
Reteste de fumaça compartilha o manifesto para comprovar
os hashes antes de abrir Chromium. Gate RTX ainda pendente.


### Verificação do manifesto — 23/12, 02h26 BRT

CI 51255862266: candidata com manifesto validou todos os
12 arquivos e renderizou a rota normal (artefato 17630297308,
SHA256 da9cc239ecf6811054cbee7004660152eac3ac2f9e5e133c467695a6c1c7fa08).
O baseline passou os 10 hashes e iniciou o navegador,
mas excedeu 60 s na captura de screenshot em software;
a mesma revisão já renderizou e foi inspecionada no
teste anterior 51254856539. Não se trata de falha do
manifesto nem evidência de regressão da candidata.
Aumentado apenas o timeout de screenshot software e
gravada auditoria/HUD antes da foto; novo retry isolado
do baseline. Os limites strict de GPU permanecem intactos,
com os arquivos verificados contra caminhos reais.

### Reteste — 23/12, 02h29 BRT

CI 51256414872 **PASS baseline**, manifesto 10/10 e PNG
(JPEG do CDP) da rota normal, qa/crowd/flags vazios,
640×360 CPU software, perfil scale1 e MSAA. Artefato
17630292422 SHA256
74d6658bf2e891c0bf6736a36ff021ca6350821e0d77b41ba198bc0fbeab98cb.
Candidata 12/12 + captura já passou no CI 51255862266.
Gate e manifesto preparados para executar no PC quando
Gabriel voltar. Não há medição nova de FPS na RTX.

## Rodada 49 — 23/12/2026, 02h31 BRT — revisar os 31 temas no palco real

**Objetivo:** o painter e os modelos já passaram pelos
31 programas, mas revisar individualmente todos no palco
renderizado para o pedido de variedade e centralização.
QA usa o WASM já compilado c9cc1ea1 (CI51251757617),
sem alterar código do show. Oito grupos incluem os 31
IDs uma vez cada. Câmera frontal (0), mesmo beat100.15,
estado HIGH, viewport 960×540 de software, dois HUDs
reais distintos antes de capturar. Guarda PNG inteiro
mais recorte do telão, verifica cenário e área interior
não vazios, sem Aftermovie, TikTok preservado e sem
erros do jogo. Programas escuros podem ter espaço negativo,
então o teste automático de pixels não é prova de boa
composição: cada recorte será inspecionado visualmente.
Sem benchmark, Windows/RTX, novo código de produção ou
publicação. Aguardar a matriz, comparar bordas e
propor somente correções necessárias.

### Resultado — 23/12, 02h40 BRT

CI 51257149818: **8/8 jobs; 31/31 programas** efetivamente
renderizados. Oito grupos de evidência PNG, todos verificados:
17630863934, 17630508045, 17629739944, 17629584772,
17631745744, 17631710430, 17629869465 e 17631755548.
Área interna iluminada 18,6–78,2%; 262–607 cores
quantizadas. Contatos visuais mostram os símbolos
centrados, diferenças de estilo e 28–30 com folga.
Padrões contínuos (grades, faixas, espirais) ocupam
intencionalmente a área. Um problema físico persistente
foi localizado: as duas colunas ornamentais em
`mainstage.rs::sculpture_detail`, x=±22,6, z=stage_z−0,6,
atravessam a imagem por cima da face do LED z≈stage_z−1,6.
Três anéis horizontais de latão visíveis e cordões
verticais confundem-se com o conteúdo. Não é problema
do painter: a posição é idêntica entre os 31 PNGs.
Próxima rodada: recuar somente esse par de suportes,
preservar geometria, proporção, materiais e restante do
palco original; recapturar para comprovar. Não publicado.

## Rodada 50 — 23/12/2026, 02h41 BRT — retirar a obstrução do LED

Alterado somente o plano Z dos dois suportes de
`sculpture_detail` (x=±22,6), de stage_z−0,6 para
stage_z−5,6. A face do painel está em stage_z−1,63;
o suporte mais largo tem profundidade 3,95 m, portanto
a frente dele agora está no máximo em stage_z−3,625
(atrás do próprio painel e da sua estrutura imediata).
Todos os vértices, alturas, materiais, malhas e objetos
continuam iguais; não se altera nenhuma luz, programa
LED, posição da câmera ou coreografia. Recuo físico,
não furo, máscara, nem redução gráfica. Compilação
WebGL2/WebGPU e comparação antes/depois pendentes.
O PR continua rascunho e não será publicado antes da RTX.

## Rodada 51 — 23/12/2026, 02h45 BRT — preservar o céu cenográfico dentro do mapeamento

A auditoria do novo mapeamento encontrou uma colisão de
classificação: o tipo 1 anteriormente também iluminava
a coroa, os planetas, as torres nebulosas, a esfera
armilar e os cristais do palco. Não são as quatro asas
de vídeo. O ganho neutro, UV fixo e proteção específica
do atlas acabavam aplicados nesses materiais.

Separação explícita: somente o construtor físico de
wing_mat usa MAPPED_WING_KIND=3; os demais mantêm seu
tipo original. Para tipo 1 foram restaurados a animação
UV, a mistura de cor, os ganhos e a guarda emissiva
exatamente como em main 8ca2f7bc. As quatro asas mantêm
o atlas, o ganho neutro, microtransientes e UV fixo.
O banco micro musical é remapeado apenas para o novo
tipo, conservando as quatro pistas originais.

Validação estática local: ramo tipo 1 e guarda emissiva
iguais byte a byte à produção; o único local que atribui
o tipo novo é o construtor das asas; os cinco locais
cenográficos não mudam. Novo teste Rust do contrato de
tipos e micro-bancos preparado. Sem novas entidades,
materiais ou passes. O compilador não está disponível
neste ambiente; build e capturas ainda pendentes, para
depois da comprovação visual da rodada 50. Não publicado.

### Fechamento da rodada 50 — 23/12, 03h18 BRT

CI 51258495149: testes e compilação de ambos os
renderizadores com sucesso. Artefato 17632550393,
SHA256 b8d232e5e7c0c5ec83515f24462ee6fff717839c9755d8b8ea0b018d01821e24
conferido, revisão 699e0778471f0c203e76248ee141d922f8ee245e.
12 arquivos: somente WASM de ambos os renderizadores,
revisão e script QA atualizado mudaram em relação a
c9cc1ea1. HTML, módulos TikTok e JS de ambos os
renderizadores permaneceram idênticos.

CI de captura 51263868075, 2/2 jobs e 5/5 programas
(0, 1, 28, 29, 30) no palco real, mesma câmera frontal,
beat100.15, HIGH, 960×540, WebGL2 software. Artefatos
17633247892 e 17632249598, hashes conferidos.
Inspeção do antes/depois: a dupla coluna desapareceu
dos cinco temas e as antigas formas, moldura, torres,
lasers e público permanecem. Novo teste
`tools/compare_sightlines.py`: nos seis recortes
fixos das barras no programa 28, assinatura de bronze
passou de 490 para **zero pixels**; 6/6 livres.
Controle negativo antes/antes falhou corretamente.
O teste analisa uma assinatura localizada, não mede
FPS; as cinco capturas foram também revisadas à vista.
A correção 51 pode agora seguir para compilação. Não
houve publicação nem medição na RTX/VirtualDJ reais.

## Rodada 52 — 23/12/2026, 03h46 BRT — validar o Bridge real sem interferir na mixagem

Ferramenta de aceitação separada, `tools/check_live_bridge.py`,
para quando o computador do Gabriel estiver disponível.
Somente GET /health e /events em 127.0.0.1, sem comandos
VirtualDJ, alteração de roteamento, microfone, gravação
de áudio, atualização automática ou modificação de
processos. Biblioteca padrão do Python, versão 0.17.1
e protocolo 3 exigidos, amostra limitada a 10–180 s.
Relatório agregado: presença de pacotes do VirtualDJ
declarados pelo Bridge, ritmo do SSE, disponibilidade
de PCM e idade, notas micro por banda sem contar
retransmissões, estados observados dos controles.
Não guarda artistas, títulos, PCM ou nome do dispositivo.
Controles não acionados são inconclusivos, não falhas;
resumo de transporte não substitui observar VirtualDJ
real nem medir a sincronização visual/FPS.

Validação local: autoteste sintético passou; servidor
SSE local simulado de 10,02 s entregou 331 pacotes,
331 detalhes válidos, 166 notas agudas únicas
(deduplicadas), mudança de filtro identificada,
campos não acionados permanecem não observados,
zero campos inválidos. Nome fictício da faixa não
constou no relatório. Não é teste de VirtualDJ real.
Com o DJ tocando uma faixa de teste na RTX e Bridge
candidato confirmado, rodar `python check_live_bridge.py
--seconds=60 --out=bridge-aceite.json`. Não modifica
o jogo nem requer recompilar; salvo em branch QA.

### Fechamento da rodada 51 — 23/12, 03h49 BRT

CI 51264537971 SUCCESS e artefato exato 17634931252,
SHA256 5d6f5c6693fae8301023707d598e8810409948824e25f2876bebc6fe8f15ddc9.
WebGPU e WebGL2 compilados, incluindo teste de tipos
e todos os demais regressivos. Revisão candidata
420be1b4bd21875571e0978997c063923edbd6fe.
Manifesto atualizado: 12/12 arquivos candidata e
10/10 baseline conferidos; seis testes do gate passaram.

CI visual/rota 51268853552: 4/4 jobs, 5 programas
frontais (0,1,28,29,30) + programa 28 câmera lateral,
real WebGL2 software 960×540, e rota normal em
640×360 sem flags QA, crowd override ou isolamento,
escala 1, MSAA, 439 pulseiras; SSE sintético no HUD
GROOVE, audio_detail_live=true. Artefatos 17636550064,
17636550409, 17634498878 e 17635523244 verificados.
Comparação antes/depois: cenografia volta ao comportamento
original nos planetas, com colunas ainda fora do telão;
asas seguem os padrões do painel. Nos cinco frontais
a fração iluminada interna varia de 15,9% a 46,4%.
No exemplo 28 a obstrução antiga continua 490→0
pixels, 6/6 regiões limpas. Visual revisado também
no lateral: palco original, LED legível e lasers
preservados. Nenhum Aftermovie e TikTok presente.
Sem alegação de FPS por software; a candidata está
pronta para gate RTX/VirtualDJ real, não publicada.

## Rodada 53 — 23/12/2026, 04h15 BRT — pacote de aceite portátil e verificável

Preparado pacote de aceitação separado do jogo publicado,
`Festival-Aceite-R51.zip`, para reduzir o tempo no PC.
Inclui os 12 arquivos exatos do candidato 420be1b4,
10 arquivos do baseline 8ca2f7bc, manifesto e script
do benchmark já validados, observador do Bridge,
fonte candidata do Bridge 0.17.1 e instruções/3 comandos
locais Windows. Não instala dependências, não abre
o Bridge automaticamente e não efetua deploy. Contém
32 entradas, 37.561.973 bytes, SHA256
b886e76dd1c83bbbafc2425a3914add5cc8d87166ae8d729a04e5fb001c6a2b9.

Ferramenta reproduzível `tools/build_acceptance_bundle.py`.
Verifica conteúdo de cada arquivo de ambos os artefatos
antes de empacotar, ZIP CRC e SHA256 de todas as 31
entradas de transporte, caminhos seguros, timestamps
fixos. Após extração em pasta com espaço/acento:
manifesto 12/12 + 10/10, 6 testes do gate RTX e
autoteste do observador PASS; arquivo adulterado
detectado e rejeitado. Preservada a versão original
do arquivo. O ZIP foi validado e salvo como checkpoint
privado do usuário. Nenhuma instalação no Windows,
nenhum teste real de RTX/VirtualDJ, nenhum deploy.
Os seis blocos do benchmark usam até 30 s cada
(FPV limitado a 22 s), além da inicialização.

## Rodada 54 — 23/12/2026, 04h45 BRT — índice de evolução e revisão de publicação

Criado `docs/RESUMO-DE-ACEITE.md`: resumo dos cinco
diferenciais, índice das 54 rodadas, mudanças disponíveis,
candidatas e QA, incluindo as rodadas Aftermovie já
superadas. Referências e critérios de aceite objetivos
consolidados. Conferência automática do índice: cada
rodada tem exatamente uma entrada, sem lacunas.

Verificação independente do GitHub: main segue
8ca2f7bc4e7ebfd33cb1404cb171a0ca4b82796e, PR35 candidata
420be1b4bd21875571e0978997c063923edbd6fe. GitHub Pages
HTML consultado às 04h45, aponta para a revisão main,
SHA256 409c6e42b3d963cf55f6bac6b2a647293ef751d0b09ad113f671ef9ed04816a3
igual ao baseline verificado, sem Aftermovie. Não
foi alterado o renderer, Bridge, site ou PC do Gabriel.

## Rodada 55 — 23/12/2026, 05h15 BRT — compatibilidade do áudio em três frequências

A sincronia das microbatidas não deve depender da
frequência de amostragem selecionada no Windows.
Teste de QA em cinco configurações simuladas,
44,1 kHz mono e estéreo, 48 kHz estéreo, 96 kHz
estéreo e 96 kHz oito canais (sinal nos canais
externos, demais silenciosos). A única substituição
é o endpoint PyAudio/WASAPI; o código de captura,
FFT, MicroRhythm, fusão, relógio e HTTP/SSE é o
Bridge 0.17.1 exato da candidata 420be1b4. Plugin
VirtualDJ de teste apenas GET local; nenhuma placa,
PC do Gabriel ou música real.

**Resultado: 5/5 configurações aprovadas.** Em cada
uma foram detectadas 13/13 notas médias e 13/13
agudas acelerando, média/agudo separados mesmo
em fase oposta quando estéreo. Menor intervalo
de sequência publicado 47,0–48,9 ms, 106 pacotes
por frase observada. Grave/agudo simultâneos
preservados; silêncio PCM, captura que parou e
recuperação aprovados. Zero pacotes de drop
indevido em todas as frases, zero eventos de
drop e zero pulsos nos três segundos depois de
recuperar o sinal. Não é medição de latência visual
ou teste com WASAPI físico/VirtualDJ real.
A opção multicanal não afirma suporte a todos os
dispositivos de som.

Arquivos: `tests/run_synthetic_audio_bridge.py`,
`tests/test_audio_sample_rates.py`, resultado
`docs/qa/r55-audio-summary.json`. Comando:
`python tests/test_audio_sample_rates.py --bridge
<bridge-exato>/festival_bridge.py --out evidence`.
Dependência de teste NumPy; nenhuma modificação
no artefato candidato, no Bridge publicado ou GPU.

## Rodada 56 — 23/12/2026, 05h45 BRT — regressão da interface empacotada

Reexecutados os 28 testes JS em cada versão, diretamente sobre
os bytes de HTML e módulos TikTok dos dois artefatos exatos
do pacote de aceite (candidata 420be1b4 e produção 8ca2f7bc).
Manifesto 12/12 + 10/10 verificado primeiro. Teste de remoção
do Aftermovie adaptado para reconhecer o caminho versionado
do GitHub Pages, além do caminho public/ de desenvolvimento;
os scripts referenciados no HTML original precisam existir.

**Resultado: 28/28 em ambas as versões; 56 execuções aprovadas.**
Recuperação SSE/HTTP, respostas atrasadas e aba oculta, fallback
WebGL/WebGPU, remoção do Aftermovie, eventos/deduplicação TikTok,
limites de slots da plateia e seleção de comentários/presentes.
Os cinco módulos TikTok da candidata e produção são byte a
byte idênticos. Não é novo teste de streaming real nem benchmark
de GPU. Nenhuma alteração no artefato, no código executado
pelo festival publicado ou na RTX.

Reproduzir: `python tests/test_packaged_frontend.py --bundle
<diretorio-do-pacote-extraido> --out evidence`. Resultado
`docs/qa/r56-frontend-summary.json`.

## Rodada 57 — 23/12/2026, 06h15 BRT — controles compatíveis com plugin sem consulta agrupada

A documentação oficial do VirtualDJ confirma a leitura
de posição/ativação do colorFX, loop ativo e tamanho em
batidas, efeitos ativos do deck e volume efetivo após
crossfade. Referência:
https://virtualdj.com/manuals/virtualdj/appendix/vdjscriptverbs.html

O modo agrupado pode não estar disponível em todo plugin.
Novo teste de QA inicia o Bridge 0.17.1 exato, SHA256
f3f44305a29a81acbd98d120e9aba200ae25436696e5ff1f479e765f1802a96e,
com servidor VirtualDJ simulado (somente GET loopback).
O servidor recusa interpolação mas disponibiliza consultas
individuais; teste observa o SSE real, não injeta controles
diretamente na aplicação. Valida quatro fases:
filtro 82,5%, FX e loop 1/4; leitura inválida omitida e
loop desligado sem tamanho fictício; retorno ao neutro;
troca para deck 2, filtro 16%, loop de duas batidas.
Após três erros, a consulta agrupada deixa de ser enviada;
as consultas individuais mantêm a sincronização.

**Resultado: três execuções aprovadas**, 92, 93 e 92
pacotes observados e zero pulsos/eventos de drop indevidos.
A idade máxima dos campos na última amostra foi 530,4 ms,
dentro do limite de 1250 ms. Isso é idade do campo mais
antigo, não latência visual; fallback por consultas
individuais é mais lento que o agrupado e não comanda
microbatidas. Nenhum dispositivo real, VirtualDJ físico,
arquivo de música ou PC do Gabriel usado. Não é prova
de compatibilidade com todos os plugins reais.

Arquivos: `tests/test_control_legacy_fallback.py`,
`docs/qa/r57-legacy-control-summary.json`. Candidata e
publicação intactas; somente branch QA.

## Rodada 58 — 23/12/2026, 08h15 BRT — ciclos musicais sucessivos e proteção de impactos

Três repetições dos cinco estados musicais no palco original
completo, sem atalhos de QA. Artefato 420be1b4, manifesto 12/12.
A prova de integridade funcional em WebGL2 software 640×360
mantém o público e MSAA. Teste em branch isolada
`qa/production-soak-r58`, commit 4f235311.

Duas tentativas com relógio real em rasterizador CPU não
aprovaram todos os impactos: uma completou 1 ciclo, outra 2,
com um frame medido de 4753,6 ms; essa demora ultrapassa o
prazo de validade de eventos (2 s). Não é medição na RTX
nem comprova defeito do detector em tempo real. Preservados
os guards de sincronização e descarte de eventos antigos.

Separado o teste funcional com relógio controlado por leitura
do WASM: um novo pacote avança 0,75 batida a cada leitura;
evento timestamp na primeira entrega, não renovado em
repetições. O modo não mede latência/performance. Resultado
CI 51312846495: **15/15 fases, três drops exatos, zero
drops indevidos ou duplicados**, estados validados no HUD
real, 439 pulseiras, WebGL2/MSAA, escala 1, QA vazio.
Contagem final dos impactos 0,0,1,1,1; 1,1,2,2,2; 2,2,3,3,3.
Amostras de heap JS ~6,23→6,11 MB, DOM 334→339 nós; listeners
97→497 sem coleta de lixo forçada: diagnóstico inconclusivo,
não afirmar vazamento nem ausência dele. Não é prova de 60 FPS
ou de sincronização real.

Evidence: `docs/qa/r58-functional-soak.json`. Teste real-time
preservado, só executar na RTX nativa quando Gabriel voltar.
Nada publicado, nenhum código runtime alterado.

Executar o teste real-time usando o script da branch acima
(`tools/test_led_perf.cjs` daquele commit, não o gate original
do bundle) com `--mode=prod-soak --visible --backend=webgpu
--width=1920 --expected-new=420be1b4bd21875571e0978997c063923edbd6fe
--manifest=qa_release_manifest.json --out=soak-rtx`.
Não incluir --step-clock ou --software no teste real-time.

## Rodada 59 — 23/12/2026, 08h45 BRT — memória e callbacks após coleta

O teste da rodada 58 mostrou crescimento transitório de
listeners do Chromium sem coleta de lixo. Investigação
repetiu os três ciclos funcionais no mesmo artefato exato,
com duas coletas explícitas de lixo do V8 antes de cada
segunda amostra. CI 51318556543, branch QA isolada a29a2eb.

**Resultado: 15/15 fases e 3/3 impactos exatos novamente.**
Listeners pré-coleta: 102, 117, 167, 177.
Pós-coleta: **87, 87, 87, 87**; DOM pós-coleta:
**318, 318, 318, 318**. Heap JS pós-coleta, bytes:
5.525.704, 5.592.400, 5.644.912, 5.651.464
(~+2,3% ao longo de três ciclos); embedder heap
602.224→667.512 bytes. A contagem de listeners não cresceu
após a coleta, evidência de objetos temporários recolhíveis
neste teste, não de vazamento de listeners persistentes.
Amostra curta, sem medir GPU/heap WASM completo;
não demonstra ausência universal de vazamento ou 60 FPS.

Resultado completo: `docs/qa/r59-memory-diagnostic.json`.
`--collect-gc` é somente QA software, não ativar em
benchmark RTX ou uso normal. Nenhum código de produção mudou.


## Rodada 60 — 23/12/2026, 11h45 BRT — mosaico cinético industrial, experimento isolado

**Status:** candidato experimental, não publicado, fora da PR #35.
Referências de linguagem visual: [Nine Inch Nails / Moment Factory](https://momentfactory.com/products/nine-inch-nails-tension-tour-in-festivals)
e [Light Nightclub / Moment Factory](https://momentfactory.com/products/light-nightclub).
Reinterpretação original de uma superfície cinética; não é uma cópia
do show ou do equipamento físico.

Programa 31, Mosaico Cinético: painéis espelhados de aço e cobre,
juntas e fendas móveis, centro escuro em losango, luzes de borda
que percorrem os setores. A abertura reage ao kick e médios,
o brilho dos detalhes aos agudos e hi-hat. Usa o mesmo LED de
128×40, sem novas malhas, passes ou texturas. Somente aparece em
slots específicos dos trechos de construção, alta energia e
groove da estética industrial; não ocupa o drop confirmado
nem muda os programas neutros e das outras estéticas.

A primeira versão foi rejeitada na revisão: as placas pareciam
traços soltos e quase invisíveis ao longe. A segunda versão usa
10×5 placas maiores, faces metálicas dobradas com iluminação
direcional, fendas menores, lábios de cobre mais claros e uma
abertura geométrica central. Região interna do PPM (548×150):
proporção de pixels com pico RGB >=60 passou de 15,12% para
27,33%; >=100, de 13,61% para 22,00%. Pico RGB médio
32,95→49,18. Não é luminância física ou medida de GPU.

**Validação:** CI 51341326530 compilou ambos WebGL2 e WebGPU
com os mesmos patches de produção; testes de contraste,
geometria, sinais e defesa aprovados. CI 51347111233: 5/5
jobs, **31 programas anteriores idênticos byte a byte**, 32
no experimento. Cinco capturas reais Chromium WebGL2 software:
frontal em duas fases, lateral, aérea e xadrez de controle.
Revisão visual comparativa aprovou a segunda versão.
CI 51353416704: **300 combinações de estética, estado e slot**,
seis seleções esperadas do mosaico, hold preservado, resposta
do grid ao áudio com batida fixa e saída no drop confirmado.
Painter isolado: ~0,137–0,188 ms/frame em duas execuções,
sem inferir FPS de GPU.

Revisão experimental: `5860208c36d7cc2ff59e80cfc42b901b05588884`.
Artefato build 17665558467, SHA256
`a35198a473146e86d1d88b6e814ece02cc130a175f5a4f7711d20a06918f5f07`.
Evidência: `docs/qa/r60-visual-evidence.json`.
PR #35 congelada em 420be1b; main permanece 8ca2f7bc.
Validação real na RTX 5060 e VirtualDJ pendente; nenhuma
mudança na versão pública nem no Bridge.


## Rodada 61 — 23/12/2026, 13h45 BRT — pergunta e resposta entre holofotes

**Status:** experimento separado, não publicado, fora da PR #35.
Referências: [Steve Lieberman / CHAUVET](https://chauvetprofessional.com/news/steve-lieberman-inspired-light/),
[Bobby Grey / CHAUVET](https://chauvetprofessional.com/news/bobby-grey-passionate-light/)
e [Defqon.1 / Syncronorm](https://www.syncronorm.com/newsitem/defqon-2026).
A ideia é variar o foco e direção de luz durante uma passagem
musical, deixando os momentos de destaque fazerem contraste.

Na segunda metade de certas frases de 32 batidas, os graves
e a caixa conversam entre bancos espelhados dos moving heads.
A atenção alterna direita/esquerda em cada passagem, com
deslocamento gradual dos alvos para um lado da plateia.
Frases neutras e sinais ambíguos mantêm o equilíbrio original.
O ganho linear dos dois lados soma 2 (não é uma medida de
luz física após tonemapping). Não adiciona malhas, materiais,
lasers, flashes ou cues; não modifica drops confirmados, efeitos
aéreos, blackout, controles ativos do DJ ou presets manuais.

A primeira tentativa, somente intensidade, compilou e passou
nos testes, mas foi rejeitada na revisão de dez capturas por
ser sutil demais. Na segunda, o movimento lateral gradual
dos feixes permite ver a resposta sem um salto abrupto.
O estado protegido retorna imediatamente ao movimento original.

**Validação:** CI 51372749200, quatro testes do modelo e
regressões, compilações WebGL2 e WebGPU. CI 51378906035, 5/5
comparações, dez capturas reais Chromium software 960×540.
O trace opt-in do próprio renderer registrou:
- kick: ganho esquerda 0,7606, direita 1,2394; pan +4,3098;
- caixa: ganho esquerda 1,2987, direita 0,7013; pan −5,3757;
- passagem invertida: esquerda 1,2394, direita 0,7606; pan −4,3098;
- passagem neutra e drop protegido: ganhos 1,0/1,0, pan 0;
  o drop explicitamente desabilitou a coreografia.

Revisão visual confirma mudança angular dos feixes coloridos
com continuidade do palco, tela e lasers. A área luminosa
global nas capturas variou <0,3 ponto percentual entre os pares;
isso é apenas uma comparação de imagens, não medição de FPS
ou consumo/energia gráfica. A animação temporal impede afirmar
identidade pixel a pixel entre capturas. Sem teste de áudio real.

Revisão experimental: `b7fef91ddda29f77d5ed77703d2ff9da1c1b5691`.
Artefato 17679353210, SHA256
`e3a8839ad592a013ecbd81ffa10590a0035649a8a205aaefc6cd0ff83331dc95`.
Evidência: `docs/qa/r61-beam-dialogue-evidence.json`.
A candidata integrada e o site publicado permanecem inalterados.

## Rodada 62 — 23/12/2026, 15h45 BRT — roda de observação ORBIT

**Status:** experimento separado, não publicado, fora da PR #35.
Referências: [EDC Las Vegas / Insomniac](https://www.insomniac.com/magazine/magic-moments-of-edc-las-vegas/),
[Dutch Wheels](https://www.dutchwheels.com/en/ferris-wheels/options),
[High Roller / NYX](https://www.nyxdesign.com/news/nafd4mt02101prph3p11nxmtq3z7vq)
e [High Roller / 4Wall](https://www.4wall.com/portfolio/entry/linq-high-roller-observation-wheel).
A roda existente ganhou um contorno contínuo champanhe, segmentos
externos azul-gelo e acentos que acompanham as cores do show.
Os 144 segmentos existentes passaram a ocupar 84% da distância
entre cabines, com largura de 0,44 no segundo desenho; a posição
foi ajustada para sair da obstrução da estrutura metálica.
O halo usa o toro interno existente, raio menor 0,12 para 0,22.
Raios e vidros quentes das cabines ganham leitura durante a noite.
Mantidos os movimentos, cabines verticais, plataforma, fila,
montagem, número de peças e grupos de materiais.

A primeira versão compilou e melhorou a leitura, mas ainda
parecia discreta demais. A segunda passou na revisão visual
da câmera frontal aberta, aérea, drones e breakdown: halo
identificável sem competir com o palco central.
CI de compilação 51398113826, incluindo dois testes de layout,
regressões, Chromium e builds WebGL2/WebGPU. CI visual
51404048956, 4/4 pares (oito cenas Chromium software a 960×540).
Na região anular de 3.649 pixels da roda, vista frontal aberta,
a média do maior canal RGB de cada pixel foi 32,81 no baseline,
40,77 na v1 e 80,79 na v2; pixels com canal >=160: 222, 287, 1.092.
Métrica de legibilidade da imagem, não de luminância física,
GPU ou FPS; a animação pode alterar pixels entre capturas.
Revisão experimental: `fb49c21bdfa44a5370096639ea4c1e56ac558fc9`.
Artefato 17689203995, SHA256
`ee8ab6f47fe82e8f978ce33465b7c0de8212e7badd46c54fc5eff1c6d90ca9cd`.
Evidência: `docs/qa/r62-wheel-evidence.json`.
A candidata integrada e o site publicado permanecem inalterados.

## Rodada 63 — 23/12/2026, 16h45 BRT — iluminação arquitetural ORBITAL

**Status:** experimento separado, não publicado, fora da PR #35.
Referências: [Skyline AURORA](https://skylineattractions.com/aurora/),
[Tamlite ICON](https://tamlite.co.uk/case-study/icon-rollercoaster-blackpool-pleasure-beach/)
e [Ride Entertainment/KCL](https://rideentertainment.com/lighting-systems/).
A montanha-russa frontal existente recebe iluminação azul-gelo
nos trilhos, com inserções quentes, marquesina e filetes maiores
nos carrinhos. Os 180 pontos de luz já existentes passam a
ocupar 82% da corda entre amostras, seguindo a orientação real
dos trilhos, inclusive a junção da estação. Sem adicionar
peças, materiais, entidades, ou alterar os trilhos, o percurso
dos carros, a estação, fila ou a segunda montanha-russa.
É iluminação fixa, não um efeito de luz perseguindo o trem.

CI 51410662650: regressões, Chromium SSE e builds WebGL2/WebGPU.
CI 51416314246: 5/5 comparações, dez capturas reais em Chromium
software 960×540, três vistas aproximadas (incluindo o loop
e breakdown), frontal aberta e aérea. O arco do trilho e a
entrada iluminada ficaram reconhecíveis; o palco continua central.
Assinatura de pixels ciano na região do arco (10.716 pixels)
12→445 nas três vistas próximas; na estação (27.060 pixels),
330→1.198, 288→887 e 323→1.199. Métrica de legibilidade RGB,
não medição de luz física, GPU ou FPS. Partes escondidas e a
trajetória inteira dos carrinhos não foram observadas.
Revisão experimental: `24059ad2f17bf4d9c27bf6e4716f66fc7bfae500`.
Artefato 17697036150, SHA256
`2b4790abdd89b8351df4243466410daead0d7f2f43ab23cd9c35386990935f39`.
Evidência: `docs/qa/r63-coaster-evidence.json`.
A candidata integrada e o site publicado permanecem inalterados.

## Rodada 64 — 23/12/2026, 19h19 BRT — rastro de luz do trem ORBITAL

**Status:** experimento separado, baseado na rodada 63, fora da PR #35.
Referência: [Ride Entertainment / KCL](https://rideentertainment.com/lighting-systems/).
Seis setores dividem as lâmpadas ciano existentes dos trilhos,
mantendo as inserções âmbar, carros e estação. Um rastro de
champanhe segue a posição normalizada real do trem, com cauda
mais longa que a frente e força modulada pela energia musical.
Atualização a 10 Hz, 12 níveis, sem escrita de material quando
o nível permanece igual. Seis grupos estáticos adicionais,
sem novas peças nem mudanças de mecânica ou drops.

A v1 confirmou a posição, porém escurecia o trilho fora do
rastro e tinha contraste insuficiente. A v2 mantém o azul-gelo
da rodada 63 como base e interpola para champanhe. A cena
aproximada e aérea mostram o movimento cromático, a estação
e o palco preservados.
CI 51434009225: quatro testes do modelo e regressões, Chromium
SSE, builds WebGL2/WebGPU. CI visual 51439588343: 5/5 pares,
dez renderizações Chromium software 960×540, 62 amostras
de posição e níveis validadas pelo próprio WASM. Exemplo:
trem partindo da estação, fase 0,024, níveis [8,0,0,0,0,8];
no loop, fase 0,558, níveis [0,0,6,10,0,0]. Em breakdown
a força diminui. Nenhuma medição de FPS RTX nem aceite ao vivo
deste experimento; necessita validar os seis grupos extras.
Revisão experimental: `974841383aa7ee6d24f3d3509482c31bdb1b3d76`.
Artefato 17707210117, SHA256
`37f08d794ce3848e6bbc2d05e6538d3e16853498ad1f4aeb17424e00396d3e89`.
Evidência: `docs/qa/r64-coaster-chase-evidence.json`.
Candidata integrada e site publicado permanecem inalterados.

## Rodada 65 — 23/12/2026, 19h45 BRT — o festival volta a ser protagonista

**Status:** correção solicitada por Gabriel, compilada e aprovada
em QA funcional; falta aceite RTX da nova revisão, sem deploy.
O diretor anterior podia armar uma tomada da cabine de 16 batidas
a cada alteração dos metadados do deck; a alternância de faixas
podia gerar vários closes. A direção agora consome a oportunidade
de close uma vez, só em trechos adequados, e exige 48 batidas
desde o último close e ausência do DJ nos três cortes recentes.
Close automático retorna ao plano aberto em oito batidas,
ou até dez se a fronteira de compasso não for observada.
Quando o plano atual é detalhe e o grupo musical permite,
o próximo favorece a visão geral (plateia, palco, aérea).
Não modifica enquadramento manual, trajeto FPV, proteção de
fogos, drones ou impacto confirmado; não altera efeitos, geometria
ou qualidade gráfica.

CI 51449441419: modelo testou 8.192 escolhas de planos,
regressões, Chromium SSE e WebGL2/WebGPU. CI 51451174095
observou tomadas reais nas duas versões, mas ambos os jobs
atingiram o limite de tempo de software antes de completar a
duração arbitrária de 180 batidas de fixture. A revisão de QA
51454637930 concluiu o objetivo funcional: oito cortes reais
no WASM, 4 planos de visão geral, dois closes completos
de 8 batidas cada, ambos seguidos imediatamente da seleção de
visão geral. Separação dos dois closes: 53 batidas do relógio
de câmera. A abertura de plano selecionada usa interpolação;
a última captura foi feita ainda durante a transição.
A versão anterior teve três closes no trecho parcial, sem
o novo limite; o registro usa batidas da fixture e não permite
comparação direta em segundos com o novo relógio de câmera.
QA acelerado em WebGL2 software, 480×270; não é benchmark.
No PC a revisão foi materializada e verificada (12 arquivos),
mas a janela ficou oculta durante 49 s; a amostra não mediu FPS.

Revisão: `5a5961fefa5b8d0f34d13d2855ce5a8d0e4abcae`.
Artefato 17712238363, SHA256
`ac10de30fc2aff109e64dcd1ad5d16d5c45d5a2d21053720b72c0e1c12e692a1`.
Evidência: `docs/qa/r65-camera-overview-evidence.json`.
A PR #35 anterior e o site público permanecem inalterados.

## Rodada 66 — 23/12/2026, 20h45 BRT — aviso WebGPU recuperável

**Status:** experimento separado da candidata R65; QA de navegador aprovado, sem deploy.
No modo WebGPU explícito, uma parada temporária podia deixar o aviso de
travamento permanentemente visível mesmo após o retorno dos quadros.
O aviso mantém ID único; um heartbeat real do HUD o remove e rearma
a detecção. A recuperação automática em modo não forçado conserva a
regra anterior de fallback único. Pausas de aba oculta continuam excluídas.
Não é uma otimização de FPS nem correção do driver; é uma correção da
interface e do ciclo de vigilância. Nenhum renderer ou efeito alterado.

CI [51461451065](https://github.com/GabrielGLF/festival-simulator/actions/runs/51461451065),
job 159027567394: Chromium real com heartbeat e relógio simulados confirmou
aviso durante parada, remoção após retomada, segundo ciclo sem duplicação,
aba oculta e retomada. Passaram também recuperação SSE/HTTP, ausência de
Aftermovie, quatro testes de retenção de revisão, epoch de visibilidade e
28 testes JavaScript. Revisão `9c15df7962024c4f0ab549265ed40f7f2a4ba7e5`.
Não mediu a RTX nem uma falha real de GPU. O site e a candidata R65
permanecem congelados até o aceite nativo.

## Rodada 67 — 23/12/2026, 21h15 BRT — chafarizes cenográficos

**Status:** experimento aprovado em QA visual e compilação, separado da candidata R65; sem deploy.
Referências: [Tomorrowland Consciencia](https://www.tomorrowland.com/article/tomorrowland-belgium-2026-mainstage-reveal/),
[WET, Fountains of Bellagio](https://prod.wetdesign.com/creations/the-fountains-of-bellagio).
Dois chafarizes no entorno do festival tinham cone translúcido grande,
segmentos retos e lâmpada flutuante. O experimento substitui cada cone
por uma coroa de seis jatos curvos, e os oito arcos externos passam a
nascer na taça e cair no reservatório inferior. A altura da coroa sobe
conforme a energia da música e baixa suavemente no silêncio, mantendo
ambas as pontas ancoradas na taça. Sem novas luzes, materiais ou entidades
de desenho; reutiliza o batch estático e a entidade do cone por fonte.
Mantém palco, telão, lasers, efeitos e direção R65. Câmeras QA específicas
foram adicionadas apenas para inspecionar a fonte, não como novos planos
do show. Arquivos: src/park.rs, src/park/fountains.rs, src/fountain_motion.rs,
src/light.rs, tests/test_show_models.sh e workflow do experimento.
Modelo de referência em Python confirmou extremos 5,13→1,58 m, pico
6,99 m, ganho de energia 1,247 e repouso 0,432 após 90 frames cada.
Cinco testes Rust, regressões, Chromium SSE/HTTP e builds WebGL2/WebGPU
passaram na CI 51471390579. Artefato 17720753221, SHA256
`5fd19ba08a1d0721fa30cd573fd0852018b8ec918dac617d5e8ba333d2cf9bbc`.
Revisão v1 `fa2010e05e4eb979ea43d434c1019de5f41e4edd`.
CI visual 51471634104: quatro pares em Chromium WebGL2 software 960×540,
12 atualizações de HUD, com oito capturas efetivas e arquivos verificados.
O stock foi compilado de R65 com somente as duas câmeras QA idênticas.
A comparação confirmou a remoção do cone, a continuidade dos jatos,
a redução da coroa no breakdown e a presença discreta no quadro aéreo.
A v1 ainda tinha reservatório inferior quase preto e água parecida
com tubos de luz branca; a tomada próxima também tinha oclusão por
uma estrutura cenográfica existente. A revisão foi refinada antes do aceite.

**V2 (21h45 BRT):** textura 128×128 de água em azul-petróleo, ondulações
sutis e brilhos perto da área de queda dos jatos, sobre os dois níveis
existentes de cada fonte. Uma textura e um grupo estático opaco extras;
sem iluminação dinâmica ou passes de quadro adicionais. Jatos com tom
mais suave e menos saturação branca. Modelo de referência: canal azul
36–80 (variação 44). Seis testes Rust, regressões e builds dual passaram
na CI 51476017220; artefato 17722179656, SHA256
`0897051cacfff7bb3da8f3e2a8b933a22642657f790339e9025d0bdd0ab5456a`.
Revisão `0858c3ba3e25e9d1ec455efb1c19b4469215441a`.
CI 51476098914, quatro pares v1/v2 aprovados em smoke visual. As oito
capturas foram revisadas: a água agora possui ondulação visível e o plano
aéreo permanece legível. A piscina ainda ficou escura demais no plano
amplo. Em uma ROI descritiva elíptica (2693 pixels, centro 615/426),
pixels com azul >12 passaram de 164 para 493; p90 de 0 para 26,
mas a mediana ainda foi zero. ROI medida depois da inspeção, não gate.

**V3 (22h15 BRT):** ajuste somente nos valores da textura para vencer o
tonemapping escuro. Mantém ondulações, malhas, entidades, materiais e
animação iguais à v2; base azul de 0,14 → 0,245 com limite testado,
mais legível sem transformar a piscina em área branca. Revisão
`040578ac01ab3c38053a2558b57adcfaede09931`, CI 51480636390 aprovada,
artefato 17724922594, SHA256
`f7f3ca39ae93baa7c1ebce4c7ce22378e6c58811dbe59763e9efa39e23455bfa`.
CI visual 51480694883: 2/2 pares (close e amplo), quatro capturas,
arquivos verificados. A mesma ROI no par v2/v3 mostrou mediana de azul
0→59, p90 26→79, contagem >12 de 494→2689/2693, pico 170→174.
A superfície azul-petróleo e a leitura das ondulações preservaram o
palco como foco, sem estourar o brilho. V3 escolhida para eventual
integração, apenas experimento independente; não mede FPS nativo.
Evidência: `docs/qa/r67-fountain-evidence.json`.
Sem medição RTX ou publicação.

## Rodada 68 — 23/12/2026, 22h47 BRT — estresse de câmera em mudanças musicais

**Status:** QA independente aprovado, sem alteração da candidata R65.
O pedido de Gabriel para que a câmera mostre o festival, em vez de
permanecer na cabine, exige testar além do groove constante da rodada 65.
Duas cenas sintéticas alimentam o WASM exato: buildup prolongado com
metadados alternando a cada oito batidas, e sequência breakdown → buildup
→ drop confirmado → high energy → groove. O teste exige variedade de
planos, intervalo de 48 batidas entre closes, ausência de cabine nos três
cortes anteriores, retorno amplo no buildup e limite de duração.
Também verifica nenhuma confirmação falsa no primeiro caso e uma única
confirmação na sequência mista. Captura trace real do diretor e HUD, a
480×270 em WebGL2 software, relógio funcional acelerado; não é medição
RTX nem áudio real, e nenhum material musical protegido é necessário.
Verificação local `node --check` e seis casos do gate passaram. CI
51485471313: dois testes reais em Chromium software aprovados. No buildup,
oito cortes, quatro gerais, close completo de oito batidas retornou ao
plano 12 (frontal aberto); outro close começou 48 batidas após o primeiro,
mas não completou antes do fim da amostra. Nenhum drop falso. Na sequência
mista, sete cortes registrados, três gerais, o close de oito batidas
retornou ao plano 5 (aérea ampla), e exatamente um impacto confirmado.
Todos os cinco estados musicais foram vistos. O relógio de fixture e o
do diretor não são diretamente intercambiáveis; as durações usam o trace
real do diretor. As duas capturas e JSON foram verificados pelos SHA256
dos artefatos. Evidência: `docs/qa/r68-camera-stress-evidence.json`. Arquivos
`tools/test_camera_stress_r68.cjs` e workflow de QA. Candidata testada
`5a5961fefa5b8d0f34d13d2855ce5a8d0e4abcae`, revisão QA
`02016394899b70dc2ced720fce09093f35d145f2`.

## Rodada 69 — 23/12/2026, 23h17 BRT — Asas de Mercúrio no telão

**Status:** V3 aprovada na revisão artística do palco em software; experimento separado da candidata R65.
Baseado na R60 aprovada (32 temas), acrescenta o programa 32,
33º no total. Referências: [Anyma Sphere, Oscar Gonzalez Diez](https://oscargonzalezdiez.com/project/anymasphere)
e [Alok Alive, André Mattos](https://ma77os.com/project/alok-alive), pela
concepção de escultura digital, movimento propagado e iluminação da arte;
não reproduz personagens, animações ou áudio desses espetáculos.
O emblema é uma peça simétrica de metal dobrado, com quatro fitas por
lado, ápice central facetado e espaço negativo. A abertura segue a frase;
grave respira as lâminas, médios e vocal modulam a abertura, agudos e
hat realçam a borda. Reflexos prateados e ciano com acentos quentes,
sem preencher todo o telão. Cálculo por coluna reutiliza o grid e o
painel existentes, sem material, textura, malha ou passe de GPU novo.
Selecionado apenas no caráter melódico, em high/groove e 1 a cada 5
slots; não força visual no drop, silêncio ou mudança de faixa.
Modelo de referência em Python estimou 40,6–42,4% de cobertura nos sete
instantes; três testes Rust e 250 casos do diretor de telão previstos.
Arquivos src/led_mercury.rs, src/main.rs, tools/qa_led_layout.py,
tests/test_show_models.sh e workflow experimental. Revisão
`cc000cbde508c3d5414c3847c8b12c8aa01e6fab` sobre R60
`5860208c36d7cc2ff59e80cfc42b901b05588884`.
CI 51490052426 aprovada: três testes Rust específicos, 4/250 casos de
seleção esperados aprovados, regressões, Chromium SSE/HTTP, WebGL2 e
WebGPU. Painter + expansão de LED 0,345 ms/quadro no programa 32,
média dos ciclos 0,292 ms/quadro (CPU do CI, não benchmark nativo).
Artefato 17729896285, SHA256
`7f6ad8f40e308b92b4d16c6f303bfaa1b8963d7f1f4b3a4f386b4ccbc45bf159`.
QA 51494141962: 5/5 tarefas aprovadas, 32 PPMs anteriores idênticos
byte a byte e cinco capturas reais no Chromium software (frontal, outra
fase, lateral, aérea e controle). A silhueta simétrica ficou legível em
todas as câmeras, mas a luz do painel transformou as lâminas metálicas
em uma massa prateada quase branca, sem profundidade. V1 não aceita
artisticamente. V2 usa reentrâncias azul-escuras em cada lâmina, bevel
mais restrito, reflexos ciano e dourado menos intensos e gemas facetadas
com contraste; preserva a silhueta, animação e o restante do show.
Revisão V2 `506087b0f5a64a5e0b6226d98b582c2c85099533`, CI
51498717804 aprovada, com regressões, WebGL2/WebGPU e verificação
Chromium. Painter e expansão dos LEDs: 0,286 ms/quadro no novo tema,
0,267 ms/quadro em média nos ciclos (CPU do CI, não FPS real).
Artefato 17733366127, SHA256 `23036bb3acd04eb6b2a21af40fcddbc455ad21e9082adbc1e42910de3c83250d`.
QA visual exata V2, CI 51502932170, aprovada 5/5: 32 temas anteriores
permanecem byte a byte idênticos. A V2 de fato recuperou a cor e o
relevo; no plano amplo ficou mais escura do que o ideal. Comparação
descritiva da região da asa esquerda, nas capturas redimensionadas:
frontal, cromaticidade mediana 11→31 e pixels quase brancos 273→2;
aérea, 14→34 e 83→0. V3 aumenta apenas os valores do novo tema em
38%, sem alterar o restante do palco, para um meio-termo entre as
versões, revisão `704dd67f962da05e8ce4f4ee782009eb329d2ab1`; CI 51507365801 aprovada, testes e ambos backends WebGL2/WebGPU;
0,187 ms/quadro no novo tema e 0,167 ms/quadro nos ciclos musicais
(CPU do CI, sujeito a variação, não desempenho RTX). Artefato
17736870263 SHA256 `a1f636b461c18d15c8536e94388170bc50aa2e57a15f8d8cd29727044f279803`.
QA visual V3 CI 51511553474 aprovada 5/5. Os 32 temas anteriores
continuam byte a byte idênticos; revisão de quatro enquadramentos
em três versões, 15 capturas mais comparações do painter. V3 escolhida:
reflexos ciano/prateados e quentes legíveis sem lavar a escultura.
Na mesma região frontal, p90 de luminância V1/V2/V3 = 172/126,4/141,6;
chroma mediano 11/31/31; pixels quase brancos 273/2/20. Na aérea,
p90 159/124,7/136,6; chroma 14/34/33; quase brancos 83/0/5.
A V3 melhora leitura distante e mantém relevo, sem custo extra de GPU
em recursos ou passes. Teste em Chromium software, não FPS RTX.
Evidência das três versões em `docs/qa/r69-mercury-evidence.json`.
A revisão artística está concluída. Faltam integração futura e
validação nativa. Nenhuma publicação.

## Rodada 70 — 24/12/2026, 02h17 BRT — prévia integrada dos emblemas e recuperação

**Status:** QA funcional e visual integrado aprovado, não substitui R65.
As melhorias independentes R60 (Mosaico Cinético), R69 V3 (Asas de
Mercúrio) e R66 (aviso WebGPU que some após recuperação) passam a
coexistir em uma prévia separada com a direção R65 e os cinco recursos
aprovados. Comparação de três arquivos que poderiam conflitar mostrou
que src/main.rs, tests/test_show_models.sh e tools/qa_led_layout.py
eram idênticos entre R51 e R66; o conjunto aprovado de temas foi
aplicado sem sobrescrever câmera, luzes ou watchdog. Não há Aftermovie,
Floating Sky, alteração de resolução ou mudança da captura de áudio.
A R65 permanece congelada para o aceite RTX prioritário. A prévia
`a1c91611fa8f2e45c286956948cb0a827d17e6f3` usa R66 como base,
CI 51516188112 aprovada: ambos os backends, testes Rust, JS, Bridge,
watchdog (travamento, recuperação e rearmamento), SSE e HTTP.
Artefato 17740272301, SHA256 `4c6afb14e496d7166931674ee85f36b46d01d196330f1396474b817d5edb94c8`.
No CI, o painter do novo tema custou 0,283 ms/quadro e os ciclos em
média 0,265 ms/quadro (CPU, não FPS nativo). Gate funcional
CI 51520292185 aprovado 6/6: os 31 temas originais da R65 e os 33
revisados na R69 produziram PPMs idênticos byte a byte. Cinco capturas
no artefato integrado, frontal e aérea dos temas novos e close da
cabine, foram revisadas; HUD confirmou render, TikTok e ausência de
Aftermovie. O diretor real no Chromium software, 480×270, repetiu
o buildup (8 cortes, 4 gerais, close de 8 batidas, próximo close após
48 batidas, amostra encerrou antes de sua saída; zero drops) e o caso
misto (7 cortes, 3 gerais, close de 8 batidas retornou para aérea,
um drop confirmado e cinco estados). Em 960×540 as cenas exibiram
as mesmas artes revisadas sem perder enquadramento. Não é FPS RTX.
Arquivos e SHA256 em `docs/qa/r70-integrated-evidence.json`.
Evidência de escopo em `docs/qa/R70-INTEGRATED-PREVIEW.md` na prévia.
Não foi publicado.

## Rodada 71 — 24/12/2026, 03h17 BRT — integrar as atrações do entorno

**Status:** QA integrado das atrações aprovado. R65 permanece prioritária.
A partir da R70 aprovada em QA, inclui a roda ORBIT R62 V2, trilhos
e portal ORBITAL R63 mais o rastro champanhe ligado à posição do trem
R64 V2, e os chafarizes ornamentais R67 V3. As três melhorias já foram
revisadas isoladamente; é necessário conferir o conjunto. Comparação
confirmou que ferris.rs, park.rs e park/coaster.rs no R70 eram iguais à
R51; light.rs no R70 é idêntico ao R65, então o ajuste de vista QA dos
chafarizes não altera a direção normal. A única sobreposição em park.rs
foi combinada precisamente: registro do módulo coaster_chase e sistema
após animate_park, com sistema dos chafarizes preservado. Testes dos
três modelos adicionados sem remover os testes anteriores. Mantém as
mesmas atrações e trilho, sem aumentar a quantidade de peças da roda ou
trilho; seis grupos estáticos do rastro e um lote opaco do espelho
d'água serão avaliados futuramente na RTX. Sem mudança do palco, áudio,
resolução ou Aftermovie/Floating Sky.
Revisão `46bb30d2a804ceadf1703598d66eff7aa550de1e` sobre R70. CI 51525022462
aprovada: os três modelos adicionados, demais regressões, watchdog
real, Bridge e builds WebGL2/WebGPU. Artefato 17744740699, SHA256
`8d2b144fd3636d864542450fca9c26bef1fba230672daa05e08e1d430cb01e35`.
QA em três workflows (51529304265 roda, 51529304168 trilho,
51529304242 fontes), seis pares de cenas; roda e trilho usam R70 de
controle, fontes usam R67 V3 já aprovada para manter a mesma câmera QA.
Os seis pares de cenas passaram nos 3 workflows e foram revisados.
A roda mantém o halo iluminado sem competir com o palco: no ROI
anular do plano geral, pico RGB médio 33,14→80,12 e pixels >=160
231→1.081 (medidas descritivas da captura). O trilho e entrada ciano
aparecem claramente. Trace real do WASM: 25 amostras em duas posições,
close fase 0→0,02215, último nível [8,0,0,0,0,8]; loop fase
0,52→0,55823, último nível [0,0,6,10,0,0]. O espelho d'água R67
preservou exatamente, no ROI elíptico aplicado aos dois quadros,
mediana azul59, p90 79, pico174 (2697 px); as outras atrações aparecem
no fundo sem esconder as fontes. Evidência `docs/qa/r71-midway-evidence.json`.
Aprovação visual/funcional em software, não desempenho nativo. Não publicado.

## Rodada 72 — 24/12/2026, 04h17 BRT — diálogo musical dos feixes na prévia integrada

**Status:** QA funcional e visual integrado aprovado; R65 prioritária intacta.
A prévia R71 passa a incluir R61 V2: resposta alternada dos moving heads
entre kick e snare com conservação do orçamento de intensidade do par,
pan suavizado e prioridades de drops, pyro, cenas especiais e controles
DJ mantidas. A integração de light.rs foi feita por merge de três vias
(R51 comum, R71 atual e R61 V2), sem conflitos; a diferença contra R71
é estritamente módulo de diálogo, estado local, gate, trace opt-in e
multiplicadores de pan/ganho. Direção de câmera e vista QA das fontes
permanecem. Testes do modelo incluídos sem retirar os anteriores.
Revisão `f1328085d8e3889ae516352797365faf87ee7f39`, CI 51534162414 aprovada,
modelos, regressões, ambos backends, watchdog real e Bridge.
Artefato 17747481913 SHA256 `fa4366e015a3d56e58e239dc52b701a7c20dbcb952e3486c1cc022621b8e55af`.
QA CI 51538629072 e 51538629065 aprovada 7/7. Dez capturas reais
pareadas revisadas: a resposta espacial dos moving heads permanece
perceptível no kick, snare e reverso, e drop protegido não muda.
Trace: kick +0,2394 pan +4,3098; snare −0,2985 pan −5,3729;
reverso −0,2394 pan −4,3098. Somas dos pares = 2 dentro da tolerância;
neutro e drop ficam 1/1 e pan zero, drop desabilita o diálogo.
Diretor no WASM: buildup 8 cortes, 4 gerais, close 8 beats, outro
close começa 48 beats depois (fim da amostra antes da saída), zero
falsos drops; misto 7 cortes, 3 gerais, close 8 beats retorna à aérea,
cinco estados musicais e um impacto confirmado. Evidência
`docs/qa/r72-integrated-light-evidence.json`. QA software, nenhum FPS
nativo.
Não publicado.

## Rodada 73 — 24/12/2026, 05h17 BRT — pacote de aceite consolidado

**Status:** checkpoint portátil validado, pronto para o próximo teste nativo.
O pacote Festival-Aceite-R73.zip contém o baseline publicado exato,
R65 prioritária e prévia R72 acumulada em diretórios separados, os
três harnesses de teste nativo, script passivo Bridge 0.17.1,
manifesto SHA256 e instruções. Os dois artefatos novos tiveram seus
SHA256 originais validados antes da extração; baseline 10 arquivos,
R65 12, R72 12, todos passaram no verificador sem abrir Chrome.
Os três harnesses passaram nos seis casos de autoteste cada. O ZIP
final contém 48 entradas, 55.790.567 bytes, SHA256
`a86484d7c7e19236fcf23f5c8784c6f58b83430c18138632d5f108eda4849fdb`.
Cada entrada verificada com manifesto próprio, ZIP íntegro e checkpoint
salvo na biblioteca privada. Não inclui telemetria real, áudio, música,
metadados de faixas ou credenciais. Não instala ou executa Bridge por
conta própria. O aceite R65 continua primeiro; o da R72 é separado e
opcional, sem substituir o build prioritário. Faltam a janela de
primeiro plano e o aceite real do VirtualDJ/RTX. Sem deploy.

## Rodada 74 — 24/12/2026, 05h45 BRT — estabilidade integrada em ciclos consecutivos

**Status:** comparação funcional 2/2 aprovada, diagnóstico adicional de memória em andamento na R75.
Para não acumular efeitos visuais antes da validação em hardware,
comparar o build R65 prioritário com a prévia R72 completa na rota
normal do festival, com três ciclos de estados musicais (groove,
buildup com previsão não confirmada, drop real, high energy e breakdown).
Cada build deve passar as 15 fases com três impactos distintos, zero
falsos e duplicados. O relógio de teste avança apenas ao consumir o
pacote pelo WASM, como R58; a coleta de memória JavaScript/DOM e duas
GC explícitas por amostra reutilizam a R59. WebGL2 software 640×360,
sem modo QA de simplificação de cena: não é benchmark de FPS, memória
GPU ou latência real. O manifesto dos builds exatos deriva do pacote
R73, 12 arquivos por build. QA isolado `d397f2c3860280fcd24afd30c121fd71bf8afa96`,
CI 51548365443: ambos builds aprovados, cada um com 15 fases/3
impactos únicos e zero falsos ou duplicados. No pós-GC, nó DOM
permanece em 318 nos quatro pontos de ambos. A heap JS da R65
foi 5.527.596→5.651.636 bytes; R72 5.530.372→5.656.680 bytes.
Listeners R65 87/87/87/87 e R72 87/87/87/92. Heap do embedder na
última amostra R72 916.088 bytes contra 691.968 R65. A diferença
isolada de cinco listeners e heap do embedder não demonstra vazamento;
a R75 amplia a observação para seis ciclos e três amostras estabilizadas.
Artefatos e dados em `docs/qa/r74-comparative-soak.json`.
Sem alteração runtime, sem publicação.

## Rodada 75 — 24/12/2026, 06h15 BRT — ampliar diagnóstico pós-GC

**Status:** diagnóstico ampliado 2/2 aprovado, sem alteração em R65 ou R72.
A R74 teve ambos os resultados funcionais aprovados, mas o último
ponto da R72 mostrou cinco listeners além do valor pós-coleta inicial.
Amostra isolada não permite afirmar vazamento. Repetir nos mesmos dois
artefatos a comparação em seis ciclos (30 fases, seis impactos únicos)
e, ao final, três amostras adicionais separadas por nova atualização
real do HUD no breakdown, duas coletas explícitas por amostra. O
objetivo é distinguir variação transitória de uma tendência crescente,
não forçar um resultado aprovado. QA `a0e00efad830174a6950259989523c6adc3a3697`, CI
51553411784 aprovada 2/2. Ambas completaram 30 fases, seis impactos
únicos, zero falsos/duplicados e três amostras estabilizadas no breakdown.
Pós-GC: a R65 manteve 87 listeners; R72 apresentou 92 apenas no ciclo
3 e retornou a 87 a partir do ciclo 4, inclusive nos últimos três
pontos. DOM permaneceu 318 nós nos dez pontos de ambas. As heaps JS
nos três pontos estabilizados foram 5.662.484 / 5.662.168 / 5.661.984
(R65) e 5.668.148 / 5.667.876 / 5.667.584 bytes (R72). A diferença
final é 5.600 bytes. Embedder final 781.824 vs 789.928 bytes. Isso
favorece a interpretação de retenção transitória de wrappers, não
mostra crescimento persistente dos listeners ou DOM na amostra;
não prova ausência de vazamento em qualquer sessão. Evidência
`docs/qa/r75-settled-soak.json`. Relógio funcional e software 640×360,
sem benchmark de latência, FPS ou memória GPU. Nenhuma publicação.

## Rodada 76 — 24/12/2026, 06h45 BRT — preservar os seis tipos de fogos de artifício

**Status:** QA de preservação 2/2 aprovado; qualidade por fase será revisada na R77.
Gabriel pediu fogos variados e realistas, e as atrações e luzes integradas
não podem reduzir o destaque da pirotecnia. Comparar o build prioritário
R65 e a prévia R72, seis tipos existentes (peônia, crisântemo, salgueiro,
palmeira, cometa e cascata) em enquadramento frontal aberto. Captura do
WASM real em modo QA de desenho, idade fixa (cometa 0,65; demais 2,2),
Chromium software 960×540. Cada build tem manifesto validado e gate
de diversidade de imagem; a análise visual confere se as seis formas
permanecem legíveis no céu e sem obstrução adicional. Não confundir
captura forçada com timing musical real nem desempenho RTX.
QA `f8420b52b9b785bb438264255375e54b5156716b`, CI 51558470926, dois jobs. Nenhuma alteração
no palco, áudio, efeitos existentes ou deploy.

CI 51558470926 concluída, 2/2. Os dois ZIPs foram verificados por SHA256
e as doze capturas comparadas visualmente. O céu e os efeitos aparecem
praticamente iguais nos dois builds; a roda iluminada da R72 não obstrui
as formas. Região superior (960×180): desvio absoluto médio de RGB
de 0,383–0,987 em 255 níveis, entre 0,1233% e 0,3021% de pixels com
diferença >20 em algum canal. Crisântemo, salgueiro, palmeira e cascata
são reconhecíveis nessa fase. A peônia está perto da extinção e o
cometa ainda atrás da estrutura na idade escolhida: não é aceite
estético completo desses dois efeitos. Evidência `docs/qa/r76-fireworks.json`.
Sem alteração runtime ou publicação.

## Rodada 77 — 24/12/2026, 07h15 BRT — visibilidade da pirotecnia durante a animação

**Status:** revisão visual concluída, 2/2; refinamento de peônia na R78.
A R76 confirmou preservação da cena, mas capturou peônia e cometa
em fases de pouca visibilidade. Revisar dois instantes da peônia
(1,4 e 1,7), dois do cometa (1,2 e 1,55), salgueiro (3,0) e cascata
(2,85), nos planos frontal aberto (12) e aéreo (5) do exato R72.
Inspecionar as formas no céu e a relação com o palco, em vez de
concluir pela diversidade de hashes. Capturas virtuais forçadas no
WebGL2 software 960×540; não teste musical, RTX ou de timing real.
QA `c0854852b18999fd16fd5b795e5452bc80cf3041`, CI 51563541889.
Nenhuma publicação. A R65 prioritária permanece congelada.

CI 51563541889 aprovada 2/2, arquivos conferidos por SHA256. Doze
capturas revisadas. Cometa está bem legível nas duas câmeras em
1,2 e 1,55, formando leques dourados que emergem atrás do palco;
a captura de 0,65 era simplesmente precoce. Salgueiro mantém
rastros visíveis em 3,0 e cascata mostra as brasas finais. Peônia
é reconhecível mas os pontos coloridos perdem contraste rapidamente
no céu, principalmente no frontal em 1,7; é oportunidade concreta
de melhorar a apresentação sem adicionar partículas. A câmera aérea
corta parte da altura em picos, o plano 12 aberto complementa.
Evidência `docs/qa/r77-firework-visibility.json`. Sem deploy.

## Rodada 78 — 24/12/2026, 07h45 BRT — peônia de joias luminosas

**Status:** compilação e QA visual 4/4 aprovados em software.
A peônia colorida deve parecer uma coroa esférica de brasas brilhantes,
não uma versão apagada do crisântemo. Aumentamos o ponto luminoso
do sprite, suavizamos sua saturação interna e prolongamos a fase em
que a cor é legível, terminando em pequenas brasas quentes. Mantidos
caminhos virtuais, malha, número de elementos e outros cinco estilos;
sem geometria/material/textura adicional. Teste de modelo verifica
legibilidade do alpha em duas fases, índices únicos dentro da malha
e extinção final. A comparação visual do artefato real foi aprovada; ainda sem aceite nativo ou publicação.
Branch `experiment/peony-beads-r78`, revisão `56b22f2d9b60f019931b462b3ad1225090ff147e`,
CI 51568406579. A R65 prioritária permanece congelada.

CI 51568406579 concluída com sucesso, incluindo modelos, regressões
JS, Chromium SSE/HTTP e builds WebGL2 e WebGPU. Artefato 17760144478,
SHA256 `4a2374c7dc8ccffebb180478eeeba209d0f3f594d80626950ab520c22ab44558`,
18.821.891 bytes, 12 arquivos conferidos. HTML e cinco módulos TikTok
idênticos à R72. Comparação isolada CI 51573325400, revisão QA
`bb1911c0792a82d28cdbf556f80679819e05ab35`: dois builds exatos,
duas câmeras, três fases da peônia, extinção final e cometa de
controle. São 20 capturas reais em software WebGL2, 960×540.
Sem alegação de FPS nativo, sem deploy.

CI 51573325400 aprovada 4/4; os quatro ZIPs verificados e as vinte
capturas revisadas. A R78 apresenta pontos de luz coloridos mais
legíveis em 1,7 e 2,2 e flash inicial ligeiramente mais claro, sem
perder desenho, nem criar halos dominantes sobre o palco. Em 3,4
a extinção volta ao mesmo fundo, e o cometa de controle permanece
visualmente equivalente. Nas regiões laterais do céu, as amostras
quentes brilhantes passam de 97→138 e 99→131 no frontal; no aéreo,
310→346 e 318→353 (idades 1,7/2,2). É métrica de pixels da imagem,
não número de partículas ou prova de latência. Em 1,4 parte do
vermelho fica mais branco, coerente com o flash inicial. Evidência
`docs/qa/r78-peony-comparison.json`. R78 aprovada como prévia
isolada, não publicada, requer validação RTX.

## Rodada 79 — 24/12/2026, 08h45 BRT — regressão de controles e áudio no caminho real

**Status:** QA funcional 2/2 aprovado, sem alteração do runtime.
Antes de acumular mais recursos, comparar R65 prioritária com R78.
Renderer WASM via rota normal, pacotes artificiais no relógio funcional
já usado na R74. Treze fases com filtro baixo/alto, loop de 1/4,
FX, sobreposição de decks, dados ausentes, vencidos, deck incorreto
e recuperação dos controles e espectro. Cada fase exige HUD novo
e depois novo HUD estabilizado, sem drop falso. Por fim, um impacto
sintético confirmado com controles ativos deve gerar exatamente um
drop. Chromium WebGL2 software 640×360, não teste de VirtualDJ real,
latência ou FPS. QA `1ae8eb20156a9490fa2c8a38bcc7f39fad9726ad`,
CI 51578191991. R65 permanece congelada; nenhum deploy.

CI 51578191991 concluída 2/2. ZIPs conferidos por SHA256. Ambas
versões aceitaram controles válidos, ignoraram controles nulos,
vencidos e do deck incorreto, trataram espectro vencido/nulo sem
invalidar os controles e recuperaram ambos depois. Cada uma teve
13 transições em GROOVE com zero drops, e exatamente um após
o impacto confirmado. R65 e R78 usaram a rota normal, escala 1
e MSAA, WebGL2 software; o relógio foi funcional, não real.
Evidência `docs/qa/r79-live-control-contract.json`. Não comprova
reação de cada luz, desempenho RTX ou conexão com VirtualDJ real.
Sem publicação.

## Rodada 80 — 24/12/2026, 09h15 BRT — trilhas de microbatidas no telão

**Status:** grid, compilação e QA visual 4/4 aprovados em software.
Gabriel quer que ataques rápidos de médios e agudos sejam tão
perceptíveis quanto as batidas graves. Refinamos a camada de
acentos do telão: rápidas sequências ganham uma linha com núcleo
mais definido, duas bordas suaves e um pequeno aumento de extensão,
somente nas laterais do painel, sem interromper o programa central.
Graves e ataques lentos mantêm exatamente a pintura anterior.
Sem partículas, materiais ou passes adicionais, com limite de
cinco amostras por coluna e região lateral protegida. O gate do
drop confirmado permanece inalterado. Testes host com a pintura
anterior como controle, 300 combinações de banda, lado, idade
e intervalo; nove pares de imagens do grid de teste. O pacote
será avaliado no palco real antes de aceitar.
Branch `experiment/micro-led-rails-r80`, revisão
`e1786d6734551bb8ec8a50445f8c0612afa102a8`, CI 51583040317.
Nenhum FPS ou sincronização real validado; nenhuma publicação.

CI 51583040317 aprovada, incluindo testes host e versão WebGL2/WebGPU.
Artefato 17768155426, SHA256
`599e383a72eda1b156bed917faacbe30715800892bbdae872a28db69a5c87c82`
(18.822.095 bytes, 12 arquivos conferidos), HTML, módulos TikTok e
ambos JS gerados idênticos à R78. Os nove pares PPM renderizados
pelo modelo exato foram revistos. Mids rápidos alteraram 208/189
pixels em 43/68 ms; agudos 208/188, com centro intacto (colunas
42–85). Nenhuma diferença em graves ou gaps de 190 ms, conforme
proposto. A diferença é discreta, sem ofuscar conteúdo. CI
51587825711, QA `9bf81bff7d1ccf963daf28c377ff943fa7559a58`,
comparará R78/R80 em quatro jobs, câmeras 0/12 e telão holográfico
28, cinco condições do pacote sintético com HUD fresco: neutro,
médio rápido, agudo rápido/lento, áudio expirado. Sem força de
estado musical, sem claim de latency/FPS. Evidência parcial
`docs/qa/r80-micro-led-grid.json`. Nenhum deploy.

A execução visual 51587825711 falhou nos quatro jobs antes de abrir
Chromium: faltava registrar o modo micro-led-visual na lista de
modos permitidos do próprio harness. Manifestos 12/12 aprovados.
Corrigido somente o harness, sem relaxar os critérios nem alterar
qualquer build. Revisão QA `61bc9018c1070b72a832fa61e6ddcd68ae705e3f`,
nova CI 51592459375. A aprovação do grid permanece válida; a aceitação
visual no palco continua pendente.

Reteste CI 51592459375 concluído 4/4. Quatro ZIPs verificados e
vinte capturas comparadas. Todos os HUDs confirmaram áudio novo
nas quatro fases válidas e recusaram o áudio vencido; zero drops
em todas as 20 fases. O recorte do telão frontal mostra as trilhas
violeta e azul nas bordas com leve reforço sem bloquear o cristal
central. No geral aberto a diferença é pequena; não é um efeito
hero nem prova de sincronização real. A R80 funciona como detalhe
de leitura do painel, não substitui os lasers. Evidência
`docs/qa/r80-micro-led-visual.json`. R80 aprovada em software, sem
aceite RTX ou publicação. 

## Rodada 81 — 24/12/2026, 10h45 BRT — microacentos ópticos nas torres

**Status:** compilação e QA de render 4/4 aprovados em software.
As microbatidas de médios/agudos já ocupam quatro slots das torres,
mas o perfil de feixe suave perde definição longe da câmera.
Para os ataques rápidos em passagens ordinárias, a geometria
virtual permanece ancorada e reta, usando o perfil óptico existente
de raio com maior definição ao longo do percurso. Pequeno reforço
de intensidade e largura; a duração, cor, alvo e número de slots
continuam iguais. Graves, intervalos lentos, drop, assinatura,
hold/blackout e capítulo de fogos conservam o perfil anterior.
Sem novos emissores, passes ou partículas. Modelo puro com 303
combinações e diagnóstico QA da contagem de micro-raios.
Branch `experiment/micro-tower-rails-r81`, revisão
`8183dc4cd25accafd2138b2b3890713d56848ea6`, CI 51597680754.
Não é teste de música real ou FPS; a comparação do render será
feita antes de aceitar. Nenhum deploy.

CI 51597680754 concluída com sucesso. Artefato 17771984509,
SHA256 `630716ac097d8f7148234b37162010ee5b7e027fd704b4494f73c24f3b3ce8ad`,
18.826.086 bytes, 12 arquivos conferidos. As 18 imagens PPM do
telão são byte a byte iguais à R80. Módulos TikTok preservados.
QA `49a14fe330fa801fd0c86489d7a5b1e1915b4c54`, CI 51602548023,
quatro jobs R80/R81 nas câmeras 0/12: neutro, médios e agudos
rápidos, graves rápidos, agudos lentos, captura vencida e drop
confirmado. Exige contagem de até quatro micro-raios, nenhuma
curva, perfil rail somente nos casos rápidos de médios/agudos
da R81, nenhum drop falso e um único impacto final. Capturas
reais do render software 960×540; temporização funcional.
Sem RTX/latência real, sem publicação.

CI 51602548023 concluída 4/4. Quatro ZIPs verificados e 28
capturas revisadas. R80/R81 registram três micro-raios em todos
os casos ativos (médios/agudos rápidos, graves rápidos e agudos
lentos), nenhum no neutro, áudio vencido ou impacto protegido.
Somente R81 apresenta três raios com perfil rail para médios e
agudos rápidos nas duas câmeras; zero nos demais casos. Curvas
zero e exatamente um drop confirmado, nenhum falso. Nas imagens
os raios violeta e azul agora ficam perceptivelmente mais
definidos à distância, sem aumentar a contagem de emissores
nem cobrir o telão. A assinatura do drop permanece intacta.
Evidência `docs/qa/r81-micro-tower-visual.json`. Aprovação
de software, sem teste RTX ou publicação.

## Rodada 82 — 24/12/2026, 11h45 BRT — confirmação no backend WebGPU

**Status:** diagnóstico concluído; gate WebGPU software não aprovado.
A R81 foi aprovada no WebGL2, mas o caminho prioritário da RTX
é WebGPU. Antes de ampliar a cena, repetir a contagem dos
micro-raios, validade do áudio e drop protegido com os artefatos
exatos R65 e R81, backend WebGPU software do Chromium em 640×360,
câmera frontal. Os sete casos são os mesmos da R81; não se
trata de teste de FPS, GPU NVIDIA nem de áudio ao vivo.
QA `afd55ddd1f3ea3c59cd52eee76537bb3e83f6c14`, CI 51607623118.
R65 permanece prioritária; sem deploy.

CI 51607623118: os dois manifestos passaram e o Chromium informou
WebGPU por SwiftShader; ambos atingiram o primeiro HUD. Entretanto,
R65 e R81 excederam o prazo de 120 s para o primeiro HUD musical
neutro e diagnóstico de luz atualizado. Não há captura ou trace
suficiente para concluir se a limitação está no software GPU,
na atualização musical ou no script. Não é uma regressão
específica da R81 demonstrada. Novo teste reduz apenas a resolução
de diagnóstico de 640×360 para 480×270 e grava auditoria inicial
e estado do HUD, iluminação, contador de pacotes e visibilidade
se houver timeout, sem alterar os critérios de aceite.
Revisão QA `e10d0aab9f17863048ec459c2c443f8603a59d87`,
CI 51612510227. Nenhuma alteração no runtime ou publicação.

CI 51612510227 não chegou ao Chromium: o próprio harness exige
largura mínima de 640 pixels; o valor 480 foi rejeitado após os
manifestos passarem. Mantido o limite original e restaurada a
resolução 640×360, com as novas capturas de diagnóstico intactas.
Revisão QA `f25ad29c0d9cac303351bfe26d64dc55eb217b36`,
CI 51617547190. Sem alteração de runtime, nenhum aceite adicional
ou deploy.

CI 51617547190 concluiu os dois diagnósticos. Os arquivos foram
verificados por SHA256. R65 e R81 identificaram SwiftShader com
fallback=true, renderizador CPU, 640×360, MSAA, janela visível e
focada. Ambas tiveram primeiro HUD e iluminação, mas na fase neutra
permaneceram exatamente no primeiro HUD e contador seq=1, beat=4.
A mensagem de recuperação WebGPU apareceu em ambos. Isso documenta
travamento do ciclo de renderização neste ambiente de software,
não uma regressão exclusiva de R81, nem desempenho/resultado
na RTX 5060. O consumidor dos pacotes não avançou, logo os sete
casos não foram concluídos. Evidência `docs/qa/r82-webgpu-diagnostic.json`.
Sem insistir no mesmo ambiente, sem alteração de runtime ou deploy.

## Rodada 83 — 24/12/2026, 13h15 BRT — preservar a prévia R81

**Status:** checkpoint portátil verificado e salvo.
A prévia experimental R81 (R72 + fogos R78 + micro LED R80 + torres
R81) continua separada da R65 prioritária. O artefato original do
build 51597680754 foi novamente obtido e validado por SHA256; seus
12 arquivos conferidos com o manifesto, revisão exata preservada.
Criado suplemento Festival-Previa-R81-Aceite.zip com ZIP original,
manifesto, instruções de recuperação e diagnóstico sintético de
WebGPU. Quatro entradas, 18.692.595 bytes, SHA256
`b9df5bab0982cfb0c43f5c2207276c3a5d7fc34da2403792b08ed36ff7770927`.
Integridade e conteúdo verificados e salvo na biblioteca privada.
Não contém música, áudio, telemetria real ou credenciais; não
instala/roda nada. O pacote R73 continua a base de aceite; R81
não substitui candidato R65. Nenhuma publicação.

## Rodada 84 — 24/12/2026, 13h45 BRT — panorâmica do recinto

**Status:** V1 funcional e V2 visual aprovada em software.
A câmera contemplativa 11 anterior cortava parte da roda ORBIT,
a estação do trem e o limite frontal da multidão em 16:9.
A referência é o panorama de Tomorrowland visto da Home of Amare
(https://press.belgium.tomorrowland.com/the-world-flies-to-tomorrowland-with-brussels-airlines)
e os pontos de vista amplos da EDC
(https://www.insomniac.com/magazine/magic-moments-of-edc-las-vegas/).
Reenquadramento apenas da tomada aérea já existente: deslocamento
de (18,54,116) para (8,50,110), alvo (0,14,-22). A perspectiva
de 56 graus, índice, duração, drift e seleção musical permanecem.
O palco ainda ocupa mais de 32% da largura prevista; projeção
matemática prévia mostrou palco, plateia, roda, estação, trilho
e foguete em quadro, com margem. Teste Rust verifica 202 poses
ao longo do movimento (inclui drift), a margem e o recorte anterior.
Nenhuma câmera adicional, recurso gráfico, modo ou mudança em
FPV, drop, fogos, telão ou Bridge. Arquivos src/light.rs,
src/camera_panorama.rs, tests/test_show_models.sh e workflow isolado.
Branch `experiment/festival-panorama-r84`, revisão
`0cb69bfa459b82fdde82d3bb76b60fba8684cd4f`, derivada da R81.
Só se aprova depois de render real comparativo; desempenho na
RTX e publicação continuam pendentes. R65 prioritária intacta.

CI 51627671075 concluída com sucesso (modelos, contratos,
testes JS/SSE e compilação WebGL2/WebGPU). Artefato 17785638688,
18.614.559 bytes, SHA256
`3cb5e4c31d93122c09cd6ed548b5f095e1f29962fd5000e3055e04c195cf78fa`.
ZIP e 12 arquivos verificados. HTML, helper QA e cinco módulos
TikTok idênticos à R81. Cálculo independente em 202 poses e
2.020 pontos: limite normalizado máximo 0,737, largura mínima
do palco 35,07% do quadro. Isso prova enquadramento geométrico,
não visibilidade de pixels ou desempenho. QA de render real
em execução: revisão `7a2e728ff253c954a7b80cccdfa2f53f5da5e1c0`,
CI 51632510522, versões exatas R81/R84 em Chromium WebGL2
software 960×540, duas cenas na aérea 11 (breakdown/groove)
e controle frontal 0. Confere estados, nome da tomada, zero
drops falsos, captura e auditoria de backend. Sem FPS real ou
música, sem publicação.

CI 51632510522 passou 2/2; seis capturas verificadas por SHA.
Os HUDs confirmam as duas câmeras, os estados previstos e zero
drops em todos os casos. Na V1 o parque, a roda inteira, os
pórticos e a avenida lateral aparecem muito melhor, porém o
buraco negro original fica cortado no topo e sobra muito
chão escuro. O frontal de controle manteve a composição
(diferença média absoluta de apenas 1,01 em 255 níveis RGB;
não é pixel-idêntico, pois a simulação continua). Evidência
`docs/qa/r84-panorama-v1.json`. Não aceito a primeira
composição como final: a V2 abaixa ligeiramente a câmera e
eleva o alvo, inclui o céu original e mantém o recinto.
Novo trajeto (14,44,120) a (5,40,114), alvo (0,35,-22).
Testes geométricos incorporam extremos do disco e silhueta
do buraco negro; antigo recorte é controle negativo.
Apenas constantes/contrato de projeção em src/camera_panorama.rs;
mesma câmera 11 e proteção das demais. Revisão
`5d8bb19828cbfd08bc0da293ecdaf551f048a9ca`, CI 51637229755.
A compilação V2 passou; a revisão visual final foi concluída no encerramento.

## Complemento da rodada 65 — 24/12/2026, 15h00 BRT — aceite nativo da direção

Gabriel voltou ao PC e autorizou retomar a validação. Artefato
R65 exato `5a5961fefa5b8d0f34d13d2855ce5a8d0e4abcae` e baseline
`8ca2f7bc4e7ebfd33cb1404cb171a0ca4b82796e`: manifestos
12/12 e 10/10. Chrome isolado, WebGPU NVIDIA Blackwell sem fallback,
dispositivo RTX 5060 confirmado, 1920×1080 nativo, MSAA,
plateia cheia, rota normal sem QA. Janela visível e focada
durante todo o teste. Reprodução local de 30 segundos de
telemetria anteriormente observada no Bridge, sem reproduzir
música nem transferir os pacotes do PC. 1.800 frames, 59,9992
FPS, p95/p99 16,8 ms, zero intervalos >50 ms; engine 508
amostras, 59,155 FPS, p95 18,3 ms, p99 20,1 ms, nenhum watchdog
ou tarefa longa. Todas as 508 amostras com PCM e controle
válidos na reprodução; DROP/GROOVE/BREAKDOWN. Seis entradas
de câmera: frontal monumental, cabine ombro, aérea ampla,
pista de celulares, pista de celulares com estética melódica
e frontal aberto. Aceite do teste nativo de direção/replay
aprovado; não equivale a música ao vivo nesta sessão.
VirtualDJ e Bridge estavam fechados; solicitado abrir e
tocar música para terminar validação ao vivo. Sem deploy.

## Complemento da rodada 65 — 24/12/2026, 15h15 BRT — integração real ao vivo

VirtualDJ e Bridge 0.16.0 normais ativos. R65 exata em rota
normal, 1080p nativo, RTX 5060 WebGPU Blackwell, MSAA, 30 s
de música real já tocando. 118/118 HUDs reais e PCM válido;
sem controls novos (versão anterior), todos visíveis.
rAF 1.740 frames/30.000,4 ms = 57,999 FPS, p95 16,8 ms,
p99 33,4 ms, zero intervalos >50 ms, sem watchdog. Engine
39,59 FPS estimados nas 118 amostras e p95 23 ms: gate
nativo completo não aprovado. A música variou (breakdown,
buildup, groove); 7 câmeras, apenas 15/118 amostras close DJ.
Janela inicialmente sem foco e carga concorrente de GPU
(5.275 MiB alocados após teste), sem concluir causa exclusiva.
Compatibilidade funcional do Bridge 0.16 confirmada.

Bridge 0.17.1 exato (SHA256 f3f44305a29a81acbd98d120e9aba200ae25436696e5ff1f479e765f1802a96e)
iniciado em porta separada 5002, sem atualização/instalação,
sem parar Bridge 0.16 nem tocar comandos VirtualDJ. GET
passivo por 30,02 s: 883/883 pacotes vdj+audio, PCM válido,
idade p95 31 ms, intervalo p95 47 ms; microacentos distintos
55 graves, 43 médios, 51 agudos. Controles válidos; filtro
0,5, loop/FX desligados e mix 1,0 constantes (não testou a
mudança deles nesta passagem), idade de controle p95 575,3 ms,
zero campo inválido. O harness redirecionou somente loopback
5001→5002 para o artefato exato R65, sem editar binários.
51 amostras reais, 49 PCM e 49 controles válidos; porém a
janela ficou oculta em vários períodos (intervalo de 34 s),
invalidando o desempenho. Não é medida confiável de FPS
nativo ao vivo. Processo temporário identificado e encerrado;
Bridge original 0.16 continua conectado e com áudio. Aguardar
um minuto de janela em primeiro plano antes da decisão de
publicação. Nenhuma alteração no áudio, instalação ou site.

## Rodada 85 — 24/12/2026, 15h22 BRT — gate de aceite ao vivo acionado na janela

**Status:** ferramenta de QA concluída, sem alteração no runtime.
A medição agora só começa após clique do usuário e dois segundos
com foco e PCM/controle reais. Eventos de blur/ocultação invalidam
a sessão mesmo quando as amostras do HUD parecem visíveis. Prazo
do processo anfitrião impede que rAF suspenso simule um teste completo.
Exige amostras distintas do engine, duração, cobertura de áudio e
controle, rAF, engine e watchdog. Rota e módulos exatos preservados,
redirecionamento apenas de teste para porta isolada do Bridge.
CI 51643128498 passou 13 casos, inclusive simulação de ocultação/retorno
e blur/focus. Branch `qa/user-armed-live-gate-r85`, revisão
`3b1ea40a7b464f35e1cdbc028fcd02637aee206d`.
Não executado no PC nem incorporado à interface do festival.

## Encerramento e consolidação — 24/12/2026, 15h23 BRT

Gabriel pediu explicitamente parar a melhoria contínua, entregar a
documentação e publicar tudo. O ciclo automático foi desativado.
As alterações integradas de runtime foram reunidas na R84 V2, que
é descendente direto da antiga main. A validação R65 nativa e real
permanece documentada com seus limites; as últimas prévias têm
build, artefatos exatos e QA de software, não garantia de FPS nativo.
A entrega final preserva o histórico, a remoção do Aftermovie,
a exclusão do Floating Sky e a compatibilidade do Bridge anterior.
Não foram adicionados novos efeitos após o encerramento. Para o
deploy final o workflow verifica a identidade do código e reutiliza
o artefato R84 V2 já compilado, com hashes de 12 arquivos.

**Revisão visual final da R84 V2:** CI 51643479042 passou 1/1;
artefato 17791351942 (SHA256
`22a3d13e4b125414c968797bbf14d775c333b82e63f00571750a553146abf3fc`).
Três capturas verificadas na câmera 11 (breakdown/groove) e
frontal de controle. O buraco negro agora aparece inteiro,
bem acima do palco, junto com roda, laterais e plateia; os
estados e tomadas são os previstos, zero drops falsos.
Evidência `docs/qa/r84-panorama-v2.json`. Aprovação de software
da composição final. Os 12 arquivos da release e SHA do
ZIP estão em `docs/qa/r84-final-artifact.json`. O deploy principal
reutiliza esses módulos exatos; nenhuma modificação de cena
após essa validação.

## Publicação final — 24/12/2026, 15h30 BRT

GitHub Actions 51643988878: build/deploy concluídos com sucesso.
O site público respondeu HTTP 200 com a revisão
`efdf06b263e04b5c7e702ca422472cb7702b7842`, e os quatro módulos JS/WASM mais os cinco
módulos TikTok foram conferidos por SHA256 (9/9), idênticos aos
do artefato final R84 V2. Aftermovie ausente do HTML público.
O Bridge 0.17.1 está no repositório; reinício completo do
Bridge normal permite receber a atualização automática.
A [entrega final](ENTREGA-FINAL.md) documenta a verificação
e os limites de medição. Nenhuma mudança de runtime esta entrada.
