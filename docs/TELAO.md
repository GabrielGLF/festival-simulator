# Enquadramento e repertório do telão

A placa do palco original continua com o atlas de 768 × 240 (128 × 40 LEDs).
O conteúdo ocupa um retângulo central com dez colunas e cinco linhas de
folga de cada lado; moldura e ambiente continuam na matriz completa. Não há
quadro maior ou novo passe de renderização. O centro é calculado pelos
centros dos pixels; tipografia tem escala proporcional e margem para a linha
de base. Átomo, espectro, radial, coração e notas têm limites ajustados para
não cortar as pontas na intensidade máxima.

O repertório agora tem 24 programas. Entram Cortina Boreal e Vitral da
Meia-Noite nos trechos mais contidos, Prisma Hex e Tecido Solar para groove
ou energia alta, e Corredor de Luz e Catedral de Impulso nas viradas. Os
efeitos usam envelopes e subdivisões de acordo com o arranjo de cada tema.
A primeira imagem do drop entra na hora; as demais passagens dissolvem a
última imagem completa, em vez de recortá-la numa diagonal. A passagem
reaproveita um buffer já existente e só pinta um tema novo por atualização.

## Testes

- `rustc --edition 2021 --test src/led_layout.rs -o /tmp/led-test && /tmp/led-test`
  verifica simetria das margens, a tipografia e o peso da transição.
- `python tools/qa_led_layout.py --out /tmp/telao` executa os 24 renderizadores
  reais mais a expansão do atlas com sinais de música simulados e gera PPMs.
  O ensaio CPU isolado não equivale a medir o FPS no navegador.
- No site de QA, `?qa=1,state=drop,program=23,cam=5` enquadra o tema Catedral
  parado na seleção. O show normal não expõe um seletor extra de palco ou modo.

O Bridge 0.16.0, o palco, a câmera e as torres continuam na versão anterior.
