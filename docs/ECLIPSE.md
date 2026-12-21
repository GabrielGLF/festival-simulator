# Festival Simulator • prévia local para Windows

Em Actions → Eclipse preview, baixe o artefato **eclipse-web**. Extraia tudo numa pasta e abra **Eclipse.bat** com Python 3 instalado. A prévia usa um servidor local e não modifica o site. Feche o bridge antigo antes de abrir para testar a versão nova. Se já houver uma instância na porta 5001, ela será reutilizada. Ctrl+C encerra a prévia.

Para o VirtualDJ, ative o NetworkControlPlugin na porta 8080. Sem sinal, há modo demo. A prévia desliga a autoatualização do bridge para manter a versão da branch. Como no projeto original, o bridge pode instalar dependências opcionais de áudio. Defina FESTIVAL_NO_PIP=1 se preferir impedir isso.

## Show

- H mostra ou esconde o HUD. O Festival tem um único palco: o original.
- O show abre com o diretor de câmera automático. C alterna entre automático e manual, V troca o plano e F chama o voo FPV. As teclas 1–4 mantêm os presets de movimento. Paletas rotativas e os 18 programas do telão acompanham a música.
- G aciona drones e P abre o painel. Use [ e ] para ajustar a sincronia, 0 para zerar e A para aplicar a sugestão automática.
- D mostra o diagnóstico. Para comparar renderizadores, use ?backend=webgl2 ou ?backend=webgpu na mesma janela. Remova backend para voltar à seleção automática. A escolha forçada desliga a recuperação automática.

## Verificação de desempenho

Compare na mesma resolução, câmera, trecho e máquina. Após 30 segundos de aquecimento, anote FPS médio, 1% low, pior quadro, entidades e chamadas de desenho estimadas durante 60 segundos e no drop. O teste de Chrome em software valida a cena, sem prever FPS na RTX. Mantivemos a quantidade normal de público, resolução da matriz, HDR, bloom e antialiasing do projeto.

Parâmetros antigos de escolha de palco não mudam o show.
