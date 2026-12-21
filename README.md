# Show3D — Festival interativo (Rust + Bevy → WebAssembly)

Show virtual de festival open air estilo Tomorrowland (mainstage ao
entardecer/noite) que, nas próximas fases, reagirá à música do Gabriel
no VirtualDJ: público chegando, luzes sincronizadas, hype subindo e
descendo com o set.

**Estado atual: Fase 31 — remodelação completa com prancheta Sculta**
(v0.31.0 preparada localmente, ainda NÃO publicada; site segue
v0.30.0 até o Gabriel aprovar): palco, parque e entorno
remodelados em três frentes paralelas desenhando cada prop na
Sculta (modelador 3D em Rust p/ agentes, GPL-3.0 — só prancheta
de design em `tools/sculta-*/`, nenhum vértice/.glb entra no
jogo) e traduzindo p/ primitivas Batch/meshkit. Frente A
(palco, `src/reference.rs`+`src/mainstage.rs`): torre de truss
com flanges/parafusos/lastro, moldura do telão com gussets/
motores/cabos, cabine DJ detalhada, pilares cósmicos
afunilados, barreira de contenção com grade real e escora,
passarela molhada com guarda-corpo/drenagem. Frente B
(parque, `src/park.rs`): foguete com anéis/rebites/raceway/
RCS/boosters + torre de serviço com plataformas/elevador/
guindaste/braços umbilicais, roda-gigante de aro duplo LED
com cabines e embarque, montanha-russa de trilho duplo com
carrinho/estação, torre de observação, fonte em níveis e
arquibancada. Frente C (entorno, `src/scenery.rs`): delay
towers com scaffold+line array+subs, tendas pavilhão de
bar/merch, mastros floodlight telescópicos com gerador,
gradis mojo com pés/escoras/degrau. Antes, o line array
principal já tinha sido remodelado assim (módulos curvos com
woofers legíveis, −14 draws). Regras do Gabriel conferidas
nas capturas finais `qa/remodelacao-final-*`: palco rígido,
preto de verdade, campo de cor único por momento, telão
full-bleed multicolorido, buraco negro estável coroando sem
tampa, multidão quase preta com celulares discretos, sem
pirâmide e sem dirigível. Wasm local 36.065.747 bytes
(+115.228 sobre a v0.30.0 publicada); draws estimados dentro
dos tetos 800/300 (docs/PERFORMANCE.md §21); FPS real segue
sendo o número do D no PC do Gabriel (RTX 5060).
Fase anterior: **Fase 30 — telão de festival multicolorido**
(pedido do Gabriel: vários formatos/desenhos/animações no telão
de acordo com a batida e várias cores — a referência vermelha
era só referência): 18 programas dotted LED full-bleed
(losango, equalizador, W/onda, anéis/túnel, xadrez, listras,
sol synthwave, radial, constelação, tipografia gigante,
espectro circular, moldura chase, átomo, planeta com anel,
coração pulsante, nota musical, espiral e waveform) rodando
por família de estado com wipe no downbeat, pulso no kick,
avanço no snare/clap, brilho no hi-hat e intensidade por
energia/estado; paleta de 8 cores por preset girando por frase
(Big Room: vermelho, laranja, magenta, roxo, azul, ciano,
verde e dourado), um campo saturado por momento coerente entre
telão, LEDs, feixes, lasers e asas; base LED pontilhada sempre
acesa na cor do campo, sem desenho imposto sobre os outros.
Fase anterior: **Fase 29 — P0 restantes rumo à referência**
(telão central nunca apaga: base LED pontilhada quente + arco +
W laranja compostos sobre os 12 programas e o piloto do
silêncio; passarela molhada fake com streaks verticais
vermelho/branco alinhados às fontes, poças e átomo emissivo no
piso; grades lendo como barricadas reais — trilho maciço com
filete embutido, malha de aço legível, diagonais, pés com
escora e sombra de contato; céu com leque de feixes grossos
brancos/vermelhos nascendo atrás de eclipse maior, disco preto
denso, coroa laranja fina e átomo vermelho; torres/planetas sem
rosa/magenta — nebulosa vermelho profundo; multidão 5.000 em
silhueta preta com rim vermelho leve e celulares discretos.
Site publicado segue v0.29.0 até as aprovações de publicação.)
Fase anterior: **Fase 27 — iteração rumo à referência (material/densidade)**
(críticos multiagente rebaixaram a Fase 26: densidade percebida
~44%, material ~36%, cor/luz ~40%, composição ~52%): densidade
trazida p/ dentro do frame (torres maiores, asas LED anguladas,
segunda fileira de postes/banners, skyline em arcos, catwalk/
fixtures/escadas), multidão 4.300 com primeiro plano humano,
passarela mais larga, névoa em camadas finas, telão com W
estável da referência nas famílias drop/high, câmera hero
recuada, curva de post com meio-tom (lift positivo, ambiente
quente, bloom hierárquico) e metais sem envmap corrigidos.
Quase tudo Batch opaco fundido; transparente líquido +2.
Fase anterior: **Fase 26 — palco cósmico vermelho da referência**
(pedido do Gabriel com imagem-alvo: chegar o mais perto possível
da sensação, comparando prints lado a lado e iterando): novo
módulo `src/reference.rs` com torres laterais de nebulosa
vermelha emolduradas, line arrays curvos, banners verticais com
átomo dourado, postes/floodlights, passarela central de asfalto
molhado com reflexos e símbolo no piso, grades laterais com
filete neon separando a multidão preta densa dos dois lados,
arco luminoso sobre o telão gigante, onda pontilhada em W,
esculturas atômicas douradas, balões ao fundo (sem dirigível),
torres de asa em truss real, rede de string lights e caminhos
de luz até as atrações. Big Room agora mora no vermelho/
laranja/magenta quente (ciano é visita rara), post ganhou
temperatura quente e bloom mais contido, e o diretor ganhou o
plano 17 "hero referencia" sobre a passarela. Densidade por
geometria opaca fundida: ~+35 draws estimados, +1 transparente
(véu fino da passarela), dentro do orçamento 800/300. Fase
anterior: **Fase 25 — telão gigante torre a torre, sem dirigível**
(pedido do Gabriel: "tira esse zepelim ele ficou horrível, e
aumenta a porra do telão, olha essas 2 faixas pretas no palco
que não ta servindo pra nada"): o **dirigível foi removido por
completo** (entidade, animação, material) e o **telão cresceu
de 41,2x18,2 m para 68x21,4 m**, ocupando a largura útil
inteira entre as torres — as duas faixas pretas laterais do
backdrop viraram telão. Conteúdo panorâmico full-bleed nos 12
programas (textura 768x240, matriz 128x40), moldura LED na
borda nova, faixas de tecido laterais fora, espiras
flanqueando o painel. Fase anterior: **Fase 24 — lasers legíveis, névoa/CO2 e flare de câmera**
(pedido do Gabriel: lasers "muito fraquinhos, quase invisível",
sem exagerar; névoa/CO2 p/ o laser atravessar; mais lasers na
estrutura; laser batendo na câmera como em show de verdade):
**30 lasers** (18 no truss + 12 em pares espelhados nas asas,
observatórios, coroas das torres, bases das espiras e chão
lateral em leque p/ cima), núcleo/glow recalibrados p/ a linha
ler de qualquer plano com brilho por estado (groove presente,
buildup acelerando, drop legível sem lavar, breakdown lento),
**haze vertical em cartões + motes de poeira ao longo do
feixe** (o laser acende dentro da névoa), **CO2 de 8 jatos**
com núcleo aditivo aceso na cor do campo (drop, frase com
energia e retorno do silêncio) e **flare óptico momentâneo**
quando um feixe varre a lente da câmera atual — núcleo +
streak anamórfico pela proximidade angular, sem filtro
permanente. Junto: **fogo de verdade de pirotecnia** (não
fogos de artifício) — 11 projetores de chama laranja/amarela
nas laterais e no topo do palco, salva curta só em pico
(drop, retorno de silêncio, clímax de high), com núcleo
brilhante, turbulência, fumaça e luz quente; e **foguete/
dirigível refeitos** (Gabriel: foguete "parece um zepelim",
andando em frames) — foguete esguio com ogiva, boosters,
aletas, textura de painéis e chama em 3 camadas com luz no
entorno, dirigível texturizado com faixa LED lateral e
gôndola com janelas, movimento integrado contínuo sem
degraus. Performance dentro do orçamento: draws gated no
pico, motes/flare/CO2/fogo fundidos em meshes dinâmicos,
cartões de haze no mesh de spots existente. Fase anterior: **Fase 23 —
parque vivo ao redor do festival**
(pedido do Gabriel antes de dormir: "ao redor do festival bem
vivo, montanha russa passando por perto, roda gigante, base de
lançamento de foguetes com eles saindo enquanto rola o festival,
uma verdadeira tomorrowland no espaço"): novo módulo `src/park.rs`
com **montanha-russa nova passando perto** à esquerda (estação na
lateral da pista, lift, queda, loop vertical e bunny hops; trem
de 4 carrinhos com física de energia — acelera descendo, freia
subindo, motor no lift), **roda-gigante monumental** à direita
(aro LED no campo de cor, 12 cabines iluminadas sempre em pé; a
rodinha antiga do main.rs saiu), **base de lançamento** no fundo
esquerdo (plataforma, torre de serviço, tanques, contagem de
luzes e foguete decolando durante o festival com chama, fumaça
radial e subida até virar ponto de luz; drop com contagem
avançada antecipa o lançamento p/ o impacto), **dirigível** em
órbita lenta com faixa LED, passarelas de luzinhas ligando as
atrações, torres de observação com beacon, fontes de luz e
arquibancadas laterais acesas. Tudo nas laterais/fundo p/ os 17
planos do diretor: nada tampa palco, telão, buraco negro ou
drones. LED do parque segue o campo de cor do momento com
brilho contido. Performance: estático fundido por material
(~14 entidades), animados são transforms baratos (~35), zero
entidade por partícula — orçamento do `docs/PERFORMANCE.md`
respeitado. Junto vai a **Fase 22.1** (painel/celulares), que
estava só local. Fase anterior: **Fase 22.1 — painel dos drones corrigido**
(Gabriel: "o painel de drones ta la mas nao funciona", com DROP
formado desmarcado): toda mudança do painel (desmarcar,
adicionar, excluir, restaurar) agora **vale e salva na hora**,
sem depender do botão Aplicar; **Mostrar/frase nova/desenho
formam no céu esquerdo**, fora de trás do painel; desabilitar o
item que está no céu (builtin, frase/desenho dele ou preview)
troca na hora, desabilitar tudo encerra e impede o show
automático, e o custom atual é reancorado pelo nome (o índice
deslocava ao desabilitar/excluir). O JSON do painel só é
parseado quando o seq muda (desenho livre não queima CPU todo
frame) e o estado do show é publicado em
`window.__festivalDroneState` p/ diagnóstico/prova. Junto, os
**celulares da plateia** (plateia preta mantida, ele aprovou):
pontos brancos pequenos e **fixos nas mãos**, variação
individual e onda só de intensidade por banda — sem o lift/
escala que deslocava a massa branca pela pista. Fase
anterior: **Fase 22 — buraco negro estável + painel dos
drones** (pedidos do Gabriel): o buraco negro saiu da sync com a
música — o bloom no kick atrapalhava o visual geral, então ele
virou cenário majestoso e estável: disco/partículas/anel/lente
girando em ritmo próprio lento e constante, brilho contido bem
abaixo do antigo pico de kick/drop (anel de ~15 HDR p/ ~1,6),
sem flare de drop, sem apagar no silêncio, sem pulso de beat e
sem tinte do campo; quem reage à música é o show. E os drones
ganharam **painel de personalização na tecla P**: lista de
frases/desenhos com habilitar/desabilitar individual, campo p/
frase nova (fonte de traço completa A-Z/0-9/pontuação, acentos
normalizados, até 24 caracteres), **desenho livre** em grade
clicável que os drones reproduzem como formação salvável,
excluir criação, restaurar padrão e **Aplicar no show** salvando
em localStorage e valendo na hora sem F5 (persistente entre
sessões); **Mostrar** em qualquer item chama os drones e forma
na hora p/ preview. Desabilitar tudo impede o show automático;
formação atual desabilitada troca na hora. Fase anterior:
**Fase 21 — fill, telão contínuo, multidão Daft Punk e WebGPU
preparado** (Gabriel mediu FPS 38/26,1 ms após a Fase 20: CPU e
draws dentro do orçamento, resto era fill GPU): cortes de
overdraw somando ~2,7 telas/frame (~45% do fill transparente) —
quads da multidão recortados ao suporte alfa, backdrop do
buraco negro só na faixa visível, haze em disco, overlay de
cabinets do telão removido, cull de verso + rgb×2 em cones/
lentes/partículas/drones; luzes clusterizáveis 15→11 com ranges
encurtados e compensação; bloom mip 512→384; MSAA4 mantido.
Entidades: estático do main fundido por material (~2.350
primitivas → ~40 entidades), D esperado ~4.128 → ~1.800.
Correção visual da captura dele: telão como **um painel
contínuo full-bleed** nos 12 programas (sem faixa morta nem
emenda de dois painéis) e multidão no padrão Daft Punk — massa
quase preta em silhueta, rim sutil do campo, celulares como
pontinhos brancos discretos. WebGPU dual-build pronto (feature
no Cargo, loader com sonda + fallback WebGL2, backend no **D**,
`docs/WEBGPU.md` + `tools/deploy-webgpu.yml`): falta o Gabriel
colar o workflow em `.github/workflows/deploy.yml` uma vez
(conector sem permissão de workflows); sem isso o site segue
WebGL2. Fase anterior:
**Fase 20 — fusão até o orçamento de performance**
(docs/PERFORMANCE.md; Gabriel mediu FPS 16/63,2 ms a 1920x945
após a Fase 19, provando que multidão/resolução não eram o
gargalo): transparente aditivo não faz batching no Bevy, então
tudo que brilhava em massa virou mesh dinâmico fundido — buraco
negro 2.640 entidades/2.638 draws -> 24/22 (5 meshes de
partículas + poeira fundida), drones+sparks 880 -> 7 draws,
rig de luz 1.619 entidades/383 materiais/~290-480 draws ->
100/60/~68 (motes, halos, confete e faíscas fundidos, cor de
vértice exata), estático de cenário/mainstage fundido por
material com cull de verso nas camadas planas. Mesma imagem,
mesmas contagens visuais. Diagnóstico **D** agora mostra
entidades visíveis, draws estimados (transparentes separados)
e CPU do update. Luzes reais mantidas em 16: reduzir mudaria a
imagem. Fase anterior: **Fase 19 — multidão impostora, zero NPC 3D**
(o Gabriel mediu 13 FPS no demo e pediu eliminar 100% dos
modelos de pessoa sem esvaziar a pista): ~2.600 silhuetas
procedurais em atlas (8 variantes de corpo, braços erguidos,
celulares, tampo de ombros) como quads cruzados frente+lado+tampo
fundidos em ~63 entidades/draws e ~20 mil triângulos — contra
~5.500 entidades e ~0,76 M de triângulos dos NPCs. Animação por
chunk de fase de beat (pulo pousando no beat, balanço, onda de
celulares varrendo bandas x), chegada por bandas de nível,
braços/celulares como camadas com alfa por estado, primeiro
plano de cabeças grandes com rim do campo e névoa entre
fileiras. Estrutural junto: cap de render de 3,7 Mpx p/ 2,35 Mpx
(HDR+MSAA4+fill aditivo no WebGL2; em 1080p nada muda), bloom
com mip máximo 512 e resolução/DPR reais no diagnóstico **D**.
Fase anterior: **Fase 18 — esculturas vivas + telão de borda a
borda** (correção a partir de capturas reais do PC do Gabriel):
as esculturas do topo ganharam vida — planetas das espiras com
esfera de nebulosa girando, 3 anéis em eixos/velocidades próprios
e lua com rastro orbitando; coroamento armilar e armilares dos
observatórios girando com anéis LED/dourados alternados;
medalhões-compasso girando com pontas LED em sequência; pontos
dos arcos orbitais com ordem crescente (a onda do chase viaja
pelo arco) + cometa com rastro orbitando cada arco; cometas
esculturais flutuando com rastro no campo; constelação com
linhas LED acendendo em sequência no compasso; cristais com
núcleo interno de nebulosa pulsando; materiais dourados/
cenográficos com emissivo baixo p/ não morrerem no preto.
Velocidade orbital e pulso de escala seguem a música (drop
acelera, silêncio desacelera sem congelar, kick pulsa sutil);
estrutura do palco continua rígida. Telão: o conteúdo agora
preenche a área demarcada inteira (41,2×18,2 m) com a moldura
LED na borda do conteúdo — antes a moldura ficava 0,7 m fora e
os programas desenhavam motivos centrais sobre fundo quase
preto; os 12 programas ganharam fundo full-bleed (lattice +
pontos + borda viva) e motivos panorâmicos elípticos, onda com
amplitude de borda a borda e ecos espelhados, tipografia maior.
Letreiros encostando nas bordas dos suportes e overlay das asas
proporcional ao painel. Fase anterior: **Fase 17 — otimização
máxima p/ 60 FPS, sem
diminuir efeitos ou gráficos** (mesma imagem, MSAA4/HDR/bloom/
multidão/drones intactos): medidor de FPS no diagnóstico **D**
(FPS médio, 1% low, frame médio e pior frame dos últimos ~10 s)
p/ medir no PC real; materiais que só emitiam (buraco negro,
drones, telão, asas, LED, blinders, letreiro) viraram `unlit`
com a cor HDR no base_color — saída idêntica sem rodar o loop
PBR das 16 luzes nem amostrar textura 2x nas maiores superfícies;
texturas emissivas mortas removidas de materiais unlit; wasm com
SIMD128 + bulk-memory (`.cargo/config.toml`); CPU: query QA em
cache (sem cruzar p/ JS todo frame), partículas do BH sem
powf/trig duplicado e materiais com epsilon, multidão assentada
sem atan2/curva de entrada, diretor/HUD sem format!/alocação por
frame. WebGPU avaliado: no Bevy 0.20.1 ele substitui o WebGL2
sem fallback no mesmo build — dual-build com loader JS exige
mudar o workflow do Pages, fica p/ fase própria com QA visual.
Fase anterior: **Fase 16 — diretor de câmera cinematográfico**:
a câmera deixou de trocar de ângulo sem intenção e virou direção
de show que lê o futuro do mapa automático da faixa. Repertório
de 17 planos com movimento interno (frontal monumental, laterais
deslizando, órbitas, pista baixa com push-in, crane de revelação,
cabine/letreiro, aéreo contemplativo, pista de celulares, planos
abertos p/ drones). Dramaturgia: buildup/drop próximo desce p/
dentro da multidão e, nos últimos 4 beats, alterna crane voando
p/ pousar a revelação (palco + buraco negro + drones) no impacto
com plano baixo + corte seco no downbeat; groove/high cortam no
compasso com ritmo pela energia e sem repetir plano; breakdown
respira em aéreo/celulares; troca de música vai p/ close da
cabine; silêncio estrutural congela plano parado e o retorno
explode em revelação; drones ativos enviesam p/ planos abertos
que enquadram o enxame. Corte só em fronteira de compasso ou
evento estrutural, voo com easing medido em beats, sem filtro de
câmera. Manual soberano: **C** alterna diretor/manual, **V**
troca o plano na hora e pausa o diretor por 8 compassos; **F** chama o voo FPV. QA:
`?qa=1,state=buildup,cam=6` (6 pista baixa, 8 crane, 11 aéreo
calmo, 12 frontal aberto, 13 lateral dos drones, 14 celulares).
Fase anterior: **Fase 15 — show de drones virtuais** (ideia do
Gabriel, estilo Tomorrowland/Alok): 640 drones luminosos decolam
de trás das laterais do palco e formam imagens no céu lateral
(±58, 63, -96 — nunca tampam o buraco negro), alternando o lado a
cada show. Formações por traços reamostrados: palavras FESTIVAL /
GABRIEL / DROP em fonte de traço própria e desenhos cósmicos
(planeta anelado, estrela, lua crescente, anel de buraco negro,
onda sonora animada pelos instrumentos, coração, nota musical,
constelação), com morph suave entre imagens (atribuição por
ângulo/raio + mola amortecida, atraso em onda, arco de voo e
rastro por alongamento). Coreografia musical: entra sozinho de
tempos em tempos como evento especial (buildup mirando a
revelação no drop, drops/high, formações calmas e lentas no
breakdown, dissolução em enxame apagado no silêncio estrutural e
explosão re-formando palavra no retorno), troca de formação na
virada de frase/downbeat, cor no campo saturado do momento e
brilho pulsando no kick. Tecla **G** chama/encerra o show na
hora. Fogos discretos só como tempero raro na revelação/drop
junto aos drones. Performance: 1 mesh + 4 materiais aditivos
compartilhados (batching), custo zero com o enxame escondido.
QA: `?qa=1,state=drop,cam=0,drones=festival` (também gabriel,
drop, planet, star, moon, bh, wave, heart, note, constellation,
morph; `dside=l` p/ lado esquerdo). Fase anterior: **Fase 14.1 —
otimização geral sem diminuição gráfica** (mesma imagem, mesma multidão, mesmo detalhe): feixes/
lasers/halos apagados saem do raster (contribuição <1/255), materiais
só são marcados alterados com mudança real, telão/letreiro sem
alocação nem re-upload de frame idêntico, trig da multidão por
identidade com fase pré-computada, LOD longe escalonado, meshes/
materiais compartilhados p/ batching e perfil release opt-level 3 +
LTO thin (wasm 38,17 → 36,25 MB). Fase anterior: **Fase 14 —
Mainstage monumental cósmico, sem modo Pirâmide**: o modo Pirâmide foi removido por completo (código,
tecla 5/P e `?mode=piramide`; nada dele roda junto) e o orçamento
virou palco principal estilo Tomorrowland temático de universo:
deck de 94 m, telão LED pontilhado de 40×17 m, asas de nebulosa
escalonadas com molduras LED, torres-observatório externas com
cúpula/telescópio/esfera armilar, planetas com anel sobre as
espiras, arcos orbitais e constelação LED atrás do telão,
medalhões-compasso, cometas esculturais, cristais flanqueando a
cabine e coroamento armilar sobre o letreiro. Rig maior: **36
moving heads** em 3 fileiras, **18 lasers** coreografados no grid
e **40 blinders**. O buraco negro subiu (centro y=106, sombra
r=22) e as câmeras foram reenquadradas para a composição
multidão em camadas → palco monumental → buraco negro coroando o
céu, sem o palco tampar o disco. Estrutura rígida, preto de
verdade, um campo de cor saturado por momento. Prova em
`qa/fase14*.png`. Fase anterior: **HUD clean (tecla H)**: a tecla **H** (ou o botão
discreto "HUD" no canto inferior direito) esconde/mostra todo o
HUD — painel, diagnóstico D e selo de sincronia — para a cena
ficar limpa; oculto, sobra só o botão quase transparente no
canto para voltar. A preferência fica salva no navegador.
Fase anterior: **Fase 13.1 — análise não morre sem get_time**:
correção do diagnóstico real do Gabriel (análise 'ainda não
começou' + get_time desligado): get_time com parâmetro entre
aspas e parser de todos os formatos/erro, capability pausa
60 s e retenta, posição derivada sem get_time, caminho do
arquivo retentado com backoff, motivo exato no overlay D e
sugestão de autocalibração em destaque no HUD (tecla A).
Fase anterior: **Fase 13 — Bridge invisível + launcher novo**:
instância única (abrir o .bat de novo não duplica mais o Bridge —
era causa provável de travamento), prioridade abaixo do normal,
fusão/SSE sem deepcopy por cliente, ritmos de leitura adaptativos,
análise uma por vez em streaming e prioridade baixa, pip só do que
falta, auto-update por ETag. CPU medida na VM: demo+SSE 8,0%→2,7%
de um núcleo. `Festival Simulator.bat` refeito: detecta Bridge já
rodando, acha o Python, baixa o Bridge só se faltar, liga minimizado
em prioridade baixa, espera responder e abre o jogo.
Fase anterior: **Fase 12 — Detecção de drop multi-sinal +
diagnóstico**: o motor parou de depender de limiar absoluto
(low≥0,60/energia≥58 só no downbeat), que morria em escala
comprimida do espectro e drop após vocal/2 tempos. Agora cada
beat é candidato com score relativo à faixa (salto de grave/
energia vs. compassos anteriores, fluxo, kick, contexto, cue,
análise), bandas do espectro normalizadas adaptativas, hotcue
sem nome arma com confiança menor e só dispara com impacto,
buildup/breakdown relativos, fake drop sai cedo, soundfile
auto-instalado p/ análise de MP3/FLAC ligar sozinha. **Tecla D**
abre diagnóstico (fonte, análise e motivo, verbos desligados,
bandas, motivo da última transição, score/fonte do drop) e o
Bridge grava `festival-diagnostico.log` ao lado dele (também em
`http://127.0.0.1:5001/diagnostico`) p/ mandar quando errar.
Testes sujos em `tools/test_music_engine.py` cenário 15.
**Fase 12.1 — mapa automático, zero hotcue nomeado**: ao carregar
a faixa em qualquer deck, o Bridge identifica o arquivo, decodifica
(soundfile/miniaudio/ffmpeg, instalação automática) e mapeia a
estrutura inteira (drops, buildups, breakdowns, silêncios,
segmentos por compasso) em segundo plano, nos dois decks, com
cache persistente em disco — biblioteca grande fica instantânea na
segunda vez. Sem arquivo, aprendizado ao vivo antecipa na
repetição; detecção reativa é a rede de segurança. Tecla D mostra
o caminho ativo. Hotcue nomeado virou bônus, nunca requisito.
Fase anterior: **Fase 11 — Multidão em camadas (profundidade +
performance)**: a plateia virou silhueta em planos, como no
alive2007 — primeiro plano de cabeças/ombros/mãos grandes e quase
pretos perto das câmeras (rim sutil tingido pelo campo, celulares
acesos), massa densa no meio, fundo fundindo em véus de névoa entre
fileiras. E ficou mais leve: 1.600→1.400 pessoas com LOD de troca
(perto 4 partes, meio 3, longe 1 silhueta fundida com pose assada;
sem sombras transparentes; animação simplificada longe) —
entidades da multidão ~9.000→~5.200 e triângulos ~1,5M→~0,76M
(estimativas). Comportamentos intactos (chegada, pulo no beat,
mãos, celulares, silêncio). Prova em `qa/depth2-*.png`.
Fase anterior: **Fase 10.1 — Buraco negro megalomaníaco + mapa
cósmico**: no céu atrás/acima do palco, um buraco negro estilo
Gargantua (identidade própria): sombra perfeita coroando o letreiro,
anel de fótons HDR, arcos de lente do disco dobrado por cima e por
baixo, disco de acreção em 4 camadas com turbulência procedural e
assimetria Doppler (lado que vem brilhante/azulado, lado que vai
escuro/avermelhado), 2.600 partículas em espirais keplerianas com
alongamento tangencial perto do horizonte, poeira cósmica e jatos
polares sutis. O céu atrás dele é lenteado de verdade na textura
(equação da lente pré-computada): estrelas/nebulosa entortam em arco,
anel de Einstein e franja cromática só perto da lente. Pulso no
kick, flare no drop, sucção acelerando no buildup, majestade lenta
no breakdown, silêncio apaga quase tudo. Mapa inteiro re-paletado
na mesma vibe (nebulosa violeta/azul com veios âmbar, planeta
rebaixado, ilhas/flora/torres/portais em violeta-ciano-âmbar, poças
refletindo o céu, fog/luar/bloom casados). (O modo Pirâmide citado nas fases históricas foi removido na Fase 14.) Prova em
`qa/bh2-*.png`. Fase anterior: **Fase 10 — Lasers coreografados, silêncio conservador,
telão vivo**: lasers viraram figuras geométricas travadas no grid
(leque/varredura/túnel/X/paralelos/onda/scan, troca em fronteira de
compasso/frase chegando formada no downbeat, envelope com ataque no
beat e respiro entre, chimbal só modula brilho ±10%; densidade por
estado, dramaturgia por frase) Silêncio em dois
estágios e conservador: respiro (dim ~35%) só após ≥2 kicks perdidos
+ ≥1,75 beat/0,85 s quieto, blackout só com ≥2,5 beats E ≥1,35 s —
entre batidas nunca é silêncio (consenso máximo das fontes + grade de
kicks esperados; corte pré-drop de 2 beats vira no máximo respiro).
Telão/parede com repertório de 12 programas procedurais na matriz de
pontos (losango, equalizador, onda, anéis/túnel, xadrez, listras, sol
synthwave, radial, constelação, tipografia, espectro circular, chase
de moldura), famílias por estado, rotação por slot de 8/16 beats com
wipe no downbeat, escritor único; QA força programa com
`?qa=1,state=drop,cam=0,program=0..11`. Prova em `qa/fase10-*.png`.
Fase anterior: **Fase 9 — Pacote de sincronia**: silêncio como evento
(blackout dramático, chase congelado, explosão no retorno), cada
instrumento mandando num LED (kick→blinders, caixa→chase, chimbal→laser,
grave→asas, vocal→texto), luz seguindo a mão (filtro/EQ/crossfader/
volume do deck audível), agenda de cues com antecedência no relógio
calibrado (imune a jitter SSE), autocalibração de latência sugerida no
HUD (tecla A aplica, [ ] soberano) e análise da faixa inteira em segundo
plano quando o VirtualDJ expõe o arquivo e há decoder (WAV sempre;
MP3/FLAC com soundfile instalado). Protocolo v3 aditivo. Fase anterior:
**Fase 8.2 — Sincronia dos LEDs**: o telão já pulsava no
beat, mas LEDs/textos atrasavam por suavizações em tempo de parede
(wash ~200 ms, LED ~70 ms, HUD 250 ms, redraw
20 Hz sem alinhar ao beat). Agora: ataque instantâneo com release suave
em feixes/halos/pools, LED e wash com corte seco, troca de campo de cor
que TERMINA no downbeat (blend nos últimos 0,5 beat antes da fronteira,
redraw do telão na virada do beat (texto pop no
downbeat) e rótulo de estado do HUD no mesmo frame da declaração.
Prova em `qa/sync82-*.png` (beat 0.0/0.1/0.5). A placa frontal da cabine virou letreiro LED de matriz de pontos com artista - título da faixa tocando (get_title/artist do VirtualDJ via Music Engine), rolagem contínua quando longo, cor do campo, fallback FESTIVAL sem faixa/demo. Fase anterior:
**Fase 8.1 — Refinamento visual por screenshots**: feixes
definidos sem lavar o quadro (bug dos cones gigantes corrigido: os cones
originais eram ressuscitados pela troca de modo), telão LED pontilhado no
campo de cor do momento com grafismo próprio (sem "ALIVE"), composição
simétrica com respiro (asas/lanternas/cristais rebaixados, câmera frontal
recuada). Avaliado em screenshots determinísticos por
estado/câmera (`qa/final-*.png`, via `?qa=1,state=groove|buildup|drop|breakdown,cam=0..5`).
Fase anterior: **Fase 8 — Reconstrução visual (estilo da referência)**:
preto de verdade como base e cor como luz saturada — exposição fechada,
ambient/luar mínimos, bloom com halação, fog escuro, céu quase preto com
estrelas; feixes diagonais em leque e lasers como protagonistas com
campos monocromáticos rotativos por frase/estado, blackout antes do drop
armado e explosão no impacto; telão sempre aceso com grafismo saturado
(causa do telão preto corrigida: material unlit com base preta), asas LED
geométricas profundas, letreiro luminoso; multidão densa de 1600 pessoas
em silhueta tingida pelo wash, mãos e celulares como pontinhos; parque
galáctico rebaixado a silhuetas com luz pontual (planeta/flora/árvores
sem pastel). Iterado com screenshots reais da cena (qa/) comparados à
referência. Modo QA leve p/ VM sem GPU: `?qa=1`. Fase anterior:
**Fase 7 — Modo Pirâmide (removido na Fase 14)** (linguagem visual alternativa
inspirada na referência do show de pirâmide que o Gabriel mandou, com
identidade própria — sem marca/capacete/cue copiado: pirâmide truncada
negra em silhueta com a cabine no topo, triângulo suspenso, treliça em
A com blocos de luz, parede de LED pontilhada com malha de losangos,
campos de cor monocromáticos por frase/estado, constelações no
breakdown, blackout curto antes do drop armado e explosão de cor no
impacto, feixes em leque na névoa, multidão em silhueta, grafismo
tipográfico ocasional — FESTIVAL/DROP/GABRIEL — e câmeras nomeadas por
posição de plateia: pista, grade, balcão, cabine, arena. Removido por completo na Fase 14 a pedido do Gabriel). Fase anterior: Fase 6 — Festival Music Engine (sistema próprio de leitura musical em tempo real: Bridge v2 lê fundo o VirtualDJ — deck audível por volume/crossfader, espectro/VU, EQ/filter, hot cues com contagem de beats, eventos de análise da música — mais áudio real WASAPI com auto-instalação; máquina de estados com histerese quantizada no grid, drop antecipado por cue nomeado e por impacto de graves no downbeat, push SSE p/ o jogo, HUD com qualidade do sinal e contagem pro drop; ver [docs/MUSIC_ENGINE.md](docs/MUSIC_ENGINE.md)). Fase anterior: Fase 5 — Realismo cinematográfico (render/pós de cinema com bloom contido, vinheta, grão de filme e atmosfera; palco construído como produção real — truss modelado, line arrays, cabine detalhada, materiais PBR com desgaste procedural; multidão com corpos humanos, roupas dessaturadas e animação com peso; feixes volumétricos com haze, hotspots com gobo e reflexo no chão; parque galáctico sem cartoon — planeta com terminador real, anéis em bandas, montanha-russa de aço, chão texturizado com poças). Fase anterior: Fase 4 — Palco monumental + sincronia + parque galáctico — multidão
de 700 pessoas reagindo à música (chegada com a energia acumulada do
set, pulo no beat, mãos no buildup, reação coletiva no drop,
lanterninhas no breakdown) e direção de arte refeita a partir da foto
real do Gabriel: noite azul-marinho com estrelas, chão escuro, palco
monumental, bandeiras desenhadas, letreiro FESTIVAL, asas LED.
Estrutura do palco **rígida**: o pulso do beat fica só no brilho do
conteúdo LED, nos feixes/wash e no pulo da multidão (feedback dele:
nada de efeito gelatinoso; câmera com deriva suave, sem respirar no
beat; calibração de fase intacta). Base: marco FIRST BEAT (Bridge +
protocolo + HUD), validado no PC dele com VirtualDJ real. Arquitetura
em [docs/ARQUITETURA.md](docs/ARQUITETURA.md).

## Jogar (endereço fixo, sem baixar nada)

O jogo mora em **https://gabrielglf.github.io/festival-simulator/**.
Para jogar com a música real: dois cliques em
`bridge/Festival Simulator.bat` (abre o jogo e liga o Bridge), VirtualDJ
tocando, pronto. Versão nova do jogo entra com **F5** na página; o
Bridge se auto-atualiza pelo GitHub ao ligar.

## Publicação (como uma versão nova vai ao ar)

Repositório: `GabrielGLF/festival-simulator` (público). O fluxo é:
push na `main` → GitHub Actions (`.github/workflows/deploy.yml`)
instala Rust, compila o wasm, gera o glue com wasm-bindgen 0.2.130
(mesma versão do `Cargo.lock`) e publica no GitHub Pages. O wasm
**não** vai no repositório (binário grande); quem compila é o Actions,
com cache de cargo para builds seguintes serem rápidos. O
`index.html` da raiz do repo é a página do jogo; `dist/` local é só
para teste na VM/PC e está no `.gitignore`, junto com `target/`,
`tools/` e zips.

## Stack e versões

| Peça | Versão | Observação |
|---|---|---|
| Rust (rustc/cargo) | 1.100.1 stable | via rustup, perfil mínimo |
| Target | `wasm32-unknown-unknown` | |
| Bevy | **0.20.1** (fixado com `=0.20.1`) | estável atual em dez/2026 |
| Backend gráfico | WebGL2 (`webgl2`) | alcance máximo de navegadores nesta fase; WebGPU fica para o polimento |
| wasm-bindgen (crate + CLI) | 0.2.130 | CLI pré-compilada em `tools/` |
| Features do Bevy | conjunto mínimo 3D web | `default-features = false`: sem áudio, UI, glTF, clips de animação, picking etc. |

Por que features mínimas: menos dependências = compilação muito mais
leve (importante nesta VM: 4 CPUs, ~8 GB RAM com boa parte em uso) e
wasm menor. Features são adicionadas conforme as fases pedirem
(ex.: `bevy_audio`/Web Audio na fase de áudio, `bevy_gltf` se entrarmos
com modelos 3D externos).

Perfil de release: `opt-level = 2`, `codegen-units = 16`, sem LTO,
`panic = "abort"`, `strip = true`. Compilação com
`CARGO_BUILD_JOBS=2` para não estourar a memória.

## Performance e escalabilidade

O estudo completo, com orçamento por sistema e regras obrigatórias
para fases futuras, está em [`docs/PERFORMANCE.md`](docs/PERFORMANCE.md).
Resumo: alvo de 60 FPS no PC do Gabriel (16,7 ms/frame, orçamento de
trabalho ≤12 ms) **sem diminuição gráfica**. No WebGL2 não há compute
nem GPU preprocessing, então entidade é o recurso escasso: tetos de
≤4.000 entidades vivas, ≤800 draw calls visíveis, overdraw transparente
≤3× a tela, ≤16 luzes reais, zero alocação no caminho quente. Recurso
novo nasce com orçamento declarado (entidades/draws/fill/CPU);
impostor/instancing/shader primeiro, gating de invisível, epsilon antes
de `get_mut()`, mesmo mesh+material para o que repete. WebGPU só via
dual-build com loader e fallback WebGL2 (exige edição manual do
workflow); threads wasm não são caminho no GitHub Pages (sem
COOP/COEP). Prova de FPS é o medidor do diagnóstico **D** no PC real,
nunca QA headless.

## Como buildar

Pré-requisitos: rustup com target wasm32 e a CLI do wasm-bindgen na
mesma versão do `Cargo.lock` (aqui: 0.2.130, já em `tools/`).

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cd ~/workspace/show3d

# 1) compilar (primeira vez: ~10 min nesta VM; depois, segundos)
CARGO_BUILD_JOBS=2 cargo build --release --target wasm32-unknown-unknown

# 2) gerar o pacote web em dist/
./tools/wasm-bindgen-0.2.130-x86_64-unknown-linux-musl/wasm-bindgen \
  --target web --out-dir dist --out-name show3d \
  target/wasm32-unknown-unknown/release/show3d.wasm
```

## Como servir / testar

Qualquer servidor estático serve (precisa ser HTTP, não `file://`):

```bash
cd ~/workspace/show3d/dist
python3 -m http.server 8000
# abrir http://localhost:8000/  (porta que funcionou no PC do Gabriel)
```

Tamanhos atuais do build: `show3d_bg.wasm` ≈ 36,9 MB (≈ 8,3 MB com
gzip). É o tamanho típico de um Bevy release sem `wasm-opt`; otimizar
com Binaryen (`wasm-opt -Oz`) e/ou servir com Brotli é um passo de
polimento já mapeado.

Verificação feita nesta fase: página servida localmente e aberta em
Chrome headless (SwiftShader/WebGL2). O Bevy inicializou, criou a
janela e o adaptador WebGL2, a tela de loading saiu em ~5–6 s e não
houve exceções nem panics no console — só warnings esperados de
fallback do WebGL2 (sem compute: OIT/SSAO/atmosfera desligados,
clustering de luzes na CPU) e um aviso de que o WebGL2 aceita só 1 luz
direcional (a cena usa 2; uma pode ser ignorada — corrigir na Fase 1).

Screenshot da cena **não** foi obtido nesta VM: o Chrome headless
antigo (headless-shell) não produz frames capturáveis aqui
(`captureScreenshot`, screencast e `beginFrame` travam; o Chrome
completo crasha na VM). A verificação visual da cena fica para o
primeiro teste no PC do Gabriel. Os scripts de captura usados estão
em `tools/shot*.py` para reaproveitar.

## O que já existe na cena (`src/main.rs` + `src/crowd.rs` + `src/music.rs`)

- Céu de noite de festival: azul-marinho profundo, roxo no meio,
  brilho magenta/laranja só colado no horizonte, estrelas geradas em
  código + fog azulada de distância. (Texturas geradas aparecem
  invertidas verticalmente nos meshes — confirmado na foto da Fase 1;
  céu, telão e letreiro já são gerados compensando isso.)
- Mainstage monumental (câmera mais perto, z≈25): plataforma com faixa
  de LED, torres de truss com painéis LED, **asas LED laterais
  anguladas** com gradiente, viga + telhado, letreiro **FESTIVAL** em
  fonte bitmap desenhada em código, fileira de lâmpadas no truss,
  line arrays.
- Telão LED central synthwave (sol com fendas + grade neon) pulsando
  **só o brilho do conteúdo** no beat; painéis/asas/faixa idem.
  Geometria do palco nunca escala/mexe com a música.
- Cabine de DJ com frente luminosa, decks e figura do DJ estilizada
  (fone neon, braços erguidos) pulando no beat.
- 6 feixes de moving head varrendo a pista e ciclando de cor;
  intensidade segue energia suavizada + pulso contido.
- Wash colorido (magenta/roxo/ciano) sobre pista e multidão, sem
  estourar o chão; luar azulado (única direcional — WebGL2).
- Chão escuro de festival: gramado quase preto + pista índigo com
  grade neon discreta, sem material espelhado.
- Bandeiras com desenho (listras/sol/chevron/losango por cor),
  cordões de luz cintilantes (8 materiais compartilhados),
  roda-gigante com 12 cabines coloridas e anel interno, árvores em
  silhueta com copas empilhadas.
- **Multidão (`src/crowd.rs`)**: 700 pessoas estilizadas (pernas,
  tronco, cabeça, braços com pivô no ombro; paletas de roupa/pele/
  cabelo/calça), meshes/materiais compartilhados low-poly — o Bevy
  agrupa em draws instanciados; animação procedural no CPU.
  Comportamentos: balanço idle, dança, pulo pousando no beat com
  variação individual, mãos pra cima em buildup/energia alta, palmas,
  reação coletiva sincronizada no drop, lanterninhas de celular
  (~18–30% perto/meio) em breakdown/energia baixa. Nível de multidão
  acumula com a energia do set: gente entra caminhando das
  laterais/fundo sem pop-in e sai devagar se a energia cair.
- Câmera na posição do público, atrás da multidão, com deriva
  cinematográfica lenta (sem respirar no beat), bloom e AgX.

## Limitações conhecidas

- Multidão estilizada de primitivas (sem modelos/animações esqueléticas);
  contagem padrão 700 (`CROWD_COUNT` em `src/crowd.rs`) — desempenho
  real só a RTX 5060 do Gabriel valida; no Chrome headless da VM
  (SwiftShader) o frame rate é ~1 fps **igual ao build anterior sem
  multidão** (limite do renderizador por software, não regressão).
- WebGL2 apenas (sem compute shaders; lasers volumétricos de verdade e
  multidão gigante via GPU pedem WebGPU — decisão para o polimento).
- Wasm grande (36,9 MB / 8,3 MB gzip) sem `wasm-opt` ainda.
- Cena em um único `main.rs` com primitivas (blockout): modelos,
  texturas e materiais de verdade entram nas fases seguintes.
- Compilação inicial longa nesta VM (~16 min somando as duas rodadas;
  incremental é rápido). Memória apertada: manter `CARGO_BUILD_JOBS=2`.

## Marco FIRST BEAT (música → festival)

- `bridge/festival_bridge.py` — Bridge em Python (só stdlib
  obrigatória) servindo `GET http://127.0.0.1:5001/music` (protocolo
  `music_update` v1). Fontes com fallback automático: VirtualDJ via
  NetworkControlPlugin (`deck N get_bpm absolute` / `get_beatpos` /
  `play`), áudio do sistema via WASAPI loopback opcional
  (pyaudiowpatch+numpy), demo sintético rotulado. Instruções em
  [bridge/README.md](bridge/README.md).
- `src/music.rs` — cliente: polling ~12 Hz com `ehttp`, interpolação
  local da fase do beat, demo interno sem Bridge, HUD em HTML
  alimentado pelo estado do jogo.
- Reações: telão pulsa no beat, feixes/wash seguem `overall_energy`,
  DJ pula no beat, câmera aproxima com a energia, HUD mostra
  BPM/estado/energia/fonte (borda rosa no drop).
- Verificado nesta VM: Bridge em demo e contra mock do
  NetworkControlPlugin; jogo carregando em Chrome headless.
  VirtualDJ real e WASAPI só o PC do Gabriel valida.
- Pacote de teste: `show3d-firstbeat.zip` (dist/ + bridge/ +
  LEIA-ME-FIRSTBEAT.txt com passo a passo).

## Fase 3 — Reactive Festival (15/12/2026)

Feedback do Gabriel na Fase 2: "as luzes ainda não sync com a
música". A Fase 3 ataca exatamente isso: **toda cue de luz é
agendada no grid musical** (`beat_total`, beats acumulados
ressincronizados com o VirtualDJ), nunca em tempo de parede solto.

- **Light Engine** (`src/light.rs`): paleta de cores roda a cada
  frase (4 compassos) com transição suave; feixes trocam de cor no
  beat (drop/high), compasso (groove) ou frase (breakdown) e balançam
  em taxa musical por estado (lento no breakdown, cruzamento rápido
  no buildup, padrão espelha a cada compasso no drop); **chase**
  sequencial nos painéis das torres/asas/faixa em subdivisões do beat
  (textura das asas rola no grid); **blinders** do truss pousam no
  kick, alternando metades no drop; **lasers** (8 feixes finos)
  varrem a pista com intensidade por estado; **strobe** curto só no
  impacto do drop, em subdivisão, com cooldown de 12 s.
- **Telão procedural reativo**: conteúdo redesenhado a 20 Hz — sol
  respira com o grave, grade rola sincronizada ao beat, raios radiais
  no drop/high, equalizador com as bandas low/mid/high, brilhos com o
  agudo. Brilho pulsa; geometria continua parada.
- **Efeitos de drop**: confete (600 partículas) dos canhõezinhos na
  frente do palco, jatos de CO2 laterais, fogos atrás do palco em
  drop forte — todos com cooldown e intensidade por energia.
- **Camera Director**: 6 ângulos (frontal, laterais, sobre a
  multidão, close da cabine, aérea), cortes guiados por estado
  musical com tempo mínimo e transição suave de 1,8 s; drop corta
  pra frontal/aérea, buildup aproxima da cabine, breakdown abre sobre
  a multidão. Sem zoom pulsante no beat.
- **Presets de gênero** por tecla: **1** Big Room, **2** Tech House,
  **3** Trance, **4** Techno (paleta, chase, lasers, strobe e ritmo
  dos feixes). **C** alterna câmera auto/manual, **V** próximo ângulo
  no manual. Preset e câmera aparecem no HUD.
- Estrutura do palco continua **rígida**: só LED, luz, telão,
  partículas e pessoas reagem.

Verificado nesta VM: build wasm release OK; jogo + Bridge demo em
Chrome headless, HUD ciclando estados com linha de preset/câmera,
zero erros. Sincronia fina e visual só o PC do Gabriel valida.

## Fase 4 — Palco monumental, sincronia e parque galáctico (15/12/2026)

Feedback do Gabriel na Fase 3: mais feixes, palco gigante estilo
Tomorrowland, luzes sincronizadas com a música e, em volta da pista,
uma vista de fantasia sci-fi, como um parque de diversões na galáxia.

- **Sincronia corrigida na raiz**: a causa provável do atraso era a
  fase chegar velha ao jogo — o Bridge fazia 4 consultas HTTP
  sequenciais por ciclo a ~10 Hz, carimbava o tempo antes das
  consultas e o cliente corrigia só 55% do erro por poll. Agora:
  leitura do beat a ~25–30 Hz com timestamp do instante em que a
  resposta chega, fusão a 50 Hz projetando a fase até a publicação,
  cliente a 25 Hz projetando pela idade do dado até o frame, com
  ressincronização firme e envelope de cue com ataque instantâneo.
- **Calibração fina manual**: teclas **[** e **]** ajustam o atraso
  das luzes em passos de 10 ms (faixa ±300 ms), **0** zera; o valor
  aparece no HUD e fica salvo no navegador. Como calibrar: toque uma
  música com kick marcado e olhe os blinders/faixa da plataforma —
  luz pousando **antes** do kick, aperte **]** algumas vezes; luz
  **depois** do kick, aperte **[**. Cada PC/saída de áudio tem sua
  latência, por isso o ajuste é do Gabriel e persiste.
- **Mainstage monumental cósmico (Fase 14)**: deck de 94 m, telão
  LED pontilhado de 40×17 m com halo/pétalas, pilares e espiras com
  planetas anelados, torres com coroas/engrenagens, asas de nebulosa
  escalonadas com molduras LED, torres-observatório externas
  (cúpula, telescópio, armilar), arcos orbitais, constelação LED,
  medalhões-compasso, cometas, cristais e coroamento armilar sobre
  o letreiro. Buraco negro elevado coroando o céu. Estrutura
  continua **rígida**.
- **Mais feixes**: 36 moving heads em 3 fileiras (16 no truss, 8 nas
  torres/pilares, 12 no chão do palco apontando pra cima em leque) +
  18 lasers coreografados no grid e 40 blinders.
- **Parque galáctico** (`src/scenery.rs`): planeta gigante com anéis,
  nebulosa e aurora, ilhas flutuantes, flora alienígena luminosa,
  montanha-russa com trilho de luz e carrinho, torres sci-fi,
  drones/lanternas sobre a pista e portais nas entradas — modelagem
  procedural em código (`src/meshkit.rs`: lathe, extrusão, tubos e
  fitas ao longo de curvas), sem assets externos.


## Próximos passos sugeridos

1. ~~**Fase 2 — Multidão**~~ feita (700 pessoas, ver acima); validar
   visual/desempenho no PC do Gabriel e calibrar contagem/energia.
2. ~~**Fase 3 — Reactive Festival**~~ feita (Light Engine no grid,
   telão procedural, efeitos de drop, Camera Director, presets);
   validar sincronia no PC do Gabriel e calibrar intensidades.
3. ~~**Fase 4 — Palco monumental + sincronia + parque galáctico**~~
   feita; validar sincronia fina (teclas [ ]) e visual no PC do
   Gabriel, idealmente com vídeo.
4. ~~**Fase 5 — Realismo cinematográfico**~~ feita e aprovada pelo
   Gabriel (após correção de exposição/filtro).
5. ~~**Fase 6 — Festival Music Engine**~~ feita; validar no PC real
   (escala dos verbos de espectro/VU, cues nomeados, WASAPI) e
   recalibrar limiares se preciso.
6. **Polimento**: `wasm-opt`, avaliar WebGPU e build nativo Windows,
   primeira pessoa atrás da cabine.

## Estrutura

```
show3d/
├── Cargo.toml          # Bevy 0.20.1 fixado, features mínimas, perfis
├── Cargo.lock
├── src/main.rs         # cena (mainstage) + reações à música
├── src/mainstage.rs    # esculturas cósmicas/observatórios (Fase 14)
├── src/blackhole.rs    # buraco negro + céu lenteado
├── src/drones.rs       # show de drones virtuais (Fase 15, tecla G)
├── src/crowd.rs        # Crowd Engine (multidão procedural, Fase 2)
├── src/light.rs        # Light Engine + telão + efeitos + câmeras (Fase 3)
├── src/scenery.rs      # parque galáctico ao redor da pista (Fase 4)
├── src/meshkit.rs      # modelagem procedural (lathe/extrusão/curvas)
├── src/music.rs        # Music Engine cliente (SSE/polling/HUD)
├── bridge/             # Festival Bridge (Python) + README
├── docs/ARQUITETURA.md # spec traduzida, protocolo, pesquisa de API
├── docs/MUSIC_ENGINE.md # Fase 6: leitura do VDJ, estados, drop
├── docs/PERFORMANCE.md  # orçamento de FPS e regras de escalabilidade
├── dist/               # página servível (index.html + show3d.js + wasm)
├── tools/              # wasm-bindgen CLI, chrome headless, shot*.py
└── README.md
```

## Fase 2 — Crowd + passada visual (14–15/12/2026)

- `src/crowd.rs` novo; `main.rs` com direção de arte refeita e palco
  rígido (ver "O que já existe na cena"). Bridge e protocolo intactos.
- Verificado nesta VM: build wasm release OK; jogo + Bridge demo em
  Chrome headless por 30–45 s, HUD ciclando estados
  (BUILDUP/HIGH ENERGY/DROP/BREAKDOWN), **zero erros/exceções**;
  frame rate headless igual ao build First Beat (SwiftShader).
  Screenshot segue impossível na VM — validação visual é do Gabriel.
- Pacote de teste: `show3d-crowd.zip` (dist/ + bridge/ +
  LEIA-ME-CROWD.txt, porta 8000 como padrão).

## Plateia do TikTok LIVE

1. Instale e abra o [TikFinity Desktop](https://tikfinity.zerody.one/tiktok/dapi) no mesmo PC que roda o festival. Configure sua conta do TikFinity e o `@` do canal no aplicativo.
2. Inicie a live no TikTok e, no TikFinity, clique em **Connect to TikTok LIVE**.
3. No festival, abra **TikTok LIVE** no canto inferior direito e clique em **Conectar ao TikFinity**. Permita o acesso local se o navegador pedir. O festival se conecta ao WebSocket local do app; não precisa de senha, chave do TikTok ou alteração no Festival Bridge. A aba lembra a opção ao recarregar.
4. Quem comentar ou mandar presente recebe um NPC com um `@` temporário, se disponível. Presentes ganham um acento dourado mais longo. **Testar sem live** usa nomes fictícios no mesmo show. Para transmissão limpa, desmarque **Mostrar @ na plateia**. Só reações curtas de uma lista permitida podem aparecer no telão; a conversa completa não aparece. Os eventos não são armazenados nem enviados pelo festival a um servidor.

**Efeitos no show:** um presente acende um aviso sobre o NPC. Com **Presentes no telão e nos drones** ligado, a partir de 100 no valor visual informado pelo evento (unidades por presente × quantidade confirmada) ele pode aparecer no telão; a partir de 1000, pode virar uma formação do show de drones. Esses pontos não representam dinheiro. Se o show estiver ocupado, o aviso local continua e as homenagens extras aguardam uma brecha; não interrompem drops nem voos manuais de drones. Combos contam uma vez, no fim da sequência. Desative o sorteio no painel se não quiser mostrar reações curtas como “QUE FESTIVAL!” no telão. A prévia usa somente participantes, presentes e comentários fictícios.

Se o painel não conectar, confirme que é o aplicativo Desktop, não só o site do TikFinity, e que o browser permite acesso local ao festival. Se o app já estiver conectado mas ainda não há ninguém na plateia, confirme a conexão da live no TikFinity e teste com um comentário. Não é necessário pagar nem enviar presente para entrar.

## Status de publicação

Publicado em 14/12/2026 no endereço fixo
https://gabrielglf.github.io/festival-simulator/ (GitHub Pages, deploy
automático a cada push na main; verificado por HTTP: index 200 e
show3d_bg.wasm como application/wasm). Ritual de uso: dois cliques em
`bridge/Festival Simulator.bat`, VirtualDJ tocando, versão nova entra
com F5.
