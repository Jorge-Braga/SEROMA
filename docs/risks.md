# Matriz de Riscos Técnicos — SEROMA

| ID | Risco | Impacto | Mitigação |
|---|---|---|---|
| **R1** | Conflito de driver de áudio no Windows (DAW em ASIO exclusivo bloqueando WASAPI) | Crítico | Usar saída WASAPI Shared com fallback gracioso e diagnóstico claro na barra de status; documentar uso com FL Studio ASIO / interfaces multi-client. |
| **R2** | Drag-and-drop nativo bloqueado por UIPI (DAW como Administrador) ou leitura tardia de `.mid` temporário | Crítico | Implementar drag-out nativo OLE (`CF_HDROP`) na Etapa 1; manter `.mid` temporário vivo durante a sessão; alertar sobre privilégios elevados. |
| **R3** | Latência de pré-escuta > 100 ms | Alto | Stream de saída de áudio sempre aberto e aquecido; decodificação rápida + micro-fade anti-click de 3–5 ms + cancellation token em rajada. |
| **R4** | Bibliotecas grandes (50k–200k samples) travando UI | Alto | Scanner assíncrono incremental, SQLite WAL + FTS5, lista virtualizada e cache compacto de picos de waveform. |
| **R5** | Contaminação de licença por dependências GPL/AGPL | Alto | Política estrita de aceitar apenas dependências permissivas (MIT, Apache-2.0, BSD, ISC, Zlib, CC0). |
| **R6** | Sobrescrita acidental de originais ou colisão de versões MIDI | Crítico | Originais sempre abertos em modo somente leitura; versionamento `max + 1` gravado com criação exclusiva (`create_new(true)`). |
| **R7** | Poluição visual ou divergência entre ambientes | Médio | Design System centralizado em `tokens.css` e `src/shared/ui/` conforme DEC-04. |
