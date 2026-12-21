# SEROMA

> **Menos cliques, mais música.**
> **A música é de todos, a criatividade é de cada um.**

Aplicativo desktop de código-fonte publicamente acessível *(licença definitiva em avaliação jurídica)* destinado à exploração, audição, organização e edição não destrutiva de samples e arquivos MIDI.

Seu nome homenageia **Sebastião Rodrigues Maia — Tim Maia**.

O SEROMA não pretende substituir uma DAW. Seu propósito é oferecer um ambiente rápido, minimalista e criativo para descobrir, experimentar e preparar materiais musicais que posteriormente serão utilizados em DAWs como Ableton Live e FL Studio.

## Dois Ambientes Independentes

- **Sample Browser:** navegação por pastas físicas, indexação em segundo plano, miniaturas e visualização ampliada de waveform, audição automática imediata por teclado (Modo A), busca, filtros, categorias virtuais editáveis, ajuste manual de BPM com preservação de tonalidade e drag-and-drop para a DAW — sempre preservando intactos os arquivos originais.
- **MIDI Explorer:** navegação por bibliotecas MIDI, suporte multipista, síntese interna (Piano, Baixo, Guitarra, Bateria e Synth), Piano Roll com edição não destrutiva, transposição, quantização, Undo/Redo, exportação por drag-and-drop sem salvamento prévio e versionamento sequencial automático sem colisões.

## Stack Tecnológica

- **Núcleo nativo:** Tauri v2 + Rust + SQLite (modo WAL)
- **Interface:** TypeScript + React + Canvas 2D (Design System minimalista escuro — DEC-04)
- **Plataforma prioritária na v1:** Windows (arquitetura portável para macOS/Linux)

## Como Executar em Desenvolvimento

Pré-requisitos: Rust (`rustup` + `cargo`), Microsoft C++ Build Tools (MSVC no Windows), Node.js LTS e WebView2.

```powershell
npm install
npm run typecheck
npm run lint
npm run test
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri dev
```

## Documentação de Engenharia

Toda a documentação técnica, decisões arquiteturais (ADRs), contratos IPC, roadmap e relatórios de supervisão estão em [`docs/`](docs/).

## Licenciamento

O licenciamento definitivo do SEROMA está atualmente **em avaliação jurídica** (não é declarado como open source certificado pela OSI nesta fase). Consulte [`docs/licensing-policy.md`](docs/licensing-policy.md) para os 8 princípios definidos pelo proprietário.
