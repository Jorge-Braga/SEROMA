# ADR-003: Versionamento MIDI e Escopo Inicial de Progressões (DEC-02 e DEC-03)

- **Status:** Aprovado pelo Proprietário
- **Decisão (Versionamento):** Preservar o original integralmente. Primeira edição salva: `Nome edit.mid`. Seguintes: `Nome edit 01.mid`, `Nome edit 02.mid`... Reconhecer sempre a raiz sem concatenação e utilizar **maior número existente + 1** com criação exclusiva (`create_new(true)`) na mesma pasta do original. Agrupamento visual opcional por botão sem alterar arquivos físicos. Exportação drag-and-drop sem salvamento prévio com oferta não bloqueante pós-arraste.
- **Decisão (Progressões):** Escopo inicial focado em Piano Roll completo para notas/acordes, duração, velocidade, transposição, quantização e Undo/Redo via Command Pattern e interface `MidiTransform`, reservando assistentes harmônicos e geradores automáticos para extensões futuras.
