# Aftermovie automático

1. No Chrome/Edge no PC, abra **Aftermovie** e **Iniciar captura**. No seletor do navegador, escolha **esta aba do Festival**. Janelas, monitores e outras abas não entram no vídeo. Para maximizar a área capturada, entre em tela cheia antes de iniciar.
2. Toque normalmente. A captura acompanha os ângulos reais do diretor sem tomar o controle da câmera. Guarda apenas até três trechos, priorizando drops confirmados, contraste de energia e variedade de planos. Quando o Bridge anuncia a aproximação do drop, começa a gravar antes da virada; um drop sem aviso só pode ser capturado a partir da detecção.
3. Pressione **Alt + Shift + M** ou use o aviso do navegador para encerrar o compartilhamento. Sair da aba também encerra a captura, evitando gravar o show congelado em segundo plano.
4. Baixe os trechos separados ou clique em **Montar vídeo em 1080p**. A montagem ordena os trechos pelo tempo do set, coloca título e transições curtas e libera um único vídeo (MP4 H.264/AAC quando o navegador suporta, WebM como alternativa). Mantenha a aba aberta enquanto o vídeo é montado, cerca da duração do próprio aftermovie.

## Som do VirtualDJ

O Bridge manda **análise musical**, não o áudio. Para incluir o set na gravação, marque **Gravar uma entrada de áudio**; escolha uma entrada de **loopback** que receba a saída do VirtualDJ (por exemplo, Stereo Mix disponível em alguns PCs, o retorno da interface ou um cabo virtual configurado). O botão de listar entradas pede acesso às entradas de áudio do navegador e fecha imediatamente a entrada usada para liberar os nomes. Ele não faz gravação. Depois só o dispositivo escolhido fica aberto durante a captura. Se deixar a opção desmarcada, o vídeo sai sem áudio.

## Local e desempenho

Não faz upload, não captura desktop e não usa câmera nem microfone por padrão. O navegador recebe autorização a cada sessão; os trechos somem ao recarregar a página. Para manter o palco limpo, a interface não é mostrada na captura. O show continua na resolução nativa. A codificação da captura usa até 30 FPS e só roda durante os trechos candidatos; a segunda codificação (montagem) só acontece depois que o usuário encerra a captura e confirma a exportação. A exportação 1920×1080 mantém a proporção do vídeo original, sem cortar laterais ou deformar o palco.

A validação integral de som com VirtualDJ requer uma entrada de loopback de verdade no Windows e aprovação do navegador. Nenhum áudio do VirtualDJ é inferido da telemetria da música.
