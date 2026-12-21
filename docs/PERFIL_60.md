# Eclipse: desempenho por orçamento de frame

## O que foi corrigido

Apoiar o limite no getter de `window.devicePixelRatio` não reduzia
o framebuffer do Winit/Chromium. A reprodução com viewport CSS de
640 × 360 retornou DPR 0,60, mas canvas de 640 × 360. A nova versão
define a área real de layout do canvas e o amplia de volta na
composição; no mesmo teste o canvas passou a 384 × 216, enquanto
a área visível ficou em 640 × 360. Redimensionar a janela também
redimensiona a área renderizada. A sobreposição HTML não é escalada.

O caminho fiel mantém MSAA4. Telão tem apenas o escritor final
de material; o HUD evita reescrever campos iguais; os feixes
do céu e os grupos de poeira das luzes voltam a ser descartados
fora da câmera com limites conservadores. Não reduzimos o número
de pessoas, não removemos luzes e não mudamos o Bridge.

## Perfis e comparação controlada

| Query na URL | O que muda |
|---|---|
| `perfil=fiel` | Qualidade de referência: MSAA4, escala 100% (após o limite de DPR/pixels). |
| `perfil=60` | Escala de 75%, FXAA em lugar de MSAA4, HUD sem blur de fundo. Preserva os efeitos, mas pode suavizar detalhes finos. |
| `perfil=fiel&escala=0.75` | Isola a resolução, mantém MSAA4. |
| `perfil=fiel&aa=fxaa` | Isola a suavização, mantém a resolução. |
| `isolar=buraco` | Oculta somente o buraco negro, para teste. |
| `isolar=particulas` | Congela somente a simulação das partículas do buraco negro, sem apagar as geometrias. |
| `isolar=volumes` | Oculta cones locais e seus acessórios de poeira, para teste. Não retira o leque no céu nem a iluminação do piso. |
| `crowd=off` | Teste separado sem plateia. |
| `backend=webgpu` / `backend=webgl2` | Fixar o renderizador durante o A/B. |

Em 1920 × 1080 e DPR 1, 75% resulta em 1440 × 810:
43,75% menos pixels. Isso não significa 43,75% mais FPS: os custos
de CPU, envio de geometria, iluminação e composição continuam.

## Como decidir o próximo alvo

1. Chrome/Edge, resolução e zoom fixos, só uma aba do show. No
   Windows, confirme em `chrome://gpu` que o navegador usa a RTX.
2. Pressione **D**, aguarde cerca de 20 s para aquecer o shader, e
   compare o mesmo trecho/câmera em `Fiel` e `Meta 60`.
   **F8** copia ou baixa o diagnóstico com backend e pixels reais.
3. Para 60 FPS, o orçamento é 16,7 ms/quadro. Use o pior trecho
   (drop com efeitos) e olhe 1% low, não só FPS médio.
4. Se baixar somente a resolução ajuda muito, investigue custo por
   pixel (HDR/MSAA e sobreposição de transparências). Se quase não
   ajuda e “CPU update” está alto, compare WebGPU e congele as
   partículas para separar simulação/streaming do custo de desenho.
   “CPU update” mede a atualização do jogo, não o tempo real da GPU.
5. O próximo passo se o quadro ainda estiver caro é um trace de
   Performance do Chrome na RTX. A versão em nuvem sem GPU não
   é base para prometer a taxa de quadros do PC.

Referências: [Chrome DevTools: frames e GPU](https://developer.chrome.com/docs/devtools/performance/reference),
[Chrome: WebGPU e aceleração](https://developer.chrome.com/docs/web-platform/webgpu/troubleshooting-tips),
[Bevy: preprocessamento na GPU](https://docs.rs/bevy/latest/bevy/render/batching/gpu_preprocessing/struct.GpuPreprocessingSupport.html),
[MDN: backbuffer e custo de desenho](https://developer.mozilla.org/en-US/docs/Web/API/WebGL_API/WebGL_best_practices).
