# Festival Simulator — resumo da evolução e aceite

**Atualizado:** 23/12/2026, 23h45 (Brasília).

Este resumo separa o que já está no site do que está preparado para
ser testado. O [diário técnico](EVOLUCAO.md) contém todas as mudanças,
referências, resultados e limitações por rodada.

## O que está disponível agora

- Site: [Festival Simulator](https://gabrielglf.github.io/festival-simulator/).
- Revisão pública: `8ca2f7bc4e7ebfd33cb1404cb171a0ca4b82796e`. Verificado
  novamente em 23/12 às 04h45: o HTML público indica essa revisão
  e tem o mesmo SHA256 do baseline arquivado.
- 32 rodadas tiveram publicação histórica (1–31 e 35), incluindo
  otimizações, correções e documentação. Não significa 32 recursos
  visuais ativos: as rodadas 18 e 27 do Aftermovie foram substituídas
  pela remoção integral do recurso na 35.
- Aftermovie foi removido, sem alterar os binários do renderer ou
  o TikTok. Floating Sky nunca foi implementado.
- O palco original segue único. Não há modo alternativo.

## O que está pronto em teste, mas ainda não no site

[Candidata integrada, PR #35](https://github.com/GabrielGLF/festival-simulator/pull/35)
— revisão `420be1b4bd21875571e0978997c063923edbd6fe`.

| Pedido aprovado | Uma diferença visível/funcional | Validação disponível |
|---|---|---|
| 1 — Pulseiras LED | Ondas de luz sobre os próprios punhos de até 512 pessoas, por oito setores. | 439 pulseiras na rota normal do palco. |
| 3 — Projeção mapeada | As quatro asas do palco refletem recortes da arte principal; textos e presentes ficam no telão. | Atlas 128×80, sem novas geometrias; recortes e tipografia testados. |
| 4 — Ilusão 3D | Holocristal, Saturno 3D, Nó Quântico, com perspectiva, sombras e oclusão. | 31 programas renderizados no palco, três novos e 28 originais preservados. |
| 5 — Identidade musical | Paletas e famílias de visuais hipnóticas, industriais, melódicas e monumentais. | Quatro identidades revistas; fallback neutro, sem suposição de gênero por BPM. |
| 6 — Reação ao VirtualDJ | Filtro, loop, FX e transições de dois decks podem influenciar feixes e acentos se o Bridge de fato receber esses dados. | Bridge candidato 0.17.1, protocolo 3; PCM sintético, SSE e WASM testados. VirtualDJ real confirmou filtro, loop e mixagem; FX ainda não observado. |

Referências de direção e efeitos: [PixMob/AMF](https://www.pixmob.com/projects/amsterdam-music-festival),
[Coachella/Disguise](https://www.disguise.one/en/insights/case-study/disguise-helps-put-junior-h-centre-stage-coachella),
[Eric Prydz/HOLO](https://www.ericprydz.com/),
[UNVRS Ibiza/Disguise](https://www.disguise.one/en/insights/case-study/unvrs-ibizas-closing-party-creates-sunrise-spectacular-help-disguise).
Os efeitos foram adaptados ao palco existente, não copiados literalmente.

Também foram melhorados: direção automática das câmeras, continuidade de
movimento entre decks, contraste das pulseiras, cores por estilo,
limpeza visual do telão (as duas colunas ornamentais não ficam mais na
frente da imagem), preservação dos materiais celestes e proteção contra
falsos drops durante troca de fonte de áudio.

## Experimentos separados, além da candidata integrada

Rodada 60, Mosaico Cinético: novo visual industrial do telão,
32º programa no experimento (31 na PR #35 congelada). Cinco
capturas de revisão, 31 visuais anteriores byte a byte iguais
e 300 casos de seleção musical aprovados. A primeira tentativa
foi rejeitada por baixa legibilidade; a segunda ampliou placas,
contraste e profundidade aparente. Não está no site nem na
candidata integrada; depende de teste RTX antes de qualquer
incorporação.

Rodada 61, diálogo de holofotes: alternância musical de banco
esquerdo/direito com movimento gradual em trechos comuns de
energia, sem modificar drops ou lasers. Cinco pares de capturas
e trace do renderer validaram os ganhos e deslocamentos, com
valores neutros no drop e na frase sem efeito. Independente
do mosaico e da PR #35, sem publicação.

Rodada 62, roda ORBIT: halo champanhe contínuo, segmentos
azul-gelo, raios e cabines iluminadas. A v1 foi rejeitada por
baixa leitura; a v2 aprovada em quatro pares de capturas de
software, sem novas peças ou alteração da mecânica da roda.
Experimento independente, ainda sem aceite RTX ou publicação.

Rodada 63, montanha-russa ORBITAL: iluminação arquitetural
do trilho, entrada e carros, mantendo a mecânica e os recursos
existentes. Cinco pares renderizados por software, incluindo
o loop; arco e estação mais legíveis. Experimento independente,
sem aceite RTX ou publicação.

Rodada 64, luz que acompanha o trem: seis setores com rastro
champanhe, leitura real da posição, preservando a base ciano
e a mecânica da rodada 63. Cinco pares e 62 amostras de trace
aprovados em software; experimento não publicado.

Rodada 66, aviso WebGPU recuperável: o aviso deixa de permanecer na tela
após o retorno do HUD, e o detector volta a vigiar. Chromium com heartbeat
simulado passou dois ciclos e pausa de aba oculta. Experimento separado,
sem teste de GPU real ou publicação.

Rodada 67, chafarizes cenográficos: curvas de água com origem e destino
nos reservatórios, coroa suavemente modulada pela música. V1 passou
quatro pares renderizados; revisão visual pediu água legível e jatos
mais suaves. V2 compilou e renderizou quatro pares; a piscina
seguia escura em câmera ampla. V3 de contraste aprovada em dois pares,
mediana azul 0→59 no recorte da piscina. Experimento sem publicação.

**Aceite atual na RTX e VirtualDJ:** [evidência parcial R51](qa/r51-rtx-live-replay-evidence.json).
Teste controlado: mesmo trecho real normalizado, frontal
aérea, baseline 60,00 e candidata 59,63 FPS, p95 de 16,8 ms.
O teste inicial FPV teve uma pausa; o reteste obteve 59,82 FPS.
O Bridge 0.17.1 registrou 5.295 pacotes PCM válidos, controles
de filtro, loop e mixagem; FX permaneceu estável. O teste real
com câmera automática teve variação de FPS, ainda em diagnóstico.
Rodada 65, correção da câmera: prioridade à visão geral do
festival, closes automáticos limitados e intervalo de 48
batidas. QA do WASM confirmou dois closes de oito batidas,
separados por 53 batidas, ambos seguidos de visão geral.
Compilada e verificada, ainda sem aceite RTX da revisão nova.
Rodada 68 também passou em dois cenários de estresse do mesmo WASM:
buildup prolongado e sequência musical mista; dois closes completos
ambos com oito batidas e retorno amplo, nenhum drop falso no buildup
e exatamente um impacto confirmado na sequência mista.

## Aceite objetivo antes da publicação

- Compilação WebGPU e WebGL2: **aprovada** no CI 51264537971.
- Visual e rota normal: **aprovados** no CI 51268853552
  (seis capturas; rota sem parâmetros QA, sem reduzir a plateia).
- Revisão de 31 programas: concluída no CI 51257149818.
  Cinco temas, inclusive os três novos, foram revisitados após a correção.
- Comparação da obstrução: 490 pixels da assinatura de bronze das colunas
  para zero, em seis regiões; confirmado visualmente em cinco temas.
- Integridade: 12/12 arquivos candidata, 10/10 baseline, verificados.
- RTX 5060, 1920×1080 nativo, MSAA e palco completo: **pendente**.
- Captura PCM simulada em 44,1/48/96 kHz e 1/2/8 canais: **5/5** casos, 13/13 notas médias e agudas em cada, sem falso drop.
- VirtualDJ real com Bridge 0.17.1, WASAPI, controles, áudio e resposta
  do festival: **pendente**. Testes sintéticos não substituem essa etapa.

O pacote de aceitação preparado contém as duas revisões exatas e
verificadores locais. ZIP: `Festival-Aceite-R51.zip`, 37.561.973 bytes,
SHA256 `b886e76dd1c83bbbafc2425a3914add5cc8d87166ae8d729a04e5fb001c6a2b9`.

O teste RTX abre sua própria janela Chrome isolada, compara a revisão
atual e candidata e exige os limites do gate. O observador do Bridge
apenas consulta o serviço local e relata sinal, microbatidas e controles
observados. Não toca na mixagem do DJ. Se algum controle não é acionado
durante a amostra, o resultado desse controle é inconclusivo.

## Índice das rodadas

As indicações “publicada” são históricas e podem incluir correções
internas ou ferramentas de teste. “Candidata” quer dizer compilada e
integrada em revisão de teste, não o site público. “QA” é ferramenta,
auditoria ou validação; não acrescenta recurso visual.

| Rodada | Mudança | Estado atual |
|---:|---|---|
| 1 | luz sobre a plateia | Publicada |
| 2 | câmera para o espetáculo aéreo | Publicada |
| 3 | contraste entre fogos e feixes | Publicada |
| 4 | alamedas com acabamento noturno | Publicada |
| 5 | eco musical nos LEDs da arquitetura | Publicada |
| 6 | continuidade de fase dos LEDs | Publicada |
| 7 | atmosfera do céu integrada à narrativa musical | Publicada |
| 8 | rastros de fumaça residual dos fogos | Publicada |
| 9 | dois novos programas de símbolos no telão | Publicada |
| 10 | atrações com movimento natural | Publicada |
| 11 | plateia reage a partes vocais | Publicada |
| 12 | resposta de luz dos celulares | Publicada |
| 13 | direção cromática contínua | Publicada |
| 14 | protocolo de validação visual e desempenho | Publicada |
| 15 | DJ incentiva o público | Publicada |
| 16 | medidores de áudio do mixer | Publicada |
| 17 | reflexo cinematográfico coerente com a câmera | Publicada |
| 18 | aftermovie não perde o drop real | Publicada historicamente; removida pela 35 |
| 19 | validação integrada da cabine e óptica | Publicada |
| 20 | movimento dos feixes sem saltos de fase | Publicada |
| 21 | recuperação do sinal musical SSE | Publicada |
| 22 | cabeças móveis fisicamente coerentes | Publicada |
| 23 | dois novos emblemas no telão | Publicada |
| 24 | polling musical não fica travado | Publicada |
| 25 | direção VJ com troca de temas musical | Publicada |
| 26 | feixes com três camadas espectrais | Publicada |
| 27 | aftermovie sem imagens congeladas | Publicada historicamente; removida pela 35 |
| 28 | leitura da plateia nas câmeras | Publicada |
| 29 | publicação sem quebrar HTML em cache | Publicada |
| 30 | recuperação do WebGPU após falha temporária | Publicada |
| 31 | ajuste fino de exposição e silhuetas da plateia | Publicada |
| 32 | direção de câmera com memória editorial | Candidata; aguarda RTX/VDJ |
| 33 | movimento de câmera contínuo entre decks | Candidata; aguarda RTX/VDJ |
| 34 | cancelada pelo pedido do Gabriel | Cancelada |
| 35 | remoção do Aftermovie | Publicada |
| 36 | pulseiras LED sincronizadas | Candidata; aguarda RTX/VDJ |
| 37 | controles VirtualDJ integrados ao show | Candidata; aguarda RTX/VDJ |
| 38 | identidade musical adaptativa | Candidata; aguarda RTX/VDJ |
| 39 | projeção mapeada do palco | Candidata; aguarda RTX/VDJ |
| 40 | três ilusões holográficas 3D | Candidata; aguarda RTX/VDJ |
| 41 | smoke visual do artefato real | QA concluído; sem deploy |
| 42 | pulseiras legíveis à distância | Candidata; aguarda RTX/VDJ |
| 43 | imagem nas quatro alas | Candidata; aguarda RTX/VDJ |
| 44 | identidade de cores por música | Candidata; aguarda RTX/VDJ |
| 45 | Bridge até o navegador real | QA concluído; sem deploy |
| 46 | PCM estéreo até os efeitos | QA concluído; sem deploy |
| 47 | troca de fonte não é um drop | Candidata; aguarda RTX/VDJ |
| 48 | gate real de performance | QA concluído; sem deploy |
| 49 | revisar os 31 temas no palco real | QA concluído; sem deploy |
| 50 | retirar a obstrução do LED | Candidata; aguarda RTX/VDJ |
| 51 | preservar o céu cenográfico dentro do mapeamento | Candidata; aguarda RTX/VDJ |
| 52 | validar o Bridge real sem interferir na mixagem | QA concluído; sem deploy |
| 53 | pacote de aceite portátil e verificável | QA concluído; sem deploy |
| 54 | índice de evolução e revisão de publicação | QA concluído; sem deploy |
| 55 | compatibilidade de áudio 44,1/48/96 kHz, mono/estéreo/8 canais | QA concluído; sem deploy |
| 56 | 28 testes JS nos dois artefatos exatos; TikTok preservar módulos | QA concluído; sem deploy |
| 57 | controles DJ via consultas individuais de plugin sem agrupamento | QA concluído; sem deploy |
| 58 | 15 fases e três impactos distintos, relógio funcional; tempo real aguarda RTX | QA funcional concluído; sem deploy |
| 59 | 87 listeners e 318 nós DOM estáveis após coleta em três ciclos | QA concluído; sem deploy |
| 60 | mosaico cinético industrial, 31 temas intactos e 300 casos de seleção | Experimento aprovado em QA; não publicado |
| 61 | diálogo musical entre holofotes, pan suave e drop protegido | Experimento aprovado em QA; não publicado |
| 62 | roda ORBIT, halo e iluminação arquitetural das cabines | Experimento aprovado em QA; não publicado |
| 63 | iluminação arquitetural ORBITAL no trilho, estação e carros | Experimento aprovado em QA; não publicado |
| 64 | rastro champanhe ligado à posição do trem ORBITAL | Experimento aprovado em QA; não publicado |
| 65 | diretor favorece palco e plateia, limita closes do DJ | Replay RTX 60 FPS e integração real aprovados; gate gráfico ao vivo inconclusivo por janela oculta; sem publicação |
| 66 | aviso WebGPU desaparece após recuperação e volta a vigiar | Experimento QA de navegador aprovado; não publicado |
| 67 | chafarizes curvos e coroa com resposta à energia musical | V3 aprovada em QA visual; experimento sem deploy |
| 68 | estresse do diretor com buildup e mudança de estado musical | QA funcional 2/2 aprovado, RTX pendente; sem deploy |
| 69 | Asas de Mercúrio, 33º visual no experimento R60 | V3 aprovada visualmente, 32 temas intactos; experimento sem publicação |
| 70 | prévia conjunta: R65, watchdog e dois novos temas R60/R69 | QA integrado 6/6 aprovado, 33 temas exatos; R65 prioritária preservada; sem deploy |
| 71 | prévia conjunta do entorno: roda ORBIT, trilho com rastro e fontes | QA visual integrado 6/6 aprovado; sem deploy |
| 72 | diálogo musical dos moving heads integrado sem alterar a câmera | QA integrado 7/7 aprovado; direção preservada; sem deploy |
| 73 | pacote consolidado de aceite R65/R72 e baseline | Verificado; aguarda teste nativo; sem deploy |
| 74 | comparar estabilidade funcional da R65 e da prévia completa R72 | QA funcional 2/2 aprovado; diagnóstico extra de memória R75; sem deploy |
| 75 | ampliar comparação para seis ciclos e amostras pós-GC estabilizadas | QA 2/2 aprovado; 87 listeners estabilizados nas duas versões; sem deploy |
| 76 | revisar visualmente os seis fogos na R65 e R72 | Preservação 2/2; peônia e cometa pedem revisão de fase; sem deploy |
| 77 | verificar visibilidade dos fogos em fases e câmeras distintas | 2/2; cometa legível, peônia pede contraste; sem deploy |
| 78 | peônia com brasas coloridas mais legíveis | QA visual 4/4 aprovado; experimento não publicado |
| 79 | regressão de validade dos controles e áudio na rota normal | 2/2 aprovado, 14 fases por versão sem drops falsos; sem deploy |

| 80 | trilhas laterais para microbatidas rápidas de médios e agudos | Grid e QA de palco 4/4 aprovados; detalhe sutil; sem deploy |

| 81 | microacentos rápidos nas quatro torres com perfil óptico mais definido | QA 4/4 aprovado; raios rápidos mais legíveis, nenhum drop falso; sem deploy |

| 82 | regressão da iluminação no backend WebGPU | Diagnóstico concluído: SwiftShader travou em ambos; sem aceite WebGPU |

| 83 | checkpoint portátil da prévia R81, suplemento R73 | Verificado e salvo; aguardando hardware; sem deploy |

| 84 | reenquadramento da aérea contemplativa, palco e recinto completos | V1 funcional 2/2; V2 corrige recorte celestial, em compilação; sem deploy |
