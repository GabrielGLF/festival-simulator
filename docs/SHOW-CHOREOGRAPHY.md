# Celulares e coreografia de lasers
O mesmo palco ganha telas pequenas, espalhadas da frente ao fundo. Elas
acompanham os grupos de movimento da plateia e aparecem mais durante o
breakdown, sem acender em onda nem acompanhar os feixes.

No buildup, alguns feixes fazem varredura vertical. Em trechos selecionados
do drop, os segmentos já alocados para os feixes de impacto formam dois
desenhos de luz: arcos espelhados e ondas. O restante do drop mantém as
figuras existentes. Os desenhos se apagam no blackout e não disparam atrasados
ao voltar à aba.

Para conferir os momentos em uma prévia servida:
`python tools/test_show_choreography.py URL --backend webgpu --shots pasta`.
As cenas de QA têm batida e câmera fixas. Meça o FPS também na URL normal,
sem forçar as cenas de QA, com a resolução e o antialiasing nativos.
