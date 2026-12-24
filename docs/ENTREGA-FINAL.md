# Entrega final — 24/12/2026

A evolução contínua foi encerrada por solicitação do Gabriel. A versão integrada está publicada no [Festival Simulator](https://gabrielglf.github.io/festival-simulator/).

- Revisão do site: `efdf06b263e04b5c7e702ca422472cb7702b7842`.
- Código-fonte de runtime verificado: `5d8bb19828cbfd08bc0da293ecdaf551f048a9ca` (R84 V2). O commit de release acrescentou apenas documentação, ferramenta local de QA e ajuste de publicação.
- [Deploy GitHub Actions 51643988878](https://github.com/GabrielGLF/festival-simulator/actions/runs/51643988878): build e deploy concluídos com sucesso; reutilização dos módulos exatos e conferência de hashes aprovada.
- Verificação do site público: HTML HTTP 200, revisão final presente; quatro arquivos JS/WASM e cinco módulos TikTok (9/9) conferidos byte a byte por SHA256 com o artefato R84 V2. Aftermovie ausente do HTML. Nenhum Floating Sky; palco original único.
- Atualização: feche totalmente o Festival Bridge e abra-o novamente para a auto-atualização 0.17.1 (se habilitada); depois dê F5 no festival. O Bridge 0.16 continua compatível, mas não disponibiliza todos os controles novos.
- Limite de aceitação: integração real do Bridge comprovada e R65 com replay nativo de 60 FPS; a medição completa da versão integrada com música ao vivo não foi conclusiva. Não há garantia medida de 60 FPS em todas as cenas.

**Documentação:** [resumo com índice das 85 rodadas](RESUMO-DE-ACEITE.md) e [diário técnico completo](EVOLUCAO.md). Detalhes dos testes na pasta [qa](qa/).

A revisão posterior deste arquivo de documentação não altera o runtime publicado.
