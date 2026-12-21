# Entorno do Festival

O mesmo show ganhou uma praça do parque: estação **Orbit**, linha
**Orbital** e o espetáculo **Nova**. Não há outro palco nem perfil gráfico.

- A roda usa aro com estrutura aparente, barras de LED, cabines que ficam
  niveladas e uma estação com acesso, fila e letreiro aceso.
- A montanha-russa mantém o trajeto em movimento. A pista em primeiro plano
  tem trilhos contínuos, estação com arquibancada de acesso e vagões articulados.
- O foguete é um objeto visual do festival. A textura do corpo, os jatos visuais
  e a fumaça receberam materiais novos sem alterar o roteiro do lançamento.
- O DJ tem braços articulados. Os comandos do Bridge movem o fader e influenciam
  os gestos; não há captura das mãos nem transmissão de câmera.

## QA

Use `tools/test_midway_views.py URL --shots /tmp/midway --backend webgpu`
para capturar roda, estação, montanha-russa, foguete na plataforma e lançamento,
e cabine. As câmeras `qa=1,parkview=...` são internas e não mudam os controles
ou as câmeras do show. Compare quadros temporizados em uma sessão sem QA para
medir desempenho com antialiasing e resolução nativos.
