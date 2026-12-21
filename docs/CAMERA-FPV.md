# Câmera FPV
**F** chama o voo no palco original. É um plano do mesmo diretor de câmera,
não um modo ou outra cena. **V** continua alternando planos, e **C** alterna
entre o diretor e o controle manual.

O plano começa detrás do público, desce para um rasante, aproxima do palco e
sobe recuando, com o palco no quadro, para revelar a escala do evento. A
referência visual foi a combinação de travessias da plateia e planos FPV perto
da cabine na [produção ao vivo do EDC Las Vegas](https://soundoff.tv/edc-las-vegas-1).
Veja também os [planos contínuos de festival da equipe Air Views Media](https://www.airviewsmedia.com/fpv-drone-concerts-festivals).
O plano usa a mesma câmera e os mesmos efeitos do show, sem outro renderizador.

QA: use `?qa=1,cam=18,fpv=0.0,state=buildup` apenas como ponto fixo
de composição, com valores de `fpv` entre 0 e 1. O teste de desempenho
deve usar o plano em movimento e a mesma qualidade da URL normal.
