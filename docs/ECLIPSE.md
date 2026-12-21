# Eclipse • prévia local para Windows

Em Actions → Eclipse preview, baixe o artefato **eclipse-web**. Extraia tudo numa pasta e abra **Eclipse.bat** com Python 3 instalado. A prévia usa um servidor local e não modifica o site. Feche o bridge antigo antes de abrir para testar a versão nova. Se já houver uma instância na porta 5001, ela será reutilizada. Ctrl+C encerra a prévia.

Para o VirtualDJ, ative o NetworkControlPlugin na porta 8080. Sem sinal, há modo demo. A prévia desliga a autoatualização do bridge para manter a versão da branch. Como no projeto original, o bridge pode instalar dependências opcionais de áudio. Defina FESTIVAL_NO_PIP=1 se preferir impedir isso.

## Show

- H mostra ou esconde o HUD. O link no HUD alterna entre o Eclipse e o original recarregando a cena.
- O Eclipse abre na câmera frontal manual. C liga o diretor e V troca o plano. As teclas 1–4 mantêm os presets de movimento. O Eclipse usa a paleta de fogo e o desenho de arcos. O show original mantém as paletas rotativas e os 18 programas do telão.
- G aciona drones e P abre o painel. Use [ e ] para ajustar a sincronia, 0 para zerar e A para aplicar a sugestão automática.
- D mostra o diagnóstico. Para comparar renderizadores, use ?look=eclipse&backend=webgl2 ou ?look=eclipse&backend=webgpu na mesma janela. Remova backend para voltar à seleção automática. A escolha forçada desliga a recuperação automática.

## Verificação de desempenho

Compare na mesma resolução, câmera, trecho e máquina. Após 30 segundos de aquecimento, anote FPS médio, 1% low, pior quadro, entidades e chamadas de desenho estimadas durante 60 segundos e no drop. O teste de Chrome em software valida a cena, sem prever FPS na RTX. Mantivemos a quantidade normal de público, resolução da matriz, HDR, bloom e antialiasing do projeto.

O reflexo é uma máscara de luz animada no material existente da passarela. A cena não é renderizada novamente em um espelho. Os comandos de QA têm prioridade sobre o parâmetro look.
