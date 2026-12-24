# R70: prévia integrada, sem publicação

Candidata separada para ensaiar a compatibilidade de dois temas do telão já revisados (Mosaico Cinético R60 e Asas de Mercúrio R69 V3) com a direção R65 e a recuperação de aviso WebGPU R66.

- R65 permanece congelada em `5a5961fefa5b8d0f34d13d2855ce5a8d0e4abcae` para o aceite prioritário em RTX 5060.
- Base R66 `9c15df7962024c4f0ab549265ed40f7f2a4ba7e5`.
- Temas `704dd67f962da05e8ce4f4ee782009eb329d2ab1`; os arquivos compartilhados src/main.rs, tests/test_show_models.sh e tools/qa_led_layout.py eram idênticos entre R51 e R66 antes da integração.
- Não há Aftermovie, Floating Sky, alterações de áudio ou alterações de resolução. Nenhum merge ou deploy. O teste de compilação não substitui a verificação nativa nem o teste funcional do artefato integrado.

Próximos passos: reproduzir os 31 temas da R65 byte a byte, comparar os dois temas novos com as versões aprovadas, smoke dos planos amplos e close, e teste de direção com música sintética. Só então considerar o lote para aceite nativo após a prioridade R65.
