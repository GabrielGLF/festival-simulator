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

## Configurações opcionais (variáveis de ambiente)

| Variável | Padrão | Para quê |
|---|---|---|
| `FESTIVAL_BRIDGE_PORT` | `5001` | porta deste servidor |
| `VDJ_HOST` / `VDJ_PORT` | `127.0.0.1` / `8080` | onde está o NetworkControlPlugin |
| `VDJ_PASSWORD` | (vazia) | senha do plugin, se você configurou uma |
| `FESTIVAL_FORCE_DEMO` | — | `1` força o modo demo |
| `FESTIVAL_NO_AUDIO` | — | `1` desliga a captura de áudio |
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
