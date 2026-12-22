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
run 50981793237 em publicação. Rodada 1 verificada no site público às 02h31 BRT:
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
