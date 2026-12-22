# Fogos cinematográficos

O espaço aéreo agora utiliza um efeito virtual em 3D com subida visível, halo rápido no auge,
pontos incandescentes com escala e luminância calibradas acima das estruturas, rastros finos que esfriam, cintilação e pequenas nuvens iluminadas
que se dissipam. A câmera não é restringida nem troca de palco.

A direção inspira-se no contraste e nas culminâncias dos shows de [Tomorrowland Brasil](https://press.brasil.tomorrowland.com/alok-makes-history-at-tomorrowland-brazil-breaking-latin-american-record-with-drone-show) (incluindo [as fotografias de palco e cometas dourados de 2025](https://tomorrowlandbelgium.press.tomorrowland.com/this-was-weekend-1-of-tomorrowland-belgium-2025)) e na [coreografia musical de Fireworks by Grucci](https://www.grucci.com/services). As seis silhuetas são interpretações puramente gráficas:

- **Peônia:** esfera de estrelas coloridas compactas;
- **Crisântemo:** raios radiais com rastros prolongados e tons dourados;
- **Salgueiro:** arcos longos de brasas que descem;
- **Palmeira:** ramos assimétricos com pontas brilhantes;
- **Cometas:** nove linhas por grupo saindo de trás do palco, com caudas douradas cintilantes;
- **Cascata:** cortina de cintilação dourada.

Variações circulam em capítulos de até três efeitos escalonados, nos drops confirmados
e ocasionalmente em frases fortes sustentadas, com intervalo mínimo para conservar impacto.
Previsões e falsos drops não lançam um capítulo; o silêncio cancela as subidas ainda não concluídas.
O retorno de uma aba oculta não ressuscita efeitos antigos.

Uma malha de topologia fixa usa o caminho de streaming de vértices do WebGPU; não são
criados centenas de entidades nem luzes por partícula. Em repouso a malha fica oculta.
As coordenadas, ritmos e ganhos são unidades artísticas de simulação, não parâmetros de pirotecnia física.

QA interno: `?qa=1,cam=5,firework=peony,firework-age=2.2` congela um instante
da animação (alternativas: chrysanthemum, willow, palm, comet, cascade).
Sem QA, todos os efeitos seguem o diretor musical normal.
