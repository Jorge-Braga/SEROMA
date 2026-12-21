# ADR-001: Stack Tecnológica — Tauri v2, Rust, TypeScript/React, Canvas 2D e SQLite

- **Status:** Aprovado pelo Proprietário
- **Contexto:** O SEROMA precisa rodar ao lado de DAWs pesadas (Ableton Live, FL Studio) no Windows com baixo consumo de RAM, pré-escuta de áudio ~100 ms, drag-and-drop nativo, interface moderna minimalista e executável leve.
- **Decisão:** Adotar Tauri v2 com núcleo nativo em Rust (`cpal`, `symphonia`, `midly`, `rusqlite` bundled), frontend em TypeScript/React + Canvas 2D e banco local SQLite em modo WAL.
- **Consequências:** Baixo uso de memória, zero dependência de FFmpeg/DLLs externas, separação limpa de domínios e 100% compatibilidade com dependências de licença permissiva.
