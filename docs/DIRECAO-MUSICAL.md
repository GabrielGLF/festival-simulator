# Direção musical do show original

- **Preparação:** posição da frase, tendência de energia e previsão do Bridge preparam o enquadramento. Os feixes se concentram e o telão perde brilho gradualmente, sem esconder o desenho.
- **Falso drop:** um horário previsto não basta para soltar fogo, CO₂, confete ou cortar de câmera. Se o impacto não chega, o plano e o tema respiram por até alguns tempos antes de voltar ao arranjo atual.
- **Impacto real:** a confirmação explícita do Bridge (inclusive em um drop sem subgrave) ou a volta audível de kick/grave/energia perto da previsão libera o cue forte. A mesma entrada alimenta palco, telão, lasers e câmera. As rajadas de agudos e médios continuam nos microataques já existentes; isoladamente não disparam pirotecnia.
- **Frases e ritmo:** a posição de frase da faixa organiza as trocas de planos e paleta. A densidade de kicks e viradas altera a varredura dentro do compasso, sem alocar objetos ou criar uma segunda cena.
- **Controle manual e FPV:** preservados. Durante um voo, uma entrada do drop acontece dentro do próprio plano. Ao voltar de uma aba oculta, cues passados não são repetidos.

A análise acontece em tempo real; não presume conhecer o áudio futuro. A previsão é tratada como intenção visual, não como prova de impacto. O Bridge permanece compatível.

## Validação

`rustc --edition=2021 --test src/show_director.rs -o /tmp/festival-director-test && /tmp/festival-director-test`

`python tools/qa_led_layout.py --out /tmp/festival-directed-led-qa`

No browser, use `?qa=1,director=1` sem forçar `state`. A telemetria local `window.__festivalShowDirection` acompanha preparação, suspensão e entradas confirmadas; ela só é atualizada nessa configuração explícita de QA. No HUD normal, `drops` é o contador de impactos confirmados desde que a página abriu e `drop_beat` guarda o último tempo correspondente, para o aftermovie.
