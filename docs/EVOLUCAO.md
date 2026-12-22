# Diário técnico de evolução contínua

Registro de mudanças solicitadas a partir de 22/12/2026 às 02h13 BRT. Cada rodada inclui
motivação, referência, código, status e evidência (incluindo os limites da validação).
As versões anteriores aparecem nos PRs e na documentação específica; este diário não
atribui à rodada resultados de versões diferentes.

## Rodada 1 — 22/12/2026, 02h16 BRT — luz sobre a plateia

**Motivação:** em imagens reais da versão anterior, o público animado ficava quase
preto nos planos panorâmicos. A plateia precisava ser legível sem competir com o palco.
Inspirado nos washes de público do
[Bassrush Arizona](https://chauvetprofessional.com/news/luis-torres-creates-party-atmosphere-at-bassrush-arizona-with-164-chauvet-professional-fixtures/)
e na direção de [Matthew PJ Row](https://chauvetprofessional.com/news/matthew-pj-row-connecting-to-crowds-with-light/),
onde luz comunica conexão entre DJ e plateia e preserva contraste. Não copia ativos ou projetos desses shows.

**Mudanças:**
- Reequilíbrio das texturas procedurais da plateia: preenchimento escuro de roupa e
  detalhes de ombro/cabeça, preservando o contorno luminoso, geometria e máscara alfa.
- Intensidade base dos vértices da plateia aumentada sem alterar a distribuição,
  a densidade, o RNG, as poses ou os oito setores.
- Iluminação de dois planos (plateia e primeiro plano), com preenchimento neutro
  discreto complementado pela cor principal e cor de acento do palco. Silêncio e
  falso drop deixam ambiente mais baixo; groove, buildup e impactos confirmados têm
  intensidades distintas, preservando animação e contraste.
- Suavização e quantização dos tints em até 12,5 Hz, além de transições de estado;
  aproveita os materiais e texturas existentes. Nenhuma luz, entidade, draw call,
  nova amostra de textura ou passe gráfico. O código do shader não mudou.

- Regressões determinísticas de plateia, direção musical, fogos e layout do LED agora rodarão antes do build no pipeline de publicação.

**Arquivos:** `src/crowd.rs`, `src/crowd_lighting.rs`, `tests/test_show_models.sh`, `.github/workflows/deploy.yml`, `docs/EVOLUCAO.md`.

**Testes e estado:** candidata aprovada para publicação como alteração de baixo custo.
26 testes determinísticos Rust (5 da luz da plateia, 6 de movimento, 5 de direção musical,
6 de fogos, 3 do layout LED, 1 do painel) e 18 testes Node aprovados. Release WebGPU
com patches oficiais do projeto e `cargo check` WebGL2 passaram.
Em comparação de álgebra do shader inalterado, um interior de silhueta sob campo vermelho
(estimativa linear antes de tonemapping, não pixels capturados) passou de 0,000102 para
0,008970 de luminância; o limite de atualização de tints foi verificado.

A versão atual e a candidata carregaram o palco completo no Chrome isolado da nuvem
com SwiftShader WebGPU (640×360 para diagnóstico, câmera aérea, DROP simulado);
ambas emitiram HUD e sem falha fatal do renderer. O fetch do Bridge foi bloqueado
intencionalmente, por isso ambos mostraram erro de rede e demo interno.
As capturas GPU por software ficaram vazias em ambas; não servem como prova visual
nem benchmark. O PC pessoal permanece desligado; ainda não há validação real
na RTX 5060 desta rodada. A geometria, máscaras, dimensões, mips, shader e número
de materiais permanecem idênticos; a aprovação decorre desse orçamento de render
inalterado e dos testes de modelo/compilação/execução, não de alegação de FPS medido.
A nitidez nativa da versão publicada não foi alterada.
