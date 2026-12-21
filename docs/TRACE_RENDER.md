# Rastreamento do tempo de quadro (uso interno)

Uma cena com atualização do jogo rápida pode travar antes de apresentar
o quadro. A build de diagnóstico mede as fases Bevy sem ajustar qualidade,
público, sincronização ou câmera. Abra no modo de diagnóstico com
`?backend=webgpu&traceRender=1`; acrescente `&traceMarks=1` **só**
para correlacionar uma captura de Performance do Chrome. Com a opção
desligada os sistemas de rastreamento não são instalados.

Use a mesma câmera, DPR, resolução, navegador, pré-aquecimento e trecho
de DROP nas duas medições. Use pelo menos duas séries, sem descrever
um ganho em uma fase como ganho de FPS. Leia a captura com
`JSON.stringify(window.__festivalRenderTrace())` no contexto isolado
do jogo e processe com `tools/summarize_render_trace.py`. Não há
telemetria enviada; o anel fica na aba e expira ao fechá-la.

As marcas da thread CPU não são duração da GPU. A soma por percentil
também não é o percentil do quadro. Compare os timestamps de GPU, os
eventos do navegador e a lacuna entre quadros separadamente. Não
publique uma build da qual só se verificou que compila, não que
melhorou a fluidez na RTX.

## Experimento A/B: reaproveitar buffers de efeitos

O parâmetro **reuseMeshes=1** só existe nesta revisão experimental.
Com ele, os lasers, as projeções aditivas selecionadas e as partículas
orbitais mantêm o buffer que o alocador do motor já criou. É o mesmo
fluxo de posições e cores de antes, mas enviado direto. A geometria
de base, os índices, o formato dos vértices e a quantidade de partículas
não mudam. Sem o parâmetro, usa-se o caminho padrão para A/B na mesma build.

A etapa de desenho roda com o mesmo número de pixels e os mesmos efeitos.
Se o formato ou o tamanho do lote mudar inesperadamente, o caminho direto
recusa o envio, de modo a proteger o buffer compartilhado. As malhas
selecionadas têm topologia fixa e projeção aditiva com limites fixos ou
culling já desativado; os lotes opacos e a fumaça com blend normal mantêm
a preparação original.
