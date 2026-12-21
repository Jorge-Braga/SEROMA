# Arquitetura do SEROMA

## Visão Geral

O SEROMA adota uma arquitetura modular de baixo acoplamento construída sobre **Tauri v2**, **Rust** (núcleo nativo de alto desempenho e baixa latência), **TypeScript/React + Canvas 2D** (interface minimalista) e **SQLite em modo WAL** (persistência local não destrutiva).

## Isolamento de Domínios

O aplicativo é composto por **dois ambientes funcionais independentes** que não se importam mutuamente:

1. **Sample Browser (`src-tauri/src/sample_browser` + `src/features/sample-browser`)**:
   - Navegação de pastas físicas, indexação em background, leitura e inferência de metadados, geração/cache de waveforms, reprodução imediata (Modo A), organização virtual (categorias, favoritos, lote) e ajuste manual de BPM com time-stretching preservando tonalidade.
2. **MIDI Explorer (`src-tauri/src/midi_explorer` + `src/features/midi-explorer`)**:
   - Navegação de bibliotecas MIDI, parsing/escrita SMF multipista, síntese interna (Piano, Baixo, Guitarra, Bateria, Synth), Piano Roll Canvas 2D, edição não destrutiva com Undo/Redo (Command Pattern), transposição, quantização, exportação por drag-and-drop e versionamento sequencial automático sem colisões.

Ambos compartilham exclusivamente uma camada enxuta de infraestrutura (`shared/`):
- `shared/audio_engine`: saída de áudio única aquecida (`cpal`), mixer, micro-fade anti-click e motor de síntese interna.
- `shared/storage`: SQLite WAL, migrações versionadas, sessões, categorias virtuais, favoritos e metadados locais.
- `shared/os_bridge`: drag-and-drop nativo para DAWs (Windows prioritário, portável para macOS/Linux) e ciclo de vida seguro de arquivos temporários.
- `shared/contracts` e `shared/error`: DTOs IPC tipados e tratamento padronizado de erros (`AppError`).

## Regras Arquiteturais Obrigatórias

- Zero importação cruzada entre `sample_browser` e `midi_explorer` (backend e frontend).
- A UI comunica-se com o núcleo exclusivamente pelo cliente centralizado `src/shared/ipc/client.ts`.
- Arquivos originais de áudio e MIDI **nunca** são modificados ou sobrescritos.
- Somente dependências com licenças permissivas (MIT, Apache-2.0, BSD, ISC, Zlib, CC0) são aceitas; dependências GPL/LGPL/AGPL são proibidas.
