# O Sinal · direção do telão principal

Um portal de vidro negro com aro gravado e fenda assimétrica é o mesmo
objeto ao longo do show. Ao invés de trocar o desenho em um cronômetro,
a superfície muda de estado com a música. A dramaturgia tem cinco momentos:

| Capítulo | O que o público vê | O que conduz |
| --- | --- | --- |
| Repouso | A máquina continua no palco, quase apagada | Pausa e silêncio |
| Busca | Um ponto varre o aro; o vocal dá profundidade à transmissão | Breakdown e baixa energia |
| Trava | Engrenagens luminosas se juntam; o centro se contrai | Buildup, aproximação do cue e os ataques detectados |
| Abertura | O fundo do portal recua e um gesto atravessa o LED, chega nas quatro torres e sai por lentes reais | Impacto confirmado, uma vez |
| Eco | O mesmo objeto deixa órbitas residuais; a imagem volta a respirar | O trecho depois do pico ou volta ao groove |

A previsão pode carregar a trava, não abrir o portal. Um cue cancelado,
fora de ordem ou vindo de uma sessão recém-retomada não é confirmação. A
mensagem de drop do Bridge precisa chegar fresca. Quando o Bridge infere um
cue que desapareceu (ou usa a análise da faixa), exigimos evidência de ataque
de grave. Se um impacto válido chegar um buffer antes de sair do silêncio, o
telão o retém por até 180 ms; uma pausa ou busca invalida esse disparo.

Médios e agudos alimentam brilho e direção, não mudam a estrutura do show.
A câmera do diretor pode revelar o palco aberto; uma câmera manual ou o voo
FPV em andamento nunca é interrompido pela abertura. Presentes continuam
visíveis fora da janela protegida, sem parar o motor da história por trás.

O telão usa a matriz existente de 128×40 pontos (atlas 768×240), sem vídeo,
sem texturas pesadas novas ou iluminação extra. A abertura reutiliza quatro
slots de feixes existentes. No primeiro instante da abertura, os refletores
cedem contraste ao vidro e a cor passa pelos feixes, antes de devolver o
quadro à iluminação normal. Não há segundo palco, modo separado ou ajuste de
resolução. O Bridge 0.16.0 não muda.

## Referências de direção (não são assets)

- [Tomorrowland Adscendo](https://press.belgium.tomorrowland.com/discover-the-tomorrowland-2023-adscendo-mainstage): tela, arquitetura e narrativa no mesmo mundo.
- [Creamfields / Lucid Creates, HALO](https://lucidcreates.co.uk/work/halo): movimento visual compartilhado por anéis, torres e luz.
- [UNVRS / Eric Prydz, Holosphere 2.0](https://www.unvrs.com/updates/eric-prydz-unveils-holosphere-2-0-18895): profundidade em camadas, objeto persistente e espaço escuro para o ritmo ao vivo.
- [GMUNK / Eric Prydz, EPIC 4.0](https://gmunk.com/Eric-Prydz-EPIC-4-0-Visuals): uma mudança de perspectiva na abertura em vez de simplesmente aumentar o brilho.
- [Insomniac, EDC kineticBLOOM](https://www.insomniac.com/magazine/the-best-of-edc-las-vegas-2022/): a silhueta central pertence ao cenário antes e depois da revelação.

## Verificação

`rustc --edition 2021 --test src/signal_story.rs -o /tmp/signal_test && /tmp/signal_test`
verifica previsão, confirmação, silêncio, retomada e rearme. No navegador, a
opção de QA `?qa=1,signal=1,lights=1` expõe capítulo, estado da abertura,
número de aberturas e visibilidade de presentes para testes. Não força a fase.
