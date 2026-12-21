# Roadmap Incremental — SEROMA

| Etapa | Nome | Escopo Resumido | Status |
|---|---|---|---|
| **Etapa 0** | Fundação e Governança | Estrutura Tauri v2 + Rust + React/TS + SQLite WAL + Design System DEC-04 + testes e docs | Em execução |
| **Etapa 1** | Prova Técnica de Risco Crítico | Motor de áudio aquecido (`cpal` + `symphonia`), micro-fade anti-click, medição de latência (~100 ms), drag-and-drop nativo de `.wav` e `.mid` temporário | Pendente |
| **Etapa 2** | Sample Browser — Core | Pastas físicas, scanner em background, lista virtualizada com mini waveforms, waveform ampliada, cache de picos, navegação por teclado e audição contínua Modo A (DEC-01) | Pendente |
| **Etapa 3** | Sample Browser — Organização e BPM | Busca instantânea (FTS5), filtros (gênero, instrumento, BPM, tonalidade), metadados + heurística de nome, favoritos, categorias/subcategorias virtuais editáveis, lote e ajuste manual de BPM preservando tonalidade | Pendente |
| **Etapa 4** | MIDI Explorer — Navegação, Síntese e Roll | Biblioteca MIDI, parser SMF multipista, síntese interna (Piano, Baixo, Guitarra, Bateria, Synth), Mute/Solo por pista e visualização no Piano Roll Canvas 2D | Pendente |
| **Etapa 5** | MIDI Explorer — Edição e Versionamento | Edição não destrutiva (notas, acordes, duração, velocidade), quantização, transposição, Undo/Redo (Command Pattern + `MidiTransform`), drag-and-drop sem salvamento prévio, oferta pós-arraste e versionamento `max + 1` com agrupamento visual opcional (DEC-02 e DEC-03) | Pendente |
| **Etapa 6** | Polimento, Resiliência e Empacotamento | Recuperação de sessões, autosave de rascunhos MIDI, backup SQLite, atalhos completos, revisão de desempenho e build executável Windows | Pendente |
