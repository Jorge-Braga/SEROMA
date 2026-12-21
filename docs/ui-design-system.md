# Design System Minimalista — SEROMA (DEC-04)

> *"Minimalismo não é ausência de recursos. É ausência de obstáculos entre o músico e sua criatividade."*

## Diretrizes Visuais

- Tema escuro sóbrio projetado para uso prolongado ao lado de Ableton Live e FL Studio.
- Zero cores hardcoded nos componentes: todos os valores derivam de `src/styles/tokens.css`.
- Tipografia limpa sans-serif para interface e monospace para valores musicais (BPM, duração, velocidade MIDI, contagem).
- Ícones consistentes via `lucide-react` (licença ISC).
- Zero animações decorativas; transições puramente funcionais (`<= 100ms`).
- Navegação integral por teclado com anel de foco visível e atalhos curtos (`Ctrl+1`, `Ctrl+2`, setas, `Espaço`).

## Paleta Base Aprovada

| Token | Hex | Uso |
|---|---|---|
| `--bg-app` | `#111317` | Fundo principal do aplicativo |
| `--bg-panel` | `#171A20` | Painéis laterais e superfícies de trabalho |
| `--bg-elevated` | `#1F232B` | Barras de ferramentas, controles e estados hover |
| `--border-subtle` | `#2A2F3A` | Divisórias discretas de 1px |
| `--text-primary` | `#ECEFF4` | Texto principal |
| `--text-secondary` | `#9BA3B4` | Rótulos e metadados secundários |
| `--text-muted` | `#6C7486` | Dicas e elementos inativos |
| `--accent-primary` | `#E0A44B` | Destaque âmbar (reprodução ativa, waveform, seleção) |
| `--accent-midi` | `#58B4D1` | Destaque ciano suave de apoio no MIDI Explorer |
| `--status-ok` | `#4CAF7D` | Estado saudável / operação concluída |
| `--status-warn` | `#E0A44B` | Atenção / aviso não bloqueante |
| `--status-error` | `#D96B6B` | Erro |

## Componentes Reutilizáveis (`src/shared/ui/`)

- `AppShell`: moldura unificada (TopBar 42px + Main + StatusBar 26px).
- `EnvironmentSwitcher`: alternador limpo entre Sample Browser e MIDI Explorer.
- `ResizableSplitPane`: painéis redimensionáveis horizontais/verticais com limites seguros e persistência em sessão.
- `Toolbar`, `IconButton`, `Badge`, `EmptyState`, `StatusBar`, `ToastNotice`.
