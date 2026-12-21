# Iluminação Eclipse: lasers e feixes no tempo da música

- **30 lasers do show + 12 acentos de batida + 8 projetores** usam uma malha
  partilhada de 50 quads (100 triângulos no máximo). O núcleo, o halo e a
  atenuação da ponta estão numa textura pequena com duas faixas. Os raios
  seguem a câmera, respeitam a profundidade da cena e não exigem 30 instâncias
  individuais de material.
- Removidos os 300 pontos móveis ao longo dos lasers, os pontos de impacto dos
  lasers e a poeira móvel dentro dos cones locais. As lentes fixas dos
  moving heads e os efeitos de confete, CO₂, chama, drones e fogos permanecem.
- Os moving heads legados mantêm as três intensidades de cone, com 72 triângulos
  por conjunto, contra 840 antes. A forma linear do cone não precisa de oito anéis.
- No breakdown, dois feixes lentos deixam a pista mais aberta. No groove, pares
  de lasers marcam as batidas. No buildup, mais projetores entram e surgem
  contratempos em alta energia. No primeiro tempo do compasso no drop, o leque
  inteiro pode disparar; nos outros tempos, os pares alternam. Silêncio e pausa
  desligam os novos acentos.
- Feixes novos deixam marcas suaves no chão, no lote de projeções que já
  existia. As luzes que já iluminam a cena ganham reforço por lado, sem criar
  uma luz dinâmica com sombra por feixe. A iluminação real é coletiva.
- **perfil=60** mantém a resolução e o AA do perfil de desempenho anterior.
  **isolar=feixes** desliga só o rig musical novo, mantendo os lasers otimizados.
  **isolar=volumes** também desliga os feixes largos novos.
- O teste **tools/test_beat_lighting.py** envia frames sintéticos do protocolo
  do Bridge em WebGL2, sem hardware DJ. O software renderer não mede o FPS da RTX.
