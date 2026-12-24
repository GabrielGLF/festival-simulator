# Festival Simulator — entrega final e índice das 85 rodadas

**Encerramento do ciclo contínuo:** 24/12/2026, 15h23 (Brasília), conforme pedido do Gabriel.

Este é o panorama consolidado da versão final. O [diário técnico completo](EVOLUCAO.md) contém a motivação, referências, alterações de código, iterações, evidências e resultados históricos de cada rodada. A numeração inclui experimentos, testes, documentação e a rodada cancelada, não 85 recursos novos.

## Versão final — publicada e verificada

[Confirmação da entrega](ENTREGA-FINAL.md): deploy 51643988878 bem-sucedido, revisão pública `efdf06b263e04b5c7e702ca422472cb7702b7842`, nove ativos idênticos ao artefato aprovado. 

- [Site oficial do festival](https://gabrielglf.github.io/festival-simulator/).
- Código integrado: `5d8bb19828cbfd08bc0da293ecdaf551f048a9ca` (R84 V2), descendente direto da revisão pública anterior, integra todas as melhorias aprovadas dos experimentos e os cinco diferenciais solicitados.
- Build exato: Actions 51637229755, artefato 17790185111. SHA256 do ZIP: `c6520d36593aeec21888533d78d178a9a5e64e5d8f13a12072285ff736868406`. Compilação WebGL2/WebGPU e testes aprovados, incluindo as três capturas finais da panorâmica na CI 51643479042. [Evidência](qa/r84-panorama-v2.json). O deploy reutiliza os quatro módulos JS/WASM exatos e confere o manifesto antes de publicar.
- O único palco original permanece. Aftermovie foi removido integralmente e Floating Sky não foi implementado.
- Bridge 0.17.1 incluído no código-fonte. Bridge 0.16 permanece compatível; para os controles novos, reinicie o Festival Bridge quando quiser atualizar. Não é necessário baixar outro festival.

## O que mudou na prática

| Área | Resultado |
|---|---|
| Direção de câmera | Memória de tomadas, continuidade entre decks, planos gerais frequentes, closes do DJ de 8 batidas com intervalo mínimo de 48, retorno ao palco, prioridade ao céu e proteção do voo FPV. Panorâmica contemplativa reenquadrada para incluir parque, público e céu original. |
| Telão principal | 33 programas no total: 28 anteriores preservados e cinco novos (Holocristal, Saturno 3D, Nó Quântico, Mosaico Cinético e Asas de Mercúrio). Ilusões 3D, transições musicais, legibilidade e trilhas de microacentos nas bordas. |
| Arquitetura | Projeção mapeada das quatro alas, pilares e anéis seguindo motivos do telão sem replicar textos/presentes. Correção de colunas diante da tela e preservação da cenografia celeste. |
| Lasers e feixes | Torres laterais ancoradas, feixes retos, microacentos de médios/agudos com perfil óptico mais legível, alternância entre grupos de holofotes e proteção dos impactos. |
| Plateia | Luz sobre a multidão, silhuetas legíveis, resposta vocal, celulares e pulseiras LED por setores (até 512). |
| Direção musical | Identidades inspiradas em psytrance, techno, progressive e big room, derivadas de características do áudio, não apenas do título/BPM; filtros, loop, FX e transições dos decks quando o Bridge fornecer os dados. |
| Efeitos especiais | Seis tipos de fogos virtuais, contraste com luz, rastros e fumaça, peônia com brasas coloridas mais nítidas e preservação dos drops confirmados. |
| Entorno | Acabamento de alamedas, roda ORBIT iluminada, trilho e estação ORBITAL, rastro sincronizado com a posição real do trem, fontes ornamentais com superfície e jatos que reagem à energia musical. |
| DJ e cabine | Gestos de incentivo e desempenho dos medidores, reações condicionadas ao áudio e controle, contraste e reflexos; sem retirar funcionalidades. |
| Estabilidade | Recuperação de SSE, polling, controle de dados vencidos e falsos drops, aviso WebGPU que desaparece após recuperação, URLs de assets versionadas, testes de regressão e pacotes de aceite. |
| TikTok | Módulos existentes preservados. Integração de comentários e presentes continua a depender da configuração da conexão real. |

As referências incluem [PixMob/AMF](https://www.pixmob.com/projects/amsterdam-music-festival), [Coachella/Disguise](https://www.disguise.one/en/insights/case-study/disguise-helps-put-junior-h-centre-stage-coachella), [Eric Prydz/HOLO](https://www.ericprydz.com/), [EDC](https://www.insomniac.com/magazine/magic-moments-of-edc-las-vegas/) e [Tomorrowland](https://press.belgium.tomorrowland.com/the-world-flies-to-tomorrowland-with-brussels-airlines). As soluções foram adaptadas ao festival original.

## Testes e limites (sem prometer desempenho não medido)

- R65, hardware real, RTX 5060, 1920×1080 nativo, WebGPU NVIDIA Blackwell, MSAA e público completo: replay local de 30 s, **59,999 FPS**, p95 16,8 ms, zero intervalos >50 ms e zero watchdog. Engine 59,155 FPS / p95 18,3 ms. Câmera com tomadas gerais e inserts de DJ.
- R65 com Bridge 0.16.0 real e música tocando: 118/118 HUDs e PCM válido, rAF 57,999 FPS, p95 16,8 ms. As medidas de engine não fecharam o gate completo.
- Bridge 0.17.1 real, separado do Bridge original: **883/883 pacotes válidos**, PCM 100%, p95 de intervalo 47 ms e idade PCM 31 ms; 55, 43 e 51 microacentos distintos em graves, médios e agudos. Controles chegaram válidos, mas permaneceram estáticos nessa amostra; filtro/loop/mix variaram no teste anterior. FX ativo não confirmado.
- A medição gráfica ao vivo usando 0.17.1 foi interrompida por perda de visibilidade, portanto não é FPS válido. As prévias posteriores foram aprovadas principalmente em WebGL2 por software; o WebGPU SwiftShader da nuvem parou também na R65 de referência, não prova regressão de uma delas. **A release inteira não tem garantia medida de 60 FPS em todas as cenas ao vivo.** Gabriel pediu expressamente encerrar a evolução e publicar a integração, sem mais ajustes.
- O Bridge original do PC foi mantido; apenas o processo temporário foi encerrado. A publicação não muda roteamento de áudio ou configurações VirtualDJ.
- [Evidência parcial nativa R51](qa/r51-rtx-live-replay-evidence.json), [direção de câmera](qa/r65-camera-overview-evidence.json), [teste de estresse](qa/r68-camera-stress-evidence.json), [teste combinado](qa/r75-settled-soak.json), [microacentos](qa/r81-micro-tower-visual.json) e [diagnóstico WebGPU](qa/r82-webgpu-diagnostic.json).

## Índice de todas as rodadas

As indicações históricas “publicada” referem-se àquela etapa; a release final inclui todas as mudanças de runtime que foram integradas e preserva as validações/documentos. QA não significa novo recurso em produção. As rodadas 18/27 do Aftermovie foram substituídas pela remoção integral na 35; rodada 34 cancelada.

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
| 32 | direção de câmera com memória editorial | Incluída na release final |
| 33 | movimento de câmera contínuo entre decks | Incluída na release final |
| 34 | cancelada pelo pedido do Gabriel | Cancelada |
| 35 | remoção do Aftermovie | Publicada |
| 36 | pulseiras LED sincronizadas | Incluída na release final |
| 37 | controles VirtualDJ integrados ao show | Incluída na release final |
| 38 | identidade musical adaptativa | Incluída na release final |
| 39 | projeção mapeada do palco | Incluída na release final |
| 40 | três ilusões holográficas 3D | Incluída na release final |
| 41 | smoke visual do artefato real | QA concluído; sem deploy |
| 42 | pulseiras legíveis à distância | Incluída na release final |
| 43 | imagem nas quatro alas | Incluída na release final |
| 44 | identidade de cores por música | Incluída na release final |
| 45 | Bridge até o navegador real | QA concluído; sem deploy |
| 46 | PCM estéreo até os efeitos | QA concluído; sem deploy |
| 47 | troca de fonte não é um drop | Incluída na release final |
| 48 | gate real de performance | QA concluído; sem deploy |
| 49 | revisar os 31 temas no palco real | QA concluído; sem deploy |
| 50 | retirar a obstrução do LED | Incluída na release final |
| 51 | preservar o céu cenográfico dentro do mapeamento | Incluída na release final |
| 52 | validar o Bridge real sem interferir na mixagem | QA concluído; sem deploy |
| 53 | pacote de aceite portátil e verificável | QA concluído; sem deploy |
| 54 | índice de evolução e revisão de publicação | QA concluído; sem deploy |
| 55 | compatibilidade de áudio 44,1/48/96 kHz, mono/estéreo/8 canais | QA concluído; sem deploy |
| 56 | 28 testes JS nos dois artefatos exatos; TikTok preservar módulos | QA concluído; sem deploy |
| 57 | controles DJ via consultas individuais de plugin sem agrupamento | QA concluído; sem deploy |
| 58 | 15 fases e três impactos distintos, relógio funcional; tempo real aguarda RTX | QA funcional concluído; sem deploy |
| 59 | 87 listeners e 318 nós DOM estáveis após coleta em três ciclos | QA concluído; sem deploy |
| 60 | mosaico cinético industrial, 31 temas intactos e 300 casos de seleção | Incluída na release final |
| 61 | diálogo musical entre holofotes, pan suave e drop protegido | Incluída na release final |
| 62 | roda ORBIT, halo e iluminação arquitetural das cabines | Incluída na release final |
| 63 | iluminação arquitetural ORBITAL no trilho, estação e carros | Incluída na release final |
| 64 | rastro champanhe ligado à posição do trem ORBITAL | Incluída na release final |
| 65 | diretor favorece palco e plateia, limita closes do DJ | Incluída na release final |
| 66 | aviso WebGPU desaparece após recuperação e volta a vigiar | Incluída na release final |
| 67 | chafarizes curvos e coroa com resposta à energia musical | Incluída na release final |
| 68 | estresse do diretor com buildup e mudança de estado musical | QA funcional 2/2 aprovado, RTX pendente; sem deploy |
| 69 | Asas de Mercúrio, 33º visual no experimento R60 | Incluída na release final |
| 70 | prévia conjunta: R65, watchdog e dois novos temas R60/R69 | Incluída na release final |
| 71 | prévia conjunta do entorno: roda ORBIT, trilho com rastro e fontes | Incluída na release final |
| 72 | diálogo musical dos moving heads integrado sem alterar a câmera | Incluída na release final |
| 73 | pacote consolidado de aceite R65/R72 e baseline | Verificado; aguarda teste nativo; sem deploy |
| 74 | comparar estabilidade funcional da R65 e da prévia completa R72 | QA funcional 2/2 aprovado; diagnóstico extra de memória R75; sem deploy |
| 75 | ampliar comparação para seis ciclos e amostras pós-GC estabilizadas | QA 2/2 aprovado; 87 listeners estabilizados nas duas versões; sem deploy |
| 76 | revisar visualmente os seis fogos na R65 e R72 | Preservação 2/2; peônia e cometa pedem revisão de fase; sem deploy |
| 77 | verificar visibilidade dos fogos em fases e câmeras distintas | 2/2; cometa legível, peônia pede contraste; sem deploy |
| 78 | peônia com brasas coloridas mais legíveis | Incluída na release final |
| 79 | regressão de validade dos controles e áudio na rota normal | 2/2 aprovado, 14 fases por versão sem drops falsos; sem deploy |

| 80 | trilhas laterais para microbatidas rápidas de médios e agudos | Incluída na release final |

| 81 | microacentos rápidos nas quatro torres com perfil óptico mais definido | Incluída na release final |

| 82 | regressão da iluminação no backend WebGPU | Diagnóstico concluído: SwiftShader travou em ambos; sem aceite WebGPU |

| 83 | checkpoint portátil da prévia R81, suplemento R73 | Verificado e salvo; aguardando hardware; sem deploy |

| 84 | reenquadramento da aérea contemplativa, palco e recinto completos | Incluída na release final |

| 85 | Verificador ao vivo acionado pelo usuário, foco e prazo independentes | QA aprovado; não integra a interface normal |
