export type EnvironmentId = 'sample_browser' | 'midi_explorer';
export type LanguageCode = 'pt' | 'en' | 'es' | 'fr' | 'it' | 'zh';

export interface BootstrapInfo {
  app_name: string;
  version: string;
  db_schema_version: number;
  platform: string;
  environments: EnvironmentId[];
}

export interface SessionState {
  active_environment: EnvironmentId;
  sample_sidebar_width: number;
  sample_inspector_height: number;
  midi_sidebar_width: number;
  last_sample_folder?: string | null;
  last_midi_folder?: string | null;
  midi_group_versions: boolean;
  language: LanguageCode;
}

export interface ModuleStatus {
  module: EnvironmentId;
  ready: boolean;
  stage: string;
  message: string;
}

export interface AudioMetrics {
  output_sample_rate: number;
  last_trigger_latency_ms: number;
  generation: number;
  is_playing: boolean;
  position_ratio: number;
  loop_enabled: boolean;
  volume: number;
}

export interface ScanReport {
  root_path: string;
  total_found: number;
  inserted: number;
  updated: number;
  skipped_unchanged: number;
  relocated: number;
  errors: number;
}

export interface FolderNode {
  path: string;
  name: string;
  sample_count: number;
}

export interface SampleItem {
  id: number;
  path: string;
  folder: string;
  file_name: string;
  format: string;
  size_bytes: number;
  duration_ms: number;
  sample_rate: number;
  channels: number;
  fingerprint: string;
  bpm: number | null;
  musical_key: string | null;
  genre: string | null;
  subgenre: string | null;
  instrument: string | null;
  sample_type: string | null;
  is_favorite: boolean;
  category_ids: number[];
}

export interface SampleQueryFilter {
  search?: string | null;
  folder_prefix?: string | null;
  genre?: string | null;
  subgenre?: string | null;
  instrument?: string | null;
  sample_type?: string | null;
  musical_key?: string | null;
  bpm_min?: number | null;
  bpm_max?: number | null;
  favorites_only: boolean;
  category_id?: number | null;
  limit?: number | null;
  offset?: number | null;
}

export interface VirtualCategory {
  id: number;
  parent_id: number | null;
  name: string;
  kind: 'category' | 'genre' | 'subgenre' | 'instrument' | 'sample_type';
}

export interface SampleMetadataPatch {
  bpm?: number | null;
  musical_key?: string | null;
  genre?: string | null;
  subgenre?: string | null;
  instrument?: string | null;
  sample_type?: string | null;
}

export interface WaveformData {
  buckets: number;
  peaks: [number, number][];
  from_cache: boolean;
}

export interface SampleTransportState {
  audition_active: boolean;
  selected_index: number | null;
  selected_path: string | null;
  loop_enabled: boolean;
}

export type InternalInstrument = 'piano' | 'bass' | 'guitar' | 'drums' | 'synth';

export type QuantizeGrid =
  | 'quarter'
  | 'eighth'
  | 'sixteenth'
  | 'thirty_second'
  | 'eighth_triplet'
  | 'sixteenth_triplet';

export interface MidiNote {
  id: number;
  pitch: number;
  start_tick: number;
  duration_ticks: number;
  velocity: number;
  channel: number;
}

export interface MidiTrack {
  index: number;
  name: string;
  channel: number;
  instrument: InternalInstrument;
  muted: boolean;
  solo: boolean;
  notes: MidiNote[];
}

export interface MidiDocument {
  source_path: string | null;
  ppqn: number;
  bpm: number;
  time_sig_num: number;
  time_sig_den: number;
  tracks: MidiTrack[];
}

export interface MidiEditorSnapshot {
  document: MidiDocument;
  active_track_index: number;
  dirty: boolean;
  can_undo: boolean;
  can_redo: boolean;
  last_exported_temp_path: string | null;
  offer_save_after_export: boolean;
}

export interface MidiVersionItem {
  path: string;
  file_name: string;
  root_name: string;
  is_original: boolean;
  version_label: string;
  version_order: number | null;
  bpm?: number | null;
  musical_key?: string | null;
}

export interface MidiVersionGroup {
  folder: string;
  root_name: string;
  primary_path: string;
  total_versions: number;
  items: MidiVersionItem[];
}

export interface MidiQueryFilter {
  search?: string | null;
  folder_prefix?: string | null;
  bpm_min?: number | null;
  bpm_max?: number | null;
  musical_key?: string | null;
  limit?: number | null;
  offset?: number | null;
}

export interface MidiIndexReport {
  root_path: string;
  total_found: number;
  indexed: number;
}

export interface MidiQueryResult {
  total_matched: number;
  total_indexed: number;
  groups: MidiVersionGroup[];
}

export type DragOutcome = 'copied' | 'moved' | 'linked' | 'cancelled';

export type FsEntryKind = 'drive' | 'quick_access' | 'pinned_root' | 'directory';

export interface FsEntry {
  path: string;
  name: string;
  kind: FsEntryKind;
  has_children: boolean;
}

export const DEFAULT_SESSION_STATE: SessionState = {
  active_environment: 'sample_browser',
  sample_sidebar_width: 260,
  sample_inspector_height: 190,
  midi_sidebar_width: 280,
  last_sample_folder: null,
  last_midi_folder: null,
  midi_group_versions: false,
  language: 'pt',
};
