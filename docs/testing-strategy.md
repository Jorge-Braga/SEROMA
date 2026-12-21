# Estratégia de Testes e Evidências — SEROMA

## Regra de Ouro

**Nunca declarar algo como testado quando tiver sido apenas inspecionado.** Todo relatório distingue:
1. **Verificado por execução automatizada** (comando e saída real registrados).
2. **Verificado por inspeção estática** (leitura de código, checagem de acoplamento/licenças).
3. **Pendente de validação prática assistida pelo proprietário** (audição subjetiva, drag-and-drop ao vivo em Ableton Live e FL Studio).

## Camadas de Teste

1. **Testes Unitários Rust (`cargo test`):** migrações SQLite, persistência de sessão, extração de metadados, cálculo de picos de waveform, versionamento MIDI, quantização, transposição, Command Pattern (Undo/Redo), parser/writer SMF.
2. **Testes Unitários e de Interface (`vitest` + Testing Library):** navegação entre ambientes, atalhos de teclado (`Ctrl+1`/`Ctrl+2`), painéis redimensionáveis, filtros, seleção em lote, agrupamento visual de versões MIDI.
3. **Testes de Integração com Fixtures Reais (`tests/fixtures/`):** hash SHA-256 antes/depois garantindo zero alteração nos arquivos originais, round-trip de edição MIDI multipista, resiliência a arquivos corrompidos.
4. **Qualidade Estática:** `cargo clippy --all-targets -- -D warnings`, `tsc --noEmit`, `eslint src`, `npm run build`.
5. **Medições de Desempenho:** latência de disparo de áudio (meta ~100 ms), indexação em lote e uso de memória.
