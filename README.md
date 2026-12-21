# SEROMA — Sample & MIDI Explorer

> **SEROMA — Homenagem a SEbastião ROdrigues MAia**, o grande **Tim Maia**, o maior Soul Man da música brasileira.
>
> *A música é de todos, a criatividade é de cada um.*

**SEROMA** é um aplicativo desktop leve, offline e gratuito destinado à exploração, audição, organização e edição não destrutiva de **samples** e **arquivos MIDI**.

Seu nome é a abreviatura em homenagem a **SE**bastião **RO**drigues **MA**ia (**Tim Maia**).

---

## Sobre este Projeto e Créditos

> **Nota do idealizador:** Eu **não sou programador**. Tudo o que está neste repositório nasceu como **soluções práticas encontradas para problemas cotidianos** de quem produz música e lida diariamente com grandes bibliotecas de samples e arquivos MIDI.
>
> Idealizado e dirigido por **Jorge Braga**, desenvolvido por **Antigravity (Google DeepMind)** com a ajuda do **Microsoft Copilot** na consultoria, concepção e especificação.

O SEROMA não pretende substituir uma DAW. Seu propósito é oferecer um ambiente rápido, minimalista e criativo para descobrir, experimentar, organizar e preparar materiais musicais que serão levados para DAWs como **Ableton Live**, **FL Studio** e outras — sempre preservando intactos os arquivos originais.

---

## Dois Ambientes Independentes

### 1. Sample Browser
- Navegação direta pelas raízes físicas do computador e HDs externos (sem obrigar classificação prévia).
- Indexação incremental em segundo plano no SQLite (FTS5) com cache de waveforms.
- Lista com mini-waveforms, ordenação (`Sample`, `Time`, `Key`, `BPM`), visualização ampliada e faixa de informações técnicas com edição local (sem tocar no arquivo original).
- **Audição automática imediata por teclado (Modo A):** navegue com as setas `↑`/`↓` ouvindo sem estalos e sem precisar clicar Play novamente.
- **Filtros rápidos (independentes ou combinados):** busca por nome, `Todos / Loops / One-shots`, faixa de `BPM mín–máx` e grade clicável de **24 tonalidades** (`C..B` e `Cm..Bm`, incluindo enarmônicos).
- **Favoritos e Elementos virtuais expansíveis** (`Drums → Kick/Snare/...`, `Cordas → Bass/Guitar/Violão/...`) com **subpastas de gênero editáveis** dentro de cada elemento (ex.: `Kick → Funk / House / Jazz`), permitindo multi-alocação sem duplicar arquivos físicos.
- Ajuste manual de BPM (time-stretching preservando tonalidade), copiar/colar físico entre HDs sem sobrescrever e **drag-and-drop nativo para a DAW**.

### 2. MIDI Explorer
- Navegação por bibliotecas MIDI com **índice SQLite + FTS5** (pensado para centenas de milhares de arquivos `.mid` em um ou vários HDs).
- **Busca independente ou combinada** por nome, faixa de `BPM mín–máx` e grade clicável de **24 tonalidades**.
- **Piano Roll integrado** com suporte multipista, Mute/Solo e **5 instrumentos internos** (Piano, Baixo, Guitarra, Bateria e Synth).
- **Linha verde de alto contraste** acompanhando em tempo real a evolução das notas tocadas, régua de compassos clicável para seek e **função Loop alinhada ao compasso** atualizada ao vivo enquanto você testa edições.
- Edição não destrutiva (adicionar/remover notas, velocity, transposição, quantização, Undo/Redo), exportação por drag-and-drop sem exigir salvamento prévio e **versionamento sequencial automático** (`Nome.mid` → `Nome edit.mid` → `Nome edit 01.mid`...) sem jamais sobrescrever o original.

### Interface e Idiomas
- Tema escuro minimalista projetado para uso prolongado ao lado de uma DAW, com painéis redimensionáveis e atalhos de teclado (`Ctrl+1` Samples · `Ctrl+2` MIDI · `Espaço` Play/Pause).
- **6 idiomas** selecionáveis diretamente na barra superior: **Português**, **English**, **Español**, **Français**, **Italiano** e **中文**.

---

## Stack Tecnológica

- **Núcleo nativo:** Tauri v2 + Rust + SQLite (modo WAL + FTS5)
- **Áudio:** WASAPI Shared no Windows e CoreAudio no macOS (`cpal`); decodificadores WAV, AIFF, FLAC, MP3 e OGG
- **Interface:** TypeScript + React + Canvas 2D
- **Plataformas:** Windows (Portátil e Instalador) e macOS Universal (`.dmg` — Apple Silicon M1–M4 + Intel)

---

## Como Usar (Portátil Windows e macOS `.dmg`)

### Windows — Versão Portátil (sem instalação)
1. Baixe e extraia `SEROMA-Portable-win-x64.zip` (ou gere localmente com `powershell -ExecutionPolicy Bypass -File .\scripts\package-portable.ps1`).
2. Mantenha `seroma.exe` junto do arquivo `portable.txt` (ou da pasta `seroma-data/`).
3. Dê dois cliques em **`seroma.exe`** — todo o banco de dados (`seroma.db`), favoritos, subpastas de gênero e cache de waveforms ficam salvos dentro de `seroma-data/` ao lado do executável, prontos para levar no pendrive ou HD externo de samples para qualquer PC.
   - *(Se preferir o modo instalado padrão, basta remover `portable.txt` e a pasta `seroma-data/` que o SEROMA passa a salvar em `%APPDATA%`.)*
4. Na primeira execução em um PC novo, se o **Windows Defender SmartScreen** exibir aviso (comum em apps gratuitos sem certificado pago), clique em **Mais informações → Executar assim mesmo**.

### macOS — Versão Universal (`.dmg` — Apple Silicon e Intel)
1. Baixe **`SEROMA_universal.dmg`** na página de **Releases** do GitHub.
2. Abra o `.dmg` e arraste **SEROMA** para a pasta **Aplicativos** (*Applications*).
3. Na primeira abertura, caso o macOS Gatekeeper exiba aviso de *"desenvolvedor não identificado"* (padrão em softwares gratuitos sem assinatura paga da Apple Developer), clique com o **botão direito** no ícone do SEROMA em Aplicativos → **Abrir** (ou execute `xattr -cr /Applications/SEROMA.app` no Terminal).

---

## Como Executar em Desenvolvimento

Pré-requisitos: Rust (`rustup` + `cargo`), Microsoft C++ Build Tools (MSVC no Windows), Node.js LTS e WebView2.

```powershell
npm install
npm run typecheck
npm run lint
npm run test
cargo test --manifest-path crates/seroma-core/Cargo.toml
npm run tauri -- build --debug --no-bundle
```

No Windows, após compilar, você pode abrir o aplicativo sem janela de console dando dois cliques em `Abrir-SEROMA.vbs`.

---

## Documentação de Engenharia

A documentação técnica, decisões arquiteturais (ADRs), contratos IPC e plano incremental estão em [`docs/`](docs/).

---

## Política de Uso e Distribuição

O texto jurídico definitivo da licença do SEROMA encontra-se **em avaliação** (por isso o projeto não é declarado como *open source* certificado pela OSI nesta fase; consulte [`docs/licensing-policy.md`](docs/licensing-policy.md)). Os termos de uso seguem a mesma diretriz do **Rename Everything**, acrescidos da liberação total para produções musicais:

- **Sempre livre e gratuito** para uso pessoal, educacional, acadêmico, sem fins lucrativos e **produção musical profissional** (músicos e produtores podem comercializar livremente todas as músicas e obras criadas com auxílio do SEROMA).
- **Código-fonte publicamente acessível** para estudo, modificação e compartilhamento sob os mesmos termos, preservando sempre os créditos e avisos de autoria.
- **Comercialização do aplicativo** (ou de versões derivadas / apropriação proprietária) **somente mediante autorização expressa por escrito** do mantenedor (**Jorge Braga**).
- Fornecido **"no estado em que se encontra" (AS IS)** — embora o SEROMA seja construído para jamais modificar seus arquivos originais, recomenda-se manter backups das suas bibliotecas.

---

**Desejo a todos ótimas e inspiradas produções!**
Toda crítica e sugestão construtiva é muito bem-vinda.

**Viva la vida. Grato.**
