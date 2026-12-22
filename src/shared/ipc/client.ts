import { invoke } from '@tauri-apps/api/core';
import {
  AudioMetrics,
  BootstrapInfo,
  DEFAULT_SESSION_STATE,
  DragOutcome,
  FolderNode,
  FsEntry,
  InternalInstrument,
  MidiEditorSnapshot,
  MidiIndexReport,
  MidiQueryFilter,
  MidiQueryResult,
  MidiVersionGroup,
  ModuleStatus,
  QuantizeGrid,
  SampleItem,
  SampleMetadataPatch,
  SampleQueryFilter,
  SampleTransportState,
  ScanReport,
  SessionState,
  VirtualCategory,
  WaveformData,
} from './types';

function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

let memorySession: SessionState = { ...DEFAULT_SESSION_STATE };

export const ipcClient = {
  async getBootstrapInfo(): Promise<BootstrapInfo> {
    if (!isTauriRuntime()) {
      return {
        app_name: 'SEROMA',
        version: '0.1.0',
        db_schema_version: 2,
        platform: 'web-preview',
        environments: ['sample_browser', 'midi_explorer'],
      };
    }
    return invoke<BootstrapInfo>('app_get_bootstrap_info');
  },

  async getSessionState(): Promise<SessionState> {
    if (!isTauriRuntime()) return { ...memorySession };
    return invoke<SessionState>('session_get_state');
  },

  async saveSessionState(session: SessionState): Promise<void> {
    memorySession = { ...session };
    if (!isTauriRuntime()) return;
    await invoke<void>('session_save_state', { session });
  },

  async getAudioMetrics(): Promise<AudioMetrics | null> {
    if (!isTauriRuntime()) return null;
    return invoke<AudioMetrics>('audio_get_metrics');
  },

  async getAudioWarning(): Promise<string | null> {
    if (!isTauriRuntime()) return null;
    return invoke<string | null>('audio_get_warning');
  },

  // --- File System Tree (raizes e subpastas fisicas) ---
  async listSystemRoots(): Promise<FsEntry[]> {
    if (!isTauriRuntime()) return [];
    return invoke<FsEntry[]>('fs_list_system_roots');
  },

  async listDirChildren(dirPath: string): Promise<FsEntry[]> {
    if (!isTauriRuntime()) return [];
    return invoke<FsEntry[]>('fs_list_dir_children', { dirPath });
  },

  async revealInExplorer(path: string): Promise<void> {
    if (!isTauriRuntime()) return;
    return invoke<void>('fs_reveal_in_explorer', { path });
  },

  async copyFilesToFolder(sources: string[], destDir: string): Promise<string[]> {
    if (!isTauriRuntime()) return [];
    return invoke<string[]>('fs_copy_files_to_folder', { sources, destDir });
  },

  // --- Sample Browser ---
  async getSampleBrowserStatus(): Promise<ModuleStatus> {
    if (!isTauriRuntime()) {
      return {
        module: 'sample_browser',
        ready: true,
        stage: 'etapa-06',
        message: 'Sample Browser pronto',
      };
    }
    return invoke<ModuleStatus>('sample_browser_get_status');
  },

  async scanSampleFolder(folderPath: string): Promise<ScanReport> {
    return invoke<ScanReport>('sample_scan_folder', { folderPath });
  },

  async browseSampleFolder(folderPath: string): Promise<ScanReport> {
    return invoke<ScanReport>('sample_browse_folder', { folderPath });
  },

  async listSampleRoots(): Promise<string[]> {
    if (!isTauriRuntime()) return [];
    return invoke<string[]>('sample_list_roots');
  },

  async pinSampleRoot(folderPath: string): Promise<void> {
    return invoke<void>('sample_pin_root', { folderPath });
  },

  async unpinSampleRoot(folderPath: string): Promise<void> {
    return invoke<void>('sample_unpin_root', { folderPath });
  },

  async listSampleFolders(): Promise<FolderNode[]> {
    if (!isTauriRuntime()) return [];
    return invoke<FolderNode[]>('sample_list_folders');
  },

  async querySamples(filter: SampleQueryFilter): Promise<SampleItem[]> {
    if (!isTauriRuntime()) return [];
    return invoke<SampleItem[]>('sample_query', { filter });
  },

  async getSampleWaveform(
    sampleId: number,
    path: string,
    fingerprint: string,
    buckets: number,
  ): Promise<WaveformData> {
    return invoke<WaveformData>('sample_get_waveform', {
      sampleId,
      path,
      fingerprint,
      buckets,
    });
  },

  async playSample(index: number, path: string): Promise<SampleTransportState> {
    return invoke<SampleTransportState>('sample_play', { index, path });
  },

  async playSampleBpm(
    index: number,
    path: string,
    originalBpm: number,
    targetBpm: number,
  ): Promise<SampleTransportState> {
    return invoke<SampleTransportState>('sample_play_bpm', {
      index,
      path,
      originalBpm,
      targetBpm,
    });
  },

  async navigateSamples(paths: string[], delta: number): Promise<SampleTransportState> {
    return invoke<SampleTransportState>('sample_navigate', { paths, delta });
  },

  async toggleSamplePlay(): Promise<SampleTransportState> {
    return invoke<SampleTransportState>('sample_toggle_play');
  },

  async stopSample(): Promise<SampleTransportState> {
    return invoke<SampleTransportState>('sample_stop');
  },

  async setSampleLoop(enabled: boolean): Promise<SampleTransportState> {
    return invoke<SampleTransportState>('sample_set_loop', { enabled });
  },

  async seekSample(ratio: number): Promise<void> {
    return invoke<void>('sample_seek', { ratio });
  },

  async toggleSampleFavorite(path: string): Promise<boolean> {
    return invoke<boolean>('sample_toggle_favorite', { path });
  },

  async listVirtualCategories(): Promise<VirtualCategory[]> {
    if (!isTauriRuntime()) return [];
    return invoke<VirtualCategory[]>('sample_list_categories');
  },

  async createVirtualCategory(
    name: string,
    kind: VirtualCategory['kind'],
    parentId?: number | null,
  ): Promise<VirtualCategory> {
    return invoke<VirtualCategory>('sample_create_category', {
      name,
      kind,
      parentId: parentId ?? null,
    });
  },

  async createGenrePack(genreName: string): Promise<VirtualCategory> {
    return invoke<VirtualCategory>('sample_create_genre_pack', { genreName });
  },

  async unassignCategory(sampleId: number, categoryId: number): Promise<number> {
    return invoke<number>('sample_unassign_category', { sampleId, categoryId });
  },

  async deleteVirtualCategory(categoryId: number): Promise<void> {
    return invoke<void>('sample_delete_category', { categoryId });
  },

  async renameVirtualCategory(categoryId: number, newName: string): Promise<void> {
    return invoke<void>('sample_rename_category', { categoryId, newName });
  },

  async assignCategoriesBatch(sampleIds: number[], categoryIds: number[]): Promise<number> {
    return invoke<number>('sample_assign_categories_batch', { sampleIds, categoryIds });
  },

  async updateSampleMetadataBatch(
    sampleIds: number[],
    patch: SampleMetadataPatch,
  ): Promise<number> {
    return invoke<number>('sample_update_metadata_batch', { sampleIds, patch });
  },

  async dragSampleToDaw(path: string): Promise<DragOutcome> {
    return invoke<DragOutcome>('sample_drag_to_daw', { path });
  },

  // --- MIDI Explorer ---
  async getMidiExplorerStatus(): Promise<ModuleStatus> {
    if (!isTauriRuntime()) {
      return {
        module: 'midi_explorer',
        ready: true,
        stage: 'etapa-06',
        message: 'MIDI Explorer pronto',
      };
    }
    return invoke<ModuleStatus>('midi_explorer_get_status');
  },

  async scanMidiFolder(folderPath: string): Promise<MidiVersionGroup[]> {
    if (!isTauriRuntime()) return [];
    return invoke<MidiVersionGroup[]>('midi_scan_folder', { folderPath });
  },

  async browseMidiFolder(folderPath: string, recursive = false): Promise<MidiVersionGroup[]> {
    if (!isTauriRuntime()) return [];
    return invoke<MidiVersionGroup[]>('midi_browse_folder', { folderPath, recursive });
  },

  async indexMidiFolder(folderPath: string, recursive = true): Promise<MidiIndexReport> {
    if (!isTauriRuntime()) {
      return { root_path: folderPath, total_found: 0, indexed: 0 };
    }
    return invoke<MidiIndexReport>('midi_index_folder', { folderPath, recursive });
  },

  async queryMidiLibrary(filter: MidiQueryFilter): Promise<MidiQueryResult> {
    if (!isTauriRuntime()) {
      return { total_matched: 0, total_indexed: 0, groups: [] };
    }
    return invoke<MidiQueryResult>('midi_query_library', { filter });
  },

  async listMidiRoots(): Promise<string[]> {
    if (!isTauriRuntime()) return [];
    return invoke<string[]>('midi_list_roots');
  },

  async pinMidiRoot(folderPath: string): Promise<void> {
    return invoke<void>('midi_pin_root', { folderPath });
  },

  async unpinMidiRoot(folderPath: string): Promise<void> {
    return invoke<void>('midi_unpin_root', { folderPath });
  },

  async openMidiFile(path: string): Promise<MidiEditorSnapshot> {
    return invoke<MidiEditorSnapshot>('midi_open_file', { path });
  },

  async playMidi(loopEnabled: boolean): Promise<AudioMetrics> {
    return invoke<AudioMetrics>('midi_play', { loopEnabled });
  },

  async setMidiLoop(enabled: boolean): Promise<void> {
    return invoke<void>('midi_set_loop', { enabled });
  },

  async seekMidi(ratio: number): Promise<void> {
    return invoke<void>('midi_seek', { ratio });
  },

  async previewMidiNote(
    pitch: number,
    velocity: number,
    instrument: InternalInstrument,
  ): Promise<void> {
    return invoke<void>('midi_preview_note', { pitch, velocity, instrument });
  },

  async stopMidi(): Promise<void> {
    return invoke<void>('midi_stop');
  },

  async setMidiActiveTrack(trackIndex: number): Promise<MidiEditorSnapshot> {
    return invoke<MidiEditorSnapshot>('midi_set_active_track', { trackIndex });
  },

  async setMidiTrackInstrument(
    trackIndex: number,
    instrument: InternalInstrument,
  ): Promise<MidiEditorSnapshot> {
    return invoke<MidiEditorSnapshot>('midi_set_track_instrument', {
      trackIndex,
      instrument,
    });
  },

  async toggleMidiMute(trackIndex: number): Promise<MidiEditorSnapshot> {
    return invoke<MidiEditorSnapshot>('midi_toggle_mute', { trackIndex });
  },

  async toggleMidiSolo(trackIndex: number): Promise<MidiEditorSnapshot> {
    return invoke<MidiEditorSnapshot>('midi_toggle_solo', { trackIndex });
  },

  async addMidiNote(
    trackIndex: number,
    pitch: number,
    startTick: number,
    durationTicks: number,
    velocity: number,
  ): Promise<MidiEditorSnapshot> {
    return invoke<MidiEditorSnapshot>('midi_add_note', {
      trackIndex,
      pitch,
      startTick,
      durationTicks,
      velocity,
    });
  },

  async deleteMidiNotes(trackIndex: number, noteIds: number[]): Promise<MidiEditorSnapshot> {
    return invoke<MidiEditorSnapshot>('midi_delete_notes', { trackIndex, noteIds });
  },

  async moveMidiNotes(
    trackIndex: number,
    noteIds: number[],
    deltaTicks: number,
    deltaSemitones: number,
  ): Promise<MidiEditorSnapshot> {
    return invoke<MidiEditorSnapshot>('midi_move_notes', {
      trackIndex,
      noteIds,
      deltaTicks,
      deltaSemitones,
    });
  },

  async resizeMidiNotes(
    trackIndex: number,
    noteIds: number[],
    deltaDurationTicks: number,
  ): Promise<MidiEditorSnapshot> {
    return invoke<MidiEditorSnapshot>('midi_resize_notes', {
      trackIndex,
      noteIds,
      deltaDurationTicks,
    });
  },

  async setMidiVelocity(
    trackIndex: number,
    noteIds: number[],
    velocity: number,
  ): Promise<MidiEditorSnapshot> {
    return invoke<MidiEditorSnapshot>('midi_set_velocity', {
      trackIndex,
      noteIds,
      velocity,
    });
  },

  async transposeMidi(
    trackIndex: number | null,
    noteIds: number[] | null,
    semitones: number,
  ): Promise<MidiEditorSnapshot> {
    return invoke<MidiEditorSnapshot>('midi_transpose', {
      trackIndex,
      noteIds,
      semitones,
    });
  },

  async quantizeMidi(
    trackIndex: number | null,
    noteIds: number[] | null,
    grid: QuantizeGrid,
    strength: number,
  ): Promise<MidiEditorSnapshot> {
    return invoke<MidiEditorSnapshot>('midi_quantize', {
      trackIndex,
      noteIds,
      grid,
      strength,
    });
  },

  async undoMidi(): Promise<MidiEditorSnapshot> {
    return invoke<MidiEditorSnapshot>('midi_undo');
  },

  async redoMidi(): Promise<MidiEditorSnapshot> {
    return invoke<MidiEditorSnapshot>('midi_redo');
  },

  async dragMidiFileToDaw(path: string): Promise<DragOutcome> {
    return invoke<DragOutcome>('midi_drag_file_to_daw', { path });
  },

  async dragMidiToDaw(): Promise<[DragOutcome, MidiEditorSnapshot]> {
    return invoke<[DragOutcome, MidiEditorSnapshot]>('midi_drag_to_daw');
  },

  async saveMidiVersion(
    alternativeFolder?: string | null,
  ): Promise<[string, MidiEditorSnapshot]> {
    return invoke<[string, MidiEditorSnapshot]>('midi_save_version', {
      alternativeFolder: alternativeFolder ?? null,
    });
  },

  async dismissMidiSaveOffer(): Promise<MidiEditorSnapshot> {
    return invoke<MidiEditorSnapshot>('midi_dismiss_save_offer');
  },
};
