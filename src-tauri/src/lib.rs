use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use seroma_core::midi_explorer::editor::{
    clear_midi_draft, load_midi_draft, save_midi_draft, MidiEditorSession, MidiEditorSnapshot,
    MoveNotesTransform, QuantizeGrid, QuantizeTransform, ResizeNotesTransform,
    SetVelocityTransform, TransposeTransform,
};
use seroma_core::midi_explorer::library::{
    add_midi_root, index_midi_folder, list_midi_roots, query_indexed_midis, remove_midi_root,
    scan_midi_paths, scan_midi_paths_shallow, upsert_single_midi_file, MidiIndexReport,
    MidiQueryFilter, MidiQueryResult,
};
use seroma_core::midi_explorer::model::InternalInstrument;
use seroma_core::midi_explorer::synth::{
    render_midi_document_with_loop, render_single_note_preview,
};
use seroma_core::midi_explorer::versioning::{
    group_midi_versions, save_versioned_midi_in_folder, MidiVersionGroup,
};
use seroma_core::sample_browser::catalog::{
    assign_categories_batch, create_genre_with_subfolders, create_virtual_category,
    delete_virtual_category, list_virtual_categories, query_samples, rename_virtual_category,
    toggle_sample_favorite, unassign_category_from_sample, update_metadata_overrides_batch,
    SampleItem, SampleMetadataPatch, SampleQueryFilter, VirtualCategory,
};
use seroma_core::sample_browser::player::{SampleBrowserPlayer, SampleTransportState};
use seroma_core::sample_browser::scanner::{
    add_sample_root, list_physical_folders, list_sample_roots, remove_sample_root,
    scan_sample_folder, scan_sample_folder_shallow, FolderNode, ScanReport,
};
use seroma_core::sample_browser::waveform::{get_or_compute_waveform, WaveformData};
use seroma_core::shared::audio_engine::mixer::AudioMetrics;
use seroma_core::shared::audio_engine::AudioEngine;
use seroma_core::shared::contracts::{BootstrapInfo, ModuleStatus, SessionState};
use seroma_core::shared::error::{AppError, AppResult};
#[cfg(not(target_os = "macos"))]
use seroma_core::shared::os_bridge::drag_drop::start_native_file_drag;
use seroma_core::shared::os_bridge::drag_drop::DragOutcome;
use seroma_core::shared::os_bridge::fs_tree::{
    copy_files_to_folder, list_directory_children, list_system_roots, reveal_in_explorer, FsEntry,
};
use seroma_core::shared::os_bridge::temp_manager::SessionTempManager;
use seroma_core::shared::storage::Storage;
use tauri::{Manager, State};

pub struct AppState {
    pub storage: Arc<Storage>,
    pub audio: Arc<AudioEngine>,
    pub sample_player: Arc<Mutex<SampleBrowserPlayer>>,
    pub midi_editor: Mutex<Option<MidiEditorSession>>,
    pub temp_manager: SessionTempManager,
}

#[tauri::command]
fn app_get_bootstrap_info(state: State<'_, AppState>) -> BootstrapInfo {
    seroma_core::build_bootstrap_info(state.storage.schema_version())
}

#[tauri::command]
fn session_get_state(state: State<'_, AppState>) -> AppResult<SessionState> {
    state.storage.load_session()
}

#[tauri::command]
fn session_save_state(state: State<'_, AppState>, session: SessionState) -> AppResult<()> {
    state.storage.save_session(&session)
}

#[tauri::command]
fn audio_get_metrics(state: State<'_, AppState>) -> AppResult<AudioMetrics> {
    state.audio.metrics()
}

#[tauri::command]
fn audio_get_warning(state: State<'_, AppState>) -> Option<String> {
    state.audio.output_warning().map(|s| s.to_string())
}

#[tauri::command]
fn fs_list_system_roots() -> Vec<FsEntry> {
    list_system_roots()
}

#[tauri::command]
async fn fs_list_dir_children(dir_path: String) -> AppResult<Vec<FsEntry>> {
    tauri::async_runtime::spawn_blocking(move || list_directory_children(Path::new(&dir_path)))
        .await
        .map_err(|e| AppError::Internal(format!("Falha ao listar diretorio: {e}")))?
}

#[tauri::command]
fn fs_reveal_in_explorer(path: String) -> AppResult<()> {
    reveal_in_explorer(Path::new(&path))
}

#[tauri::command]
async fn fs_copy_files_to_folder(
    sources: Vec<String>,
    dest_dir: String,
) -> AppResult<Vec<String>> {
    tauri::async_runtime::spawn_blocking(move || {
        let src_paths: Vec<PathBuf> = sources.into_iter().map(PathBuf::from).collect();
        let copied = copy_files_to_folder(&src_paths, Path::new(&dest_dir))?;
        Ok(copied
            .into_iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect())
    })
    .await
    .map_err(|e| AppError::Internal(format!("Falha ao copiar arquivos: {e}")))?
}

// ============================================================================
// AMBIENTE 1: SAMPLE BROWSER
// ============================================================================

#[tauri::command]
fn sample_browser_get_status() -> ModuleStatus {
    seroma_core::sample_browser::build_status()
}

#[tauri::command]
async fn sample_scan_folder(
    state: State<'_, AppState>,
    folder_path: String,
) -> AppResult<ScanReport> {
    let storage = Arc::clone(&state.storage);
    tauri::async_runtime::spawn_blocking(move || {
        scan_sample_folder(&storage, Path::new(&folder_path))
    })
    .await
    .map_err(|e| AppError::Internal(format!("Falha no scan de pasta: {e}")))?
}

#[tauri::command]
async fn sample_browse_folder(
    state: State<'_, AppState>,
    folder_path: String,
) -> AppResult<ScanReport> {
    let storage = Arc::clone(&state.storage);
    tauri::async_runtime::spawn_blocking(move || {
        scan_sample_folder_shallow(&storage, Path::new(&folder_path))
    })
    .await
    .map_err(|e| AppError::Internal(format!("Falha ao navegar pasta: {e}")))?
}

#[tauri::command]
fn sample_pin_root(state: State<'_, AppState>, folder_path: String) -> AppResult<()> {
    add_sample_root(&state.storage, Path::new(&folder_path))
}

#[tauri::command]
fn sample_unpin_root(state: State<'_, AppState>, folder_path: String) -> AppResult<()> {
    remove_sample_root(&state.storage, Path::new(&folder_path))
}

#[tauri::command]
fn sample_list_roots(state: State<'_, AppState>) -> AppResult<Vec<String>> {
    list_sample_roots(&state.storage)
}

#[tauri::command]
fn sample_list_folders(state: State<'_, AppState>) -> AppResult<Vec<FolderNode>> {
    list_physical_folders(&state.storage)
}

#[tauri::command]
async fn sample_query(
    state: State<'_, AppState>,
    filter: SampleQueryFilter,
) -> AppResult<Vec<SampleItem>> {
    let storage = Arc::clone(&state.storage);
    tauri::async_runtime::spawn_blocking(move || query_samples(&storage, &filter))
        .await
        .map_err(|e| AppError::Internal(format!("Falha ao consultar samples: {e}")))?
}

#[tauri::command]
async fn sample_get_waveform(
    state: State<'_, AppState>,
    sample_id: i64,
    path: String,
    fingerprint: String,
    buckets: usize,
) -> AppResult<WaveformData> {
    let storage = Arc::clone(&state.storage);
    tauri::async_runtime::spawn_blocking(move || {
        get_or_compute_waveform(
            &storage,
            sample_id,
            Path::new(&path),
            &fingerprint,
            buckets.clamp(16, 1024),
        )
    })
    .await
    .map_err(|e| AppError::Internal(format!("Falha ao gerar waveform: {e}")))?
}

#[tauri::command]
async fn sample_play(
    state: State<'_, AppState>,
    index: usize,
    path: String,
) -> AppResult<SampleTransportState> {
    let audio = Arc::clone(&state.audio);
    let player_arc = Arc::clone(&state.sample_player);
    tauri::async_runtime::spawn_blocking(move || {
        let mut player = player_arc
            .lock()
            .map_err(|_| AppError::Internal("Lock sample_player falhou".into()))?;
        player.select_and_play(&audio, index, Path::new(&path))
    })
    .await
    .map_err(|e| AppError::Internal(format!("Falha ao reproduzir sample: {e}")))?
}

#[tauri::command]
async fn sample_play_bpm(
    state: State<'_, AppState>,
    index: usize,
    path: String,
    original_bpm: f64,
    target_bpm: f64,
) -> AppResult<SampleTransportState> {
    let audio = Arc::clone(&state.audio);
    let player_arc = Arc::clone(&state.sample_player);
    tauri::async_runtime::spawn_blocking(move || {
        let mut player = player_arc
            .lock()
            .map_err(|_| AppError::Internal("Lock sample_player falhou".into()))?;
        player.play_with_manual_bpm(&audio, index, Path::new(&path), original_bpm, target_bpm)
    })
    .await
    .map_err(|e| AppError::Internal(format!("Falha ao reproduzir sample BPM: {e}")))?
}

#[tauri::command]
async fn sample_navigate(
    state: State<'_, AppState>,
    paths: Vec<String>,
    delta: isize,
) -> AppResult<SampleTransportState> {
    let audio = Arc::clone(&state.audio);
    let player_arc = Arc::clone(&state.sample_player);
    tauri::async_runtime::spawn_blocking(move || {
        let mut player = player_arc
            .lock()
            .map_err(|_| AppError::Internal("Lock sample_player falhou".into()))?;
        let path_bufs: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
        player.navigate_by_keyboard(&audio, &path_bufs, delta)
    })
    .await
    .map_err(|e| AppError::Internal(format!("Falha ao navegar samples: {e}")))?
}

#[tauri::command]
fn sample_toggle_play(state: State<'_, AppState>) -> AppResult<SampleTransportState> {
    let mut player = state
        .sample_player
        .lock()
        .map_err(|_| AppError::Internal("Lock sample_player falhou".into()))?;
    player.toggle_play_pause(&state.audio)
}

#[tauri::command]
fn sample_stop(state: State<'_, AppState>) -> AppResult<SampleTransportState> {
    let mut player = state
        .sample_player
        .lock()
        .map_err(|_| AppError::Internal("Lock sample_player falhou".into()))?;
    player.stop(&state.audio)
}

#[tauri::command]
fn sample_set_loop(state: State<'_, AppState>, enabled: bool) -> AppResult<SampleTransportState> {
    let mut player = state
        .sample_player
        .lock()
        .map_err(|_| AppError::Internal("Lock sample_player falhou".into()))?;
    player.set_loop(&state.audio, enabled)
}

#[tauri::command]
fn sample_seek(state: State<'_, AppState>, ratio: f32) -> AppResult<()> {
    state.audio.seek_ratio(ratio)
}

#[tauri::command]
fn sample_toggle_favorite(state: State<'_, AppState>, path: String) -> AppResult<bool> {
    toggle_sample_favorite(&state.storage, &path)
}

#[tauri::command]
fn sample_list_categories(state: State<'_, AppState>) -> AppResult<Vec<VirtualCategory>> {
    list_virtual_categories(&state.storage)
}

#[tauri::command]
fn sample_create_category(
    state: State<'_, AppState>,
    name: String,
    kind: String,
    parent_id: Option<i64>,
) -> AppResult<VirtualCategory> {
    create_virtual_category(&state.storage, &name, &kind, parent_id)
}

#[tauri::command]
fn sample_create_genre_pack(
    state: State<'_, AppState>,
    genre_name: String,
) -> AppResult<VirtualCategory> {
    create_genre_with_subfolders(&state.storage, &genre_name)
}

#[tauri::command]
fn sample_unassign_category(
    state: State<'_, AppState>,
    sample_id: i64,
    category_id: i64,
) -> AppResult<usize> {
    unassign_category_from_sample(&state.storage, sample_id, category_id)
}

#[tauri::command]
fn sample_rename_category(
    state: State<'_, AppState>,
    category_id: i64,
    new_name: String,
) -> AppResult<()> {
    rename_virtual_category(&state.storage, category_id, &new_name)
}

#[tauri::command]
fn sample_delete_category(state: State<'_, AppState>, category_id: i64) -> AppResult<()> {
    delete_virtual_category(&state.storage, category_id)
}

#[tauri::command]
fn sample_assign_categories_batch(
    state: State<'_, AppState>,
    sample_ids: Vec<i64>,
    category_ids: Vec<i64>,
) -> AppResult<usize> {
    assign_categories_batch(&state.storage, &sample_ids, &category_ids)
}

#[tauri::command]
fn sample_update_metadata_batch(
    state: State<'_, AppState>,
    sample_ids: Vec<i64>,
    patch: SampleMetadataPatch,
) -> AppResult<usize> {
    update_metadata_overrides_batch(&state.storage, &sample_ids, &patch)
}

#[tauri::command]
async fn sample_drag_to_daw(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    path: String,
) -> AppResult<DragOutcome> {
    dispatch_native_file_drag(app, window, PathBuf::from(path))
}

// ============================================================================
// AMBIENTE 2: MIDI EXPLORER
// ============================================================================

#[tauri::command]
fn midi_explorer_get_status() -> ModuleStatus {
    seroma_core::midi_explorer::build_status()
}

#[tauri::command]
async fn midi_scan_folder(
    state: State<'_, AppState>,
    folder_path: String,
) -> AppResult<Vec<MidiVersionGroup>> {
    let storage = Arc::clone(&state.storage);
    tauri::async_runtime::spawn_blocking(move || {
        let root = Path::new(&folder_path);
        add_midi_root(&storage, root)?;
        let paths = scan_midi_paths(root);
        Ok(group_midi_versions(&paths))
    })
    .await
    .map_err(|e| AppError::Internal(format!("Falha no scan MIDI: {e}")))?
}

#[tauri::command]
async fn midi_browse_folder(
    folder_path: String,
    recursive: bool,
) -> AppResult<Vec<MidiVersionGroup>> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = Path::new(&folder_path);
        let paths = if recursive {
            scan_midi_paths(dir)
        } else {
            scan_midi_paths_shallow(dir)
        };
        Ok(group_midi_versions(&paths))
    })
    .await
    .map_err(|e| AppError::Internal(format!("Falha ao navegar pasta MIDI: {e}")))?
}

#[tauri::command]
async fn midi_index_folder(
    state: State<'_, AppState>,
    folder_path: String,
    recursive: bool,
) -> AppResult<MidiIndexReport> {
    let storage = Arc::clone(&state.storage);
    tauri::async_runtime::spawn_blocking(move || {
        index_midi_folder(&storage, Path::new(&folder_path), recursive)
    })
    .await
    .map_err(|e| AppError::Internal(format!("Falha ao indexar pasta MIDI: {e}")))?
}

#[tauri::command]
async fn midi_query_library(
    state: State<'_, AppState>,
    filter: MidiQueryFilter,
) -> AppResult<MidiQueryResult> {
    let storage = Arc::clone(&state.storage);
    tauri::async_runtime::spawn_blocking(move || query_indexed_midis(&storage, &filter))
        .await
        .map_err(|e| AppError::Internal(format!("Falha ao consultar biblioteca MIDI: {e}")))?
}

#[tauri::command]
fn midi_pin_root(state: State<'_, AppState>, folder_path: String) -> AppResult<()> {
    add_midi_root(&state.storage, Path::new(&folder_path))
}

#[tauri::command]
fn midi_unpin_root(state: State<'_, AppState>, folder_path: String) -> AppResult<()> {
    remove_midi_root(&state.storage, Path::new(&folder_path))
}

#[tauri::command]
fn midi_list_roots(state: State<'_, AppState>) -> AppResult<Vec<String>> {
    list_midi_roots(&state.storage)
}

#[tauri::command]
fn midi_open_file(state: State<'_, AppState>, path: String) -> AppResult<MidiEditorSnapshot> {
    let session = match load_midi_draft(&state.storage, &path)? {
        Some(draft_doc) => MidiEditorSession::from_document(draft_doc),
        None => MidiEditorSession::open_file(Path::new(&path))?,
    };
    let snap = session.snapshot();
    let mut guard = state
        .midi_editor
        .lock()
        .map_err(|_| AppError::Internal("Lock midi_editor falhou".into()))?;
    *guard = Some(session);
    Ok(snap)
}

#[tauri::command]
fn midi_get_snapshot(state: State<'_, AppState>) -> AppResult<Option<MidiEditorSnapshot>> {
    let guard = state
        .midi_editor
        .lock()
        .map_err(|_| AppError::Internal("Lock midi_editor falhou".into()))?;
    Ok(guard.as_ref().map(|s| s.snapshot()))
}

#[tauri::command]
fn midi_play(state: State<'_, AppState>, loop_enabled: bool) -> AppResult<AudioMetrics> {
    let doc = {
        let guard = state
            .midi_editor
            .lock()
            .map_err(|_| AppError::Internal("Lock midi_editor falhou".into()))?;
        guard
            .as_ref()
            .ok_or_else(|| AppError::Midi("Nenhum arquivo MIDI aberto".into()))?
            .document()
            .clone()
    };
    let pcm = render_midi_document_with_loop(&doc, state.audio.output_sample_rate(), loop_enabled);
    state.audio.play_stereo_pcm(pcm, loop_enabled)
}

#[tauri::command]
fn midi_set_loop(state: State<'_, AppState>, enabled: bool) -> AppResult<()> {
    state.audio.set_loop(enabled)
}

#[tauri::command]
fn midi_seek(state: State<'_, AppState>, ratio: f32) -> AppResult<()> {
    state.audio.seek_ratio(ratio)
}

#[tauri::command]
fn midi_preview_note(
    state: State<'_, AppState>,
    pitch: u8,
    velocity: u8,
    instrument: InternalInstrument,
) -> AppResult<()> {
    let pcm = render_single_note_preview(pitch, velocity, instrument, state.audio.output_sample_rate());
    let _ = state.audio.play_stereo_pcm(pcm, false)?;
    Ok(())
}

#[tauri::command]
fn midi_stop(state: State<'_, AppState>) -> AppResult<()> {
    state.audio.stop()
}

fn with_midi_editor<F>(state: &State<'_, AppState>, autosave: bool, f: F) -> AppResult<MidiEditorSnapshot>
where
    F: FnOnce(&mut MidiEditorSession) -> AppResult<()>,
{
    let mut guard = state
        .midi_editor
        .lock()
        .map_err(|_| AppError::Internal("Lock midi_editor falhou".into()))?;
    let editor = guard
        .as_mut()
        .ok_or_else(|| AppError::Midi("Nenhum arquivo MIDI aberto".into()))?;
    f(editor)?;
    if autosave {
        let _ = save_midi_draft(&state.storage, editor.document());
    }
    Ok(editor.snapshot())
}

#[tauri::command]
fn midi_set_active_track(
    state: State<'_, AppState>,
    track_index: usize,
) -> AppResult<MidiEditorSnapshot> {
    with_midi_editor(&state, false, |ed| ed.set_active_track(track_index))
}

#[tauri::command]
fn midi_set_track_instrument(
    state: State<'_, AppState>,
    track_index: usize,
    instrument: InternalInstrument,
) -> AppResult<MidiEditorSnapshot> {
    with_midi_editor(&state, false, |ed| {
        ed.set_track_instrument(track_index, instrument)
    })
}

#[tauri::command]
fn midi_toggle_mute(
    state: State<'_, AppState>,
    track_index: usize,
) -> AppResult<MidiEditorSnapshot> {
    with_midi_editor(&state, false, |ed| {
        let _ = ed.toggle_track_mute(track_index)?;
        Ok(())
    })
}

#[tauri::command]
fn midi_toggle_solo(
    state: State<'_, AppState>,
    track_index: usize,
) -> AppResult<MidiEditorSnapshot> {
    with_midi_editor(&state, false, |ed| {
        let _ = ed.toggle_track_solo(track_index)?;
        Ok(())
    })
}

#[tauri::command]
fn midi_add_note(
    state: State<'_, AppState>,
    track_index: usize,
    pitch: u8,
    start_tick: u64,
    duration_ticks: u64,
    velocity: u8,
) -> AppResult<MidiEditorSnapshot> {
    with_midi_editor(&state, true, |ed| {
        let _ = ed.add_note(track_index, pitch, start_tick, duration_ticks, velocity)?;
        Ok(())
    })
}

#[tauri::command]
fn midi_delete_notes(
    state: State<'_, AppState>,
    track_index: usize,
    note_ids: Vec<u64>,
) -> AppResult<MidiEditorSnapshot> {
    with_midi_editor(&state, true, |ed| {
        let _ = ed.delete_notes(track_index, &note_ids)?;
        Ok(())
    })
}

#[tauri::command]
fn midi_move_notes(
    state: State<'_, AppState>,
    track_index: usize,
    note_ids: Vec<u64>,
    delta_ticks: i64,
    delta_semitones: i8,
) -> AppResult<MidiEditorSnapshot> {
    with_midi_editor(&state, true, |ed| {
        ed.apply_transform(
            Some(track_index),
            Some(&note_ids),
            &MoveNotesTransform {
                delta_ticks,
                delta_semitones,
            },
        )
    })
}

#[tauri::command]
fn midi_resize_notes(
    state: State<'_, AppState>,
    track_index: usize,
    note_ids: Vec<u64>,
    delta_duration_ticks: i64,
) -> AppResult<MidiEditorSnapshot> {
    with_midi_editor(&state, true, |ed| {
        ed.apply_transform(
            Some(track_index),
            Some(&note_ids),
            &ResizeNotesTransform {
                delta_duration_ticks,
                min_duration_ticks: 30,
            },
        )
    })
}

#[tauri::command]
fn midi_set_velocity(
    state: State<'_, AppState>,
    track_index: usize,
    note_ids: Vec<u64>,
    velocity: u8,
) -> AppResult<MidiEditorSnapshot> {
    with_midi_editor(&state, true, |ed| {
        ed.apply_transform(
            Some(track_index),
            Some(&note_ids),
            &SetVelocityTransform { velocity },
        )
    })
}

#[tauri::command]
fn midi_transpose(
    state: State<'_, AppState>,
    track_index: Option<usize>,
    note_ids: Option<Vec<u64>>,
    semitones: i8,
) -> AppResult<MidiEditorSnapshot> {
    with_midi_editor(&state, true, |ed| {
        ed.apply_transform(
            track_index,
            note_ids.as_deref(),
            &TransposeTransform { semitones },
        )
    })
}

#[tauri::command]
fn midi_quantize(
    state: State<'_, AppState>,
    track_index: Option<usize>,
    note_ids: Option<Vec<u64>>,
    grid: QuantizeGrid,
    strength: f32,
) -> AppResult<MidiEditorSnapshot> {
    with_midi_editor(&state, true, |ed| {
        ed.apply_transform(
            track_index,
            note_ids.as_deref(),
            &QuantizeTransform { grid, strength },
        )
    })
}

#[tauri::command]
fn midi_undo(state: State<'_, AppState>) -> AppResult<MidiEditorSnapshot> {
    with_midi_editor(&state, true, |ed| {
        let _ = ed.undo();
        Ok(())
    })
}

#[tauri::command]
fn midi_redo(state: State<'_, AppState>) -> AppResult<MidiEditorSnapshot> {
    with_midi_editor(&state, true, |ed| {
        let _ = ed.redo();
        Ok(())
    })
}

#[tauri::command]
async fn midi_drag_file_to_daw(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    path: String,
) -> AppResult<DragOutcome> {
    dispatch_native_file_drag(app, window, PathBuf::from(path))
}

#[tauri::command]
async fn midi_drag_to_daw(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    state: State<'_, AppState>,
) -> AppResult<(DragOutcome, MidiEditorSnapshot)> {
    let (staged_path, snap) = {
        let mut guard = state
            .midi_editor
            .lock()
            .map_err(|_| AppError::Internal("Lock midi_editor falhou".into()))?;
        let editor = guard
            .as_mut()
            .ok_or_else(|| AppError::Midi("Nenhum arquivo MIDI aberto".into()))?;
        let snap_before = editor.snapshot();
        // Se nao houve edicoes e o arquivo original existe, arrasta o original diretamente (0ms, 100% fiel).
        // Se houve edicoes (dirty), gera arquivo temporario seguro sem tocar no original (DEC-02).
        if !snap_before.dirty {
            if let Some(src) = snap_before.document.source_path.as_deref() {
                let p = PathBuf::from(src);
                if p.exists() {
                    (p, snap_before)
                } else {
                    let path = editor.stage_export_for_daw(&state.temp_manager)?;
                    (path, editor.snapshot())
                }
            } else {
                let path = editor.stage_export_for_daw(&state.temp_manager)?;
                (path, editor.snapshot())
            }
        } else {
            let path = editor.stage_export_for_daw(&state.temp_manager)?;
            (path, editor.snapshot())
        }
    };

    let outcome = dispatch_native_file_drag(app, window, staged_path)?;
    Ok((outcome, snap))
}

#[tauri::command]
fn midi_save_version(
    state: State<'_, AppState>,
    alternative_folder: Option<String>,
) -> AppResult<(String, MidiEditorSnapshot)> {
    let mut guard = state
        .midi_editor
        .lock()
        .map_err(|_| AppError::Internal("Lock midi_editor falhou".into()))?;
    let editor = guard
        .as_mut()
        .ok_or_else(|| AppError::Midi("Nenhum arquivo MIDI aberto".into()))?;

    let saved_path = match alternative_folder {
        Some(folder) => {
            let source = editor
                .document()
                .source_path
                .as_deref()
                .ok_or_else(|| AppError::Validation("Documento sem caminho de origem".into()))?;
            let bytes = seroma_core::midi_explorer::parser::write_smf(editor.document());
            let p = save_versioned_midi_in_folder(Path::new(source), Path::new(&folder), &bytes)?;
            editor.dismiss_save_offer();
            p
        }
        None => editor.save_new_version()?,
    };

    if let Some(src) = editor.document().source_path.as_deref() {
        let _ = clear_midi_draft(&state.storage, src);
    }
    let _ = upsert_single_midi_file(&state.storage, &saved_path);

    Ok((saved_path.to_string_lossy().to_string(), editor.snapshot()))
}

#[tauri::command]
fn midi_dismiss_save_offer(state: State<'_, AppState>) -> AppResult<MidiEditorSnapshot> {
    with_midi_editor(&state, false, |ed| {
        ed.dismiss_save_offer();
        Ok(())
    })
}

fn dispatch_native_file_drag(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    path: PathBuf,
) -> AppResult<DragOutcome> {
    if !path.exists() {
        return Err(AppError::Validation(format!(
            "Arquivo para arraste nao encontrado: {}",
            path.display()
        )));
    }

    #[cfg(target_os = "macos")]
    {
        let (tx, rx) = std::sync::mpsc::channel::<AppResult<DragOutcome>>();
        let tx_done = std::sync::Arc::new(Mutex::new(Some(tx)));
        let tx_cb = std::sync::Arc::clone(&tx_done);

        app.run_on_main_thread(move || {
            let icon = drag::Image::Raw(include_bytes!("../icons/32x32.png").to_vec());
            let item = drag::DragItem::Files(vec![path]);
            let res = drag::start_drag(
                &window,
                item,
                icon,
                move |result, _pos| {
                    let outcome = match result {
                        drag::DragResult::Dropped => DragOutcome::Copied,
                        drag::DragResult::Cancel => DragOutcome::Cancelled,
                    };
                    if let Ok(mut slot) = tx_cb.lock() {
                        if let Some(sender) = slot.take() {
                            let _ = sender.send(Ok(outcome));
                        }
                    }
                },
                drag::Options::default(),
            );
            if let Err(err) = res {
                if let Ok(mut slot) = tx_done.lock() {
                    if let Some(sender) = slot.take() {
                        let _ = sender.send(Err(AppError::Internal(format!(
                            "Drag-and-drop macOS falhou: {err}"
                        ))));
                    }
                }
            }
        })
        .map_err(|e| AppError::Internal(format!("Falha ao despachar drag na UI thread: {e}")))?;

        rx.recv()
            .map_err(|_| AppError::Internal("Canal de drag-and-drop interrompido".into()))?
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = window;
        let (tx, rx) = std::sync::mpsc::channel::<AppResult<DragOutcome>>();
        app.run_on_main_thread(move || {
            let res = start_native_file_drag(&path);
            let _ = tx.send(res);
        })
        .map_err(|e| AppError::Internal(format!("Falha ao despachar drag na UI thread: {e}")))?;

        rx.recv()
            .map_err(|_| AppError::Internal("Canal de drag-and-drop interrompido".into()))?
    }
}

/// Detecta automaticamente o modo portatil (ex.: pendrive ou HD externo de samples).
/// Se existir `portable.txt`, `portable.flag` ou a pasta `seroma-data` ao lado do executavel,
/// grava todo o banco SQLite e backups em `<pasta_do_exe>/seroma-data`.
fn detect_portable_data_dir(exe_dir: &Path) -> Option<PathBuf> {
    let data_dir = exe_dir.join("seroma-data");
    if exe_dir.join("portable.txt").exists()
        || exe_dir.join("portable.flag").exists()
        || data_dir.is_dir()
    {
        return Some(data_dir);
    }
    None
}

fn resolve_data_dir(app: &tauri::AppHandle) -> PathBuf {
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            if let Some(portable_dir) = detect_portable_data_dir(exe_dir) {
                return portable_dir;
            }
        }
    }
    match app.path().app_data_dir() {
        Ok(dir) => dir,
        Err(_) => PathBuf::from(".seroma-dev"),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let data_dir = resolve_data_dir(app.handle());
            let db_path = data_dir.join("seroma.db");
            let storage = Arc::new(Storage::open(&db_path)?);

            let temp_manager = SessionTempManager::new_system()?;
            let keep_temp = temp_manager.session_dir().to_path_buf();

            // Tarefas de manutencao (backup inteligente + limpeza de sessoes antigas)
            // rodam em segundo plano sem jamais bloquear a abertura da janela.
            let storage_bg = Arc::clone(&storage);
            let backup_dir = data_dir.join("backups");
            std::thread::spawn(move || {
                let _ = SessionTempManager::cleanup_stale_sessions(
                    &std::env::temp_dir(),
                    Some(&keep_temp),
                );
                let _ = storage_bg.create_smart_boot_backup(&backup_dir, 3);
            });

            let audio = AudioEngine::new_warm();

            app.manage(AppState {
                storage,
                audio: Arc::new(audio),
                sample_player: Arc::new(Mutex::new(SampleBrowserPlayer::default())),
                midi_editor: Mutex::new(None),
                temp_manager,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_get_bootstrap_info,
            session_get_state,
            session_save_state,
            audio_get_metrics,
            audio_get_warning,
            fs_list_system_roots,
            fs_list_dir_children,
            fs_reveal_in_explorer,
            fs_copy_files_to_folder,
            sample_browser_get_status,
            sample_scan_folder,
            sample_browse_folder,
            sample_pin_root,
            sample_unpin_root,
            sample_list_roots,
            sample_list_folders,
            sample_query,
            sample_get_waveform,
            sample_play,
            sample_play_bpm,
            sample_navigate,
            sample_toggle_play,
            sample_stop,
            sample_set_loop,
            sample_seek,
            sample_toggle_favorite,
            sample_list_categories,
            sample_create_category,
            sample_create_genre_pack,
            sample_unassign_category,
            sample_rename_category,
            sample_delete_category,
            sample_assign_categories_batch,
            sample_update_metadata_batch,
            sample_drag_to_daw,
            midi_explorer_get_status,
            midi_scan_folder,
            midi_browse_folder,
            midi_index_folder,
            midi_query_library,
            midi_pin_root,
            midi_unpin_root,
            midi_list_roots,
            midi_open_file,
            midi_get_snapshot,
            midi_play,
            midi_set_loop,
            midi_seek,
            midi_preview_note,
            midi_stop,
            midi_set_active_track,
            midi_set_track_instrument,
            midi_toggle_mute,
            midi_toggle_solo,
            midi_add_note,
            midi_delete_notes,
            midi_move_notes,
            midi_resize_notes,
            midi_set_velocity,
            midi_transpose,
            midi_quantize,
            midi_undo,
            midi_redo,
            midi_drag_file_to_daw,
            midi_drag_to_daw,
            midi_save_version,
            midi_dismiss_save_offer,
        ])
        .run(tauri::generate_context!())
        .expect("Erro ao executar aplicacao SEROMA");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_portable_mode_via_marker_or_data_folder() {
        let base = std::env::temp_dir().join(format!(
            "seroma_portable_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("create temp");

        assert!(detect_portable_data_dir(&base).is_none());

        std::fs::write(base.join("portable.txt"), "1").expect("write portable.txt");
        assert_eq!(detect_portable_data_dir(&base), Some(base.join("seroma-data")));

        std::fs::remove_file(base.join("portable.txt")).expect("remove portable.txt");
        assert!(detect_portable_data_dir(&base).is_none());

        std::fs::create_dir_all(base.join("seroma-data")).expect("create seroma-data");
        assert_eq!(detect_portable_data_dir(&base), Some(base.join("seroma-data")));

        let _ = std::fs::remove_dir_all(&base);
    }
}
