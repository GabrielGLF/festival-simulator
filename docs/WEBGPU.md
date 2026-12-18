# WebGPU dual-build — pacote pronto (Fase 21)

Estado: código pronto e publicado (feature no `Cargo.toml`, loader
no `index.html`, backend no diagnóstico **D**). Falta **um passo
manual do Gabriel**: trocar o workflow de deploy, porque o conector
GitHub do Muse não tem permissão para escrever em
`.github/workflows/`.

Enquanto o passo manual não acontece, nada muda: o loader sonda o
WebGPU, não encontra `show3d_webgpu.js` no site (HEAD 404) e carrega
o WebGL2 de sempre, sem reload e sem erro.

## Passo manual exato (uma vez, ~2 minutos)

1. Abrir https://github.com/GabrielGLF/festival-simulator
2. Entrar em `.github/workflows/deploy.yml` e clicar no lápis
   (Edit this file). Se a pasta não aparecer na lista, usar a busca
   de arquivos (tecla `t`) e digitar `deploy.yml`.
3. Apagar **todo** o conteúdo do editor.
4. Colar o conteúdo inteiro de `tools/deploy-webgpu.yml` deste
   repositório (o arquivo está no repo, em `tools/`).
5. Clicar em **Commit changes** (direto na `main`).
6. Abrir a aba **Actions** e esperar o run "Deploy Festival
   Simulator" ficar verde. O log do passo "Adicionar WebGPU ao
   site" lista os dois wasms (`show3d_bg.wasm` e
   `show3d_webgpu_bg.wasm`).
7. Abrir https://gabrielglf.github.io/festival-simulator/ , dar
   **F5**, tocar e apertar **D**: a segunda linha mostra
   `backend webgpu` se o build novo carregou. Comparar FPS/frame
   com o WebGL2 usando `?backend=webgl2` no fim do endereço
   (e `?backend=webgpu` força o outro).

Se algo der errado no run, o site continua servindo a versão
anterior; é só desfazer o commit do workflow.

## Como funciona

- `Cargo.toml`: feature própria `webgpu = ["bevy/webgpu"]`. Sem a
  flag, o build é o WebGL2 atual, intacto. Com
  `cargo build --release --target wasm32-unknown-unknown --features webgpu`,
  o Bevy troca o backend para `BROWSER_WEBGPU` (a feature `webgpu`
  sobrescreve a `webgl2` no mesmo build — por isso dois wasms).
- Workflow: compila os dois, gera `show3d.js`/`show3d_bg.wasm`
  (WebGL2) e `show3d_webgpu.js`/`show3d_webgpu_bg.wasm` (WebGPU)
  no mesmo `_site`. O visitante baixa um wasm só.
- Loader (`index.html`): sonda `navigator.gpu.requestAdapter()`
  com timeout de 2,5 s, rejeita adapter fallback (SwiftShader),
  confere se `show3d_webgpu.js` existe (HEAD) e só então carrega o
  build WebGPU. Se ele morrer antes do primeiro frame (erro ou sem
  heartbeat do HUD em 20 s), grava flag no `sessionStorage` e
  recarrega **uma vez** já no WebGL2 — nunca troca de build na
  mesma página, porque canvas com contexto `webgpu` não aceita
  `webgl2` depois.
- Diagnóstico **D** mostra o backend ativo; `?backend=webgl2` e
  `?backend=webgpu` forçam o caminho para teste A/B.

## O que esperar / riscos

- Ganho esperado: GPU preprocessing/culling e submissão mais
  barata; o fill HDR+MSAA4 é o mesmo. Medir no D (groove e drop),
  não prometer 60 FPS antes do número.
- No Windows, o Chrome usa o adapter já alocado ao navegador;
  `powerPreference` não força a RTX 5060 se o Chrome estiver na
  integrada (conferir `chrome://gpu` — já verificado acelerado em
  17/12). Adapter nulo/blocklist cai para WebGL2 sozinho.
- Imagem pode mudar sutilmente (resolve MSAA, bloom, depth_bias).
  Comparar screenshots `?backend=webgl2` vs `?backend=webgpu`
  antes de considerar o WebGPU o padrão definitivo; se a imagem
  piorar, o loader pode ser desligado voltando o workflow antigo.
- CI fica alguns minutos mais lento (segundo build); o cache do
  rust-cache guarda os dois conjuntos de artefatos.
