# Roadmap Incremental — SEROMA

| Etapa | Nome | Escopo Resumido | Status |
|---|---|---|---|
| **Etapa 0** | Fundação e Governança | Estrutura Tauri v2 + Rust (`seroma-core`) + React/TS + SQLite WAL + Design System DEC-04 + testes e docs | **Concluída** (`adcedef`) |
| **Etapa 1** | Prova Técnica de Risco Crítico | Motor de áudio WASAPI aquecido, decodificador WAV/AIFF, micro-fade anti-click 4ms, medição de latência (<100ms), temporários de sessão e drag-and-drop OLE (`CF_HDROP`) | **Concluída** (`d6c363d`) |
| **Etapa 2** | Sample Browser — Core | Pastas físicas, scanner incremental paralelo (`rayon`), fingerprint de reconciliação, cache de waveforms em SQLite e Modo A (DEC-01) | **Concluída** (`8d93297`) |
| **Etapa 3** | Sample Browser — Organização e BPM | Metadados RIFF + heurística de nome/pasta, busca FTS5, filtros combinados, favoritos, categorias virtuais editáveis, classificação em lote e time-stretch WSOLA preservando tonalidade | **Concluída** (`70d697e`) |
| **Etapa 4** | MIDI Explorer — Navegação, Síntese e Roll | Biblioteca MIDI, parser/writer SMF tipo 0/1 multipista e 5 instrumentos internos (Piano, Baixo, Guitarra, Bateria GM, Synth) com Mute/Solo | **Concluída** (`81d97d7`) |
| **Etapa 5** | MIDI Explorer — Edição e Versionamento | Edição não destrutiva (notas, acordes, duração, velocidade), quantização, transposição, Undo/Redo (`MidiTransform`), drag DAW sem salvamento prévio + oferta pós-arraste e versionamento `max + 1` com agrupamento visual opcional (DEC-02/DEC-03) | **Concluída** (`6d0d494`) |
| **Etapa 6** | Polimento, Resiliência e Integração | Backup SQLite rotativo (`VACUUM INTO`), testes E2E (SHA-256 originais, 120 samples, sessão/rascunhos), `symphonia` (MP3/FLAC/OGG), IPC completo, UI DEC-04 (Waveform + Piano Roll Canvas 2D), Vitest/ESLint/TS e `seroma.exe` compilado | **Concluída (pronto para validação prática em Ableton Live e FL Studio)** |
