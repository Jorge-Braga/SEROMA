# Contratos IPC v1 (Integração Completa — Etapas 0 a 6)

Todos os comandos estão registrados em `src-tauri/src/lib.rs` e encapsulados exclusivamente em `src/shared/ipc/client.ts`.

## Sistema, Sessão e Áudio
- `app_get_bootstrap_info() -> BootstrapInfo`
- `session_get_state() -> SessionState`
- `session_save_state(session: SessionState) -> ()`
- `audio_get_metrics() -> AudioMetrics`
- `audio_get_warning() -> Option<String>`

## Ambiente 1 — Sample Browser (isolado)
- `sample_browser_get_status() -> ModuleStatus`
- `sample_scan_folder(folder_path) -> ScanReport`
- `sample_list_roots() -> Vec<String>`
- `sample_list_folders() -> Vec<FolderNode>`
- `sample_query(filter: SampleQueryFilter) -> Vec<SampleItem>`
- `sample_get_waveform(sample_id, path, fingerprint, buckets) -> WaveformData`
- `sample_play(index, path) -> SampleTransportState`
- `sample_play_bpm(index, path, original_bpm, target_bpm) -> SampleTransportState`
- `sample_navigate(paths, delta) -> SampleTransportState`
- `sample_toggle_play() -> SampleTransportState`
- `sample_stop() -> SampleTransportState`
- `sample_set_loop(enabled) -> SampleTransportState`
- `sample_seek(ratio) -> ()`
- `sample_toggle_favorite(path) -> bool`
- `sample_list_categories() -> Vec<VirtualCategory>`
- `sample_create_category(name, kind, parent_id) -> VirtualCategory`
- `sample_rename_category(category_id, new_name) -> ()`
- `sample_delete_category(category_id) -> ()`
- `sample_assign_categories_batch(sample_ids, category_ids) -> usize`
- `sample_update_metadata_batch(sample_ids, patch) -> usize`
- `sample_drag_to_daw(path) -> DragOutcome`

## Ambiente 2 — MIDI Explorer (isolado)
- `midi_explorer_get_status() -> ModuleStatus`
- `midi_scan_folder(folder_path) -> Vec<MidiVersionGroup>`
- `midi_list_roots() -> Vec<String>`
- `midi_open_file(path) -> MidiEditorSnapshot`
- `midi_get_snapshot() -> Option<MidiEditorSnapshot>`
- `midi_play(loop_enabled) -> AudioMetrics`
- `midi_preview_note(pitch, velocity, instrument) -> ()`
- `midi_stop() -> ()`
- `midi_set_active_track(track_index) -> MidiEditorSnapshot`
- `midi_set_track_instrument(track_index, instrument) -> MidiEditorSnapshot`
- `midi_toggle_mute(track_index) -> MidiEditorSnapshot`
- `midi_toggle_solo(track_index) -> MidiEditorSnapshot`
- `midi_add_note(track_index, pitch, start_tick, duration_ticks, velocity) -> MidiEditorSnapshot`
- `midi_delete_notes(track_index, note_ids) -> MidiEditorSnapshot`
- `midi_move_notes(track_index, note_ids, delta_ticks, delta_semitones) -> MidiEditorSnapshot`
- `midi_resize_notes(track_index, note_ids, delta_duration_ticks) -> MidiEditorSnapshot`
- `midi_set_velocity(track_index, note_ids, velocity) -> MidiEditorSnapshot`
- `midi_transpose(track_index, note_ids, semitones) -> MidiEditorSnapshot`
- `midi_quantize(track_index, note_ids, grid, strength) -> MidiEditorSnapshot`
- `midi_undo() -> MidiEditorSnapshot`
- `midi_redo() -> MidiEditorSnapshot`
- `midi_drag_to_daw() -> (DragOutcome, MidiEditorSnapshot)`
- `midi_save_version(alternative_folder) -> (String, MidiEditorSnapshot)`
- `midi_dismiss_save_offer() -> MidiEditorSnapshot`
