# Contratos IPC v0 (Etapa 0 — Fundação)

Todos os comandos são registrados em `src-tauri/src/lib.rs` e consumidos exclusivamente por `src/shared/ipc/client.ts`.

## Tipos Compartilhados

- `EnvironmentId`: `"sample_browser" | "midi_explorer"`
- `BootstrapInfo`: `{ app_name: string, version: string, db_schema_version: number, platform: string, environments: EnvironmentId[] }`
- `SessionState`: `{ active_environment: EnvironmentId, sample_sidebar_width: number, sample_inspector_height: number, midi_sidebar_width: number }`
- `ModuleStatus`: `{ module: EnvironmentId, ready: boolean, stage: string, message: string }`

## Comandos

1. `app_get_bootstrap_info() -> BootstrapInfo`
2. `session_get_state() -> SessionState`
3. `session_save_state(state: SessionState) -> Result<(), AppError>`
4. `sample_browser_get_status() -> ModuleStatus`
5. `midi_explorer_get_status() -> ModuleStatus`
