# Festival Bridge

Ponte que lê a música do PC (VirtualDJ e/ou áudio do sistema) e publica
os dados em `http://127.0.0.1:5001/music` para o jogo consumir.
Sem VirtualDJ e sem áudio, ela roda em **modo demo** (beat sintético a
126 BPM) — nunca trava.

## Jeito fácil de usar (recomendado)

1. Dê **dois cliques** em `Festival Simulator.bat` (nesta pasta).
2. Ele abre o jogo no navegador, no endereço fixo
   **https://gabrielglf.github.io/festival-simulator/**, e liga o Bridge.
3. Deixe a janela preta aberta enquanto joga. Para parar, feche a janela.

Atualizações são automáticas: o jogo se atualiza sozinho quando você
aperta **F5** na página, e o Bridge confere se há versão nova dele no
GitHub toda vez que liga (se não tiver internet, ele roda a versão que
já está no PC, sem travar). Você não precisa baixar mais nada.

Pré-requisito: Python instalado (o mesmo que já roda o DJ Remote).

## Jeito manual (se preferir o terminal)

1. Abra a pasta `bridge`.
2. Clique com o botão direito num espaço vazio da pasta e escolha
   **Abrir no Terminal** (se não aparecer: aperte `Win+R`, digite `cmd`,
   Enter, e depois `cd` até a pasta).
3. Digite e aperte Enter:

   ```
   python festival_bridge.py
   ```

4. Deve aparecer `Pronto: http://127.0.0.1:5001/music`. **Deixe essa
   janela aberta** enquanto joga. Para parar: `Ctrl+C` nela.
5. Para conferir se está vivo, abra no navegador:
   `http://127.0.0.1:5001/` — mostra a fonte atual e o BPM.

Pré-requisito: Python instalado (o mesmo que já roda o DJ Remote).

## Fontes de dados (automático, nesta ordem)

1. **VirtualDJ** — precisa do plugin **NetworkControlPlugin** ligado na
   porta 8080, do mesmo jeito que o DJ Remote já usa (Config →
   Extensions → Effects → Other → instalar; depois painel Master →
   Master Effect → Auto-Start, porta 8080, sem senha). O Bridge lê BPM,
   posição do beat e play/pause dos decks. Ele só **lê**: não manda
   nenhum comando que altere a mixagem.
2. **Áudio do sistema** (opcional, recomendado) — captura o som que sai
   do PC (WASAPI loopback) e mede energia de graves/médios/agudos de
   verdade. Sem isso, a energia é estimada pelo beat. Para ativar,
   uma vez só, no terminal:

   ```
   pip install pyaudiowpatch numpy
   ```

   Depois é só rodar o Bridge de novo. Se der erro na instalação, sem
   problema: o Bridge funciona sem essa parte.
3. **Demo** — beat sintético rotulado `demo`, para testar o jogo sem
   tocar nada.

A fonte ativa aparece no HUD do jogo e na página de status do Bridge.

### O que o palco escuta

O VirtualDJ continua fornecendo a posição da batida, o BPM e os cues. A
captura WASAPI mede o áudio que realmente sai pelo dispositivo de
reprodução escolhido no Windows. Assim, os efeitos podem acompanhar um
grave cortado no mixer ou um agudo que entra entre batidas, sem redetectar
o tempo a cada mudança no som.

As medições detalhadas são **oito bandas** (subgrave 20–60 Hz, grave
60–150 Hz, médio-grave 150–350 Hz, médio 350–900 Hz, médio-alto
900–2.200 Hz, presença 2.200–5.000 Hz, brilho 5.000–10.000 Hz e ar
10.000–18.000 Hz), ataques, nível, silêncio acústico e um contorno de
16 picos do bloco capturado. O contorno não é uma cópia do áudio, não
é a forma de onda armazenada pelo VirtualDJ e não separa instrumentos.
Só os resumos seguem para o navegador. O protocolo mantém os campos
anteriores e usa `audio_detail: null` quando não há captura recente.

Em [`/music`](http://127.0.0.1:5001/music), confira se `audio_detail`
aparece e se as bandas mudam ao mexer no EQ. O relógio do VirtualDJ deve
continuar andando mesmo no silêncio. Se o áudio sair pela controladora
e o Bridge ouvir outro dispositivo, os dados podem faltar ou refletir
outros aplicativos. Teste pausando outros sons do computador.

## Configurações opcionais (variáveis de ambiente)

| Variável | Padrão | Para quê |
|---|---|---|
| `FESTIVAL_BRIDGE_PORT` | `5001` | porta deste servidor |
| `VDJ_HOST` / `VDJ_PORT` | `127.0.0.1` / `8080` | onde está o NetworkControlPlugin |
| `VDJ_PASSWORD` | (vazia) | senha do plugin, se você configurou uma |
| `FESTIVAL_FORCE_DEMO` | — | `1` força o modo demo |
| `FESTIVAL_NO_AUDIO` | — | `1` desliga a captura de áudio |
| `FESTIVAL_AUDIO_DEVICE` | saída padrão do Windows | nome exato da saída WASAPI para ouvir o master |
| `FESTIVAL_NO_UPDATE` | — | `1` desliga a auto-atualização do Bridge |

Exemplo no Windows (forçar demo para testar):
`set FESTIVAL_FORCE_DEMO=1` e depois `python festival_bridge.py`.

## Problemas comuns

- **"python não é reconhecido"** — Python não está no PATH; reinstale
  marcando "Add python.exe to PATH", ou use `py festival_bridge.py`.
- **Fonte fica em "demo" com o VirtualDJ aberto** — o
  NetworkControlPlugin não está ligado na porta 8080, ou o VirtualDJ
  está fechado. Confira o passo 1 acima (é o mesmo ajuste do DJ Remote).
- **Porta 5001 ocupada** — outro programa usando a porta; feche-o ou
  rode com `FESTIVAL_BRIDGE_PORT=5002` (e avise o jogo — por enquanto a
  porta do jogo é fixa em 5001).
- **BPM certo mas as bandas não mudam** — confira o dispositivo por
  onde sai o master do VirtualDJ. Se for diferente da saída padrão,
  rode `set "FESTIVAL_AUDIO_DEVICE=Nome exato da saída"` no mesmo CMD
  antes de iniciar o Bridge. Em `http://127.0.0.1:5001/health`,
  `audio_detail_available` e `audio_reason` mostram se a captura abriu.
  Se o nome não casar, o Bridge avisa em vez de ouvir a saída errada.

### Rajadas sincronizadas (Bridge 0.16 ou posterior)

Reinicie o Festival Bridge depois de atualizar o site. O inicializador do Bridge
busca a versão atual ao abrir, a menos que a autoatualização esteja desativada.
O modo novo usa o áudio do master no loopback WASAPI, além da grade do VirtualDJ:
a grade continua guiando viradas e drops; ataques curtos do som real alternam
as lentes das torres e desenham acentos nas bordas do telão. Tons médios e
agudos não precisam de um kick para disparar. Se o loopback não estiver ativo,
o festival continua usando a coreografia anterior.

A extensão opcional `audio_detail.micro` mantém até nove ataques recentes,
identificados por sequência, faixa, força e idade, sem enviar amostras de áudio.
As janelas de 1024 amostras avançam em passos de 256 (aprox. 5,3 ms a 48 kHz);
o Bridge continua publicando a cerca de 30 Hz. O fluxo espectral em escala
logarítmica compara também bins vizinhos nos médios/agudos, seguindo o
[princípio do SuperFlux](https://www.cp.jku.at/research/papers/Boeck_Widmer_DAFx_2013.pdf).
A cadência vem dos intervalos observados, não de uma subdivisão fixa do BPM.
Ataques vencidos, pausa, silêncio e a reentrada na aba não disparam efeitos
atrasados. Os acentos não criam drops nem mudam o relógio do show.

Testes locais: `python tools/test_micro_rhythm.py`; com a build WebGPU servida,
`python tools/test_micro_browser.py URL`. Os testes usam áudio sintético para
isolar a detecção e não substituem uma sessão real no VirtualDJ.

### Controles do DJ (Bridge 0.17.0, extensão opcional `control_detail`)

A integração real já usada pelo Bridge é o **NetworkControlPlugin** do
VirtualDJ (porta 8080 por padrão neste projeto), não uma ligação OS2L/Muse.
A extensão lê somente o mesmo endpoint GET `/query?script=...`, nunca
`/execute`; não instala plugins automaticamente, não altera mapeamento,
DJ, EQ, loops, ganho, roteamento ou áudio. O servidor do festival continua
ligado em `127.0.0.1`; não abre uma nova porta ou serviço externo. Se o
plugin já estiver ativo para o Bridge atual, nenhuma configuração adicional
é prevista. O plugin oficial requer VirtualDJ Pro 2023 ou posterior; se
não estiver disponível, a extensão fica ausente e o show original continua
por áudio ou demo. Consulte [NetworkControlPlugin oficial][vdj-network].

- **ColorFX:** leitura de `filter` e `filter_activate`. A posição do knob
  em relação a 50% contrai gradualmente a varredura existente. Como a função
  do knob é configurável, o show não presume se o efeito é HPF/LPF, eco etc.
  Ao voltar ao neutro a abertura se recupera naturalmente.
- **Loop:** `loop` como consulta booleana confirma atividade. `get_loop`
  informa os beats, mas também pode devolver o padrão quando desligado;
  por isso tamanho sem atividade confirmada não dispara efeito. Nos
  loops curtos, concentração visual, sem estrobo em cada volta.
- **FX:** `effects_used 'deck'` consulta se há algum efeito ativo, sem
  supor o nome, tipo, profundidade ou wet/dry. Sem resposta válida, o
  controle fica desconhecido, sem inventar um eco.
- **Mix:** sobreposição derivada apenas de volumes de dois decks
  comprovadamente em reprodução (o getter `get_volume` inclui fader e
  crossfader). Não é inferência das ondas PCM nem uma leitura de stems.

Uma thread isolada faz **no máximo oito consultas HTTP adicionais por
segundo**, fora do relógio de beat existente (30 Hz). Em geral uma única
consulta `get_text` reúne vários campos documentados; se a interpolação
falhar, o cache de capacidades existente suspende-a por um minuto e
consulta os verbos diretamente em rodízio. O comprimento de loop recebe
leitura direta, quando necessário, sem exceder o orçamento. Uma leitura
ambígua, atrasada (>1,25 s), desconexão ou deck sem beat recente não comanda
efeitos novos. O campo é opcional, não muda o protocolo 3 nem os campos
`hand` e `audio_detail`. Consulte `/music` e procure `control_detail`;
o HUD de diagnóstico expõe `control_detail_live`. Falhas não pressionam
o relógio VDJ existente e não inventam drops/cues.

As novas modulações são discretas e só nos moving heads comuns, sem
entidades, materiais ou passes novos. Fogos, blackout, impactos
confirmados, pausas e cenas especiais mantêm prioridade. Sem
`control_detail` a modulação nova é neutra e os efeitos existentes,
incluindo a análise de áudio, permanecem separados.

Teste no Windows: fechar e reabrir o Bridge após a publicação autorizada
do 0.17.0, verificar `bridge_version` em `/health`, abrir `/music` e
testar ColorFX, loop de 4 e 1/4, FX ligado/desligado e transição com os
dois decks; desligar plugin, esconder/voltar à aba e conferir ausência
de efeitos antigos. Não há alegação de validação no VirtualDJ real ou
na RTX antes desses testes.

[vdj-network]: https://virtualdj.com/wiki/NetworkControlPlugin.html
[vdj-verbs]: https://virtualdj.com/manuals/virtualdj/appendix/vdjscriptverbs.html

Referência dos verbos e dos formatos da interpolação: [manual oficial de
VDJScript][vdj-verbs] e [sintaxe oficial de consultas VDJScript](https://virtualdj.com/wiki/VDJScript).
