# ADR-002: Reprodução Contínua de Samples — Modo A (DEC-01)

- **Status:** Aprovado pelo Proprietário
- **Decisão:** Adotar o **Modo A — Audição Automática Imediata**. Enquanto o estado de reprodução estiver ativo, navegar com setas ↑/↓ interrompe imediatamente o sample anterior (com micro-fade anti-click) e reproduz o novo automaticamente. Quando pausado/parado, as setas navegam silenciosamente.
- **Extensibilidade:** O contrato do reprodutor prevê estratégia de disparo (`PlaybackStartMode::Immediate`), reservando o Modo B (troca sincronizada por compasso) para evolução futura após consolidação do motor de BPM/time-stretching.
