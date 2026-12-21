# Modo único do Festival

Os links antigos com perfil=60 ou perfil=fiel abrem o mesmo modo.
O canvas usa a resolução da janela, mantém MSAA 4× e não aplica FXAA nem upscale.
As opções de diagnóstico nunca são o modo padrão.

## Por que a revisão é mais leve

- O WebGPU consulta as capacidades e os limites uma única vez por dispositivo
  criado, inclusive depois de recuperar um dispositivo perdido.
- Os materiais só recriam grupos de ligação se o layout, tamanho ou
  identidades de texturas, samplers ou buffers mudarem. Valores simples
  como cor, brilho e UV são enviados aos buffers existentes.
- Malhas aditivas de topologia fixa reaproveitam os buffers enquanto
  mantêm o mesmo número, ordem e formato de vértices. Índices não são
  reenviados; a animação e seus limites conservadores permanecem.
- O fallback WebGL2 continua sendo compilado separadamente. Sua fonte do
  renderizador e dependências permanecem as originais; os caminhos diretos
  não são ativados nesse backend.

A build do Pages prepara uma cópia isolada para o WebGPU. O script exige os
arquivos originais do wgpu e Bevy com as versões e checksums do Cargo.lock;
mudança na versão ou nos pontos da correção exige revisão. A árvore de
trabalho e o lockfile principal não são alterados pelo script.

**D** mostra quadros; **F8** exporta o diagnóstico. Compare o mesmo drop,
janela, câmera e backend. A meta de 60 FPS não é uma garantia em todo PC.
