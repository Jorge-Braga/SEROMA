use std::collections::HashSet;
use std::path::{Path, PathBuf};

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::midi_explorer::model::{InternalInstrument, MidiDocument, MidiNote, MidiTrack};
use crate::midi_explorer::parser::{load_midi_file, write_smf};
use crate::midi_explorer::versioning::{friendly_export_name, save_versioned_midi};
use crate::shared::error::{AppError, AppResult};
use crate::shared::os_bridge::temp_manager::SessionTempManager;
use crate::shared::storage::Storage;

/// Grade de quantizacao musical em fracoes da seminima (PPQN).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuantizeGrid {
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    EighthTriplet,
    SixteenthTriplet,
}

impl QuantizeGrid {
    pub fn step_ticks(self, ppqn: u16) -> u64 {
        let q = ppqn.max(24) as u64;
        match self {
            Self::Quarter => q,
            Self::Eighth => (q / 2).max(1),
            Self::Sixteenth => (q / 4).max(1),
            Self::ThirtySecond => (q / 8).max(1),
            Self::EighthTriplet => (q / 3).max(1),
            Self::SixteenthTriplet => (q / 6).max(1),
        }
    }
}

/// Fronteira extensivel de transformacoes sobre notas MIDI (DEC-03).
/// Futuros assistentes harmonicos, escalas e inversoes implementarao esta mesma trait
/// herdando automaticamente o sistema de Undo/Redo sem acoplar ao Piano Roll.
pub trait MidiTransform {
    fn name(&self) -> &'static str;
    fn apply(&self, track: &mut MidiTrack, selection: Option<&HashSet<u64>>, ppqn: u16);
}

pub struct TransposeTransform {
    pub semitones: i8,
}

impl MidiTransform for TransposeTransform {
    fn name(&self) -> &'static str {
        "Transpor"
    }

    fn apply(&self, track: &mut MidiTrack, selection: Option<&HashSet<u64>>, _ppqn: u16) {
        for note in &mut track.notes {
            if selection.is_none_or(|set| set.contains(&note.id)) {
                let shifted = (note.pitch as i16 + self.semitones as i16).clamp(0, 127) as u8;
                note.pitch = shifted;
            }
        }
    }
}

pub struct QuantizeTransform {
    pub grid: QuantizeGrid,
    /// Forca de quantizacao entre 0.0 (sem efeito) e 1.0 (snap exato na grade).
    pub strength: f32,
}

impl MidiTransform for QuantizeTransform {
    fn name(&self) -> &'static str {
        "Quantizar"
    }

    fn apply(&self, track: &mut MidiTrack, selection: Option<&HashSet<u64>>, ppqn: u16) {
        let step = self.grid.step_ticks(ppqn) as f64;
        let strength = self.strength.clamp(0.0, 1.0) as f64;
        for note in &mut track.notes {
            if selection.is_none_or(|set| set.contains(&note.id)) {
                let snapped = ((note.start_tick as f64) / step).round() * step;
                let blended = note.start_tick as f64 + (snapped - note.start_tick as f64) * strength;
                note.start_tick = blended.round().max(0.0) as u64;
            }
        }
        track.notes.sort_by_key(|n| (n.start_tick, n.pitch));
    }
}

pub struct MoveNotesTransform {
    pub delta_ticks: i64,
    pub delta_semitones: i8,
}

impl MidiTransform for MoveNotesTransform {
    fn name(&self) -> &'static str {
        "Mover notas"
    }

    fn apply(&self, track: &mut MidiTrack, selection: Option<&HashSet<u64>>, _ppqn: u16) {
        for note in &mut track.notes {
            if selection.is_none_or(|set| set.contains(&note.id)) {
                let next_tick = (note.start_tick as i64 + self.delta_ticks).max(0) as u64;
                let next_pitch =
                    (note.pitch as i16 + self.delta_semitones as i16).clamp(0, 127) as u8;
                note.start_tick = next_tick;
                note.pitch = next_pitch;
            }
        }
        track.notes.sort_by_key(|n| (n.start_tick, n.pitch));
    }
}

pub struct ResizeNotesTransform {
    pub delta_duration_ticks: i64,
    pub min_duration_ticks: u64,
}

impl MidiTransform for ResizeNotesTransform {
    fn name(&self) -> &'static str {
        "Alterar duracao"
    }

    fn apply(&self, track: &mut MidiTrack, selection: Option<&HashSet<u64>>, _ppqn: u16) {
        let min_dur = self.min_duration_ticks.max(1) as i64;
        for note in &mut track.notes {
            if selection.is_none_or(|set| set.contains(&note.id)) {
                note.duration_ticks =
                    (note.duration_ticks as i64 + self.delta_duration_ticks).max(min_dur) as u64;
            }
        }
    }
}

pub struct SetVelocityTransform {
    pub velocity: u8,
}

impl MidiTransform for SetVelocityTransform {
    fn name(&self) -> &'static str {
        "Alterar velocidade"
    }

    fn apply(&self, track: &mut MidiTrack, selection: Option<&HashSet<u64>>, _ppqn: u16) {
        let vel = self.velocity.clamp(1, 127);
        for note in &mut track.notes {
            if selection.is_none_or(|set| set.contains(&note.id)) {
                note.velocity = vel;
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MidiEditorSnapshot {
    pub document: MidiDocument,
    pub active_track_index: usize,
    pub dirty: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub last_exported_temp_path: Option<String>,
    pub offer_save_after_export: bool,
}

/// Sessao de edicao MIDI nao destrutiva com historico de comandos (Undo/Redo).
pub struct MidiEditorSession {
    document: MidiDocument,
    active_track_index: usize,
    undo_stack: Vec<MidiDocument>,
    redo_stack: Vec<MidiDocument>,
    dirty: bool,
    last_exported_temp_path: Option<PathBuf>,
    offer_save_after_export: bool,
}

const MAX_HISTORY: usize = 100;

impl MidiEditorSession {
    pub fn open_file(path: &Path) -> AppResult<Self> {
        let doc = load_midi_file(path)?;
        Ok(Self::from_document(doc))
    }

    pub fn from_document(document: MidiDocument) -> Self {
        Self {
            document,
            active_track_index: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            dirty: false,
            last_exported_temp_path: None,
            offer_save_after_export: false,
        }
    }

    pub fn document(&self) -> &MidiDocument {
        &self.document
    }

    pub fn snapshot(&self) -> MidiEditorSnapshot {
        MidiEditorSnapshot {
            document: self.document.clone(),
            active_track_index: self.active_track_index,
            dirty: self.dirty,
            can_undo: !self.undo_stack.is_empty(),
            can_redo: !self.redo_stack.is_empty(),
            last_exported_temp_path: self
                .last_exported_temp_path
                .as_ref()
                .map(|p| p.to_string_lossy().to_string()),
            offer_save_after_export: self.offer_save_after_export,
        }
    }

    fn push_undo(&mut self) {
        if self.undo_stack.len() >= MAX_HISTORY {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.document.clone());
        self.redo_stack.clear();
        self.dirty = true;
    }

    pub fn set_active_track(&mut self, track_index: usize) -> AppResult<()> {
        if track_index >= self.document.tracks.len() {
            return Err(AppError::Validation(format!(
                "Indice de pista invalido: {track_index}"
            )));
        }
        self.active_track_index = track_index;
        Ok(())
    }

    pub fn set_track_instrument(
        &mut self,
        track_index: usize,
        instrument: InternalInstrument,
    ) -> AppResult<()> {
        let track = self
            .document
            .tracks
            .get_mut(track_index)
            .ok_or_else(|| AppError::Validation("Pista inexistente".into()))?;
        track.instrument = instrument;
        Ok(())
    }

    pub fn toggle_track_mute(&mut self, track_index: usize) -> AppResult<bool> {
        let track = self
            .document
            .tracks
            .get_mut(track_index)
            .ok_or_else(|| AppError::Validation("Pista inexistente".into()))?;
        track.muted = !track.muted;
        Ok(track.muted)
    }

    pub fn toggle_track_solo(&mut self, track_index: usize) -> AppResult<bool> {
        let track = self
            .document
            .tracks
            .get_mut(track_index)
            .ok_or_else(|| AppError::Validation("Pista inexistente".into()))?;
        track.solo = !track.solo;
        Ok(track.solo)
    }

    pub fn set_bpm(&mut self, bpm: f64) {
        self.push_undo();
        self.document.bpm = bpm.clamp(30.0, 300.0);
    }

    pub fn add_note(
        &mut self,
        track_index: usize,
        pitch: u8,
        start_tick: u64,
        duration_ticks: u64,
        velocity: u8,
    ) -> AppResult<u64> {
        if track_index >= self.document.tracks.len() {
            return Err(AppError::Validation("Pista inexistente".into()));
        }
        self.push_undo();
        let next_id = self.document.next_note_id();
        let track = &mut self.document.tracks[track_index];
        track.notes.push(MidiNote {
            id: next_id,
            pitch: pitch.min(127),
            start_tick,
            duration_ticks: duration_ticks.max(1),
            velocity: velocity.clamp(1, 127),
            channel: track.channel,
        });
        track.notes.sort_by_key(|n| (n.start_tick, n.pitch));
        Ok(next_id)
    }

    pub fn delete_notes(&mut self, track_index: usize, note_ids: &[u64]) -> AppResult<usize> {
        if track_index >= self.document.tracks.len() {
            return Err(AppError::Validation("Pista inexistente".into()));
        }
        let set: HashSet<u64> = note_ids.iter().copied().collect();
        if set.is_empty() {
            return Ok(0);
        }
        self.push_undo();
        let track = &mut self.document.tracks[track_index];
        let before = track.notes.len();
        track.notes.retain(|n| !set.contains(&n.id));
        Ok(before - track.notes.len())
    }

    /// Aplica qualquer transformacao que implemente `MidiTransform` com suporte automatico a Undo/Redo.
    pub fn apply_transform<T: MidiTransform>(
        &mut self,
        track_index: Option<usize>,
        note_ids: Option<&[u64]>,
        transform: &T,
    ) -> AppResult<()> {
        let ppqn = self.document.ppqn;
        let selection: Option<HashSet<u64>> = note_ids
            .filter(|ids| !ids.is_empty())
            .map(|ids| ids.iter().copied().collect());

        match track_index {
            Some(idx) => {
                if idx >= self.document.tracks.len() {
                    return Err(AppError::Validation("Pista inexistente".into()));
                }
                self.push_undo();
                transform.apply(&mut self.document.tracks[idx], selection.as_ref(), ppqn);
            }
            None => {
                self.push_undo();
                for track in &mut self.document.tracks {
                    transform.apply(track, selection.as_ref(), ppqn);
                }
            }
        }
        Ok(())
    }

    pub fn undo(&mut self) -> bool {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(self.document.clone());
            self.document = prev;
            self.dirty = !self.undo_stack.is_empty();
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.document.clone());
            self.document = next;
            self.dirty = true;
            true
        } else {
            false
        }
    }

    /// Prepara arquivo `.mid` temporario para drag-and-drop para a DAW sem exigir salvamento previo (DEC-02).
    /// Mantem a edicao aberta e sinaliza `offer_save_after_export = true` se houver alteracoes nao salvas.
    pub fn stage_export_for_daw(&mut self, temp_mgr: &SessionTempManager) -> AppResult<PathBuf> {
        let smf_bytes = write_smf(&self.document);
        let source = self.document.source_path.as_deref().map(Path::new);
        let friendly = friendly_export_name(source);
        let temp_path = temp_mgr.stage_export_file(&friendly, &smf_bytes)?;
        self.last_exported_temp_path = Some(temp_path.clone());
        if self.dirty {
            self.offer_save_after_export = true;
        }
        Ok(temp_path)
    }

    pub fn dismiss_save_offer(&mut self) {
        self.offer_save_after_export = false;
    }

    /// Salva como nova versao sequencial na mesma pasta do original, preservando o original intacto.
    pub fn save_new_version(&mut self) -> AppResult<PathBuf> {
        let source_str = self.document.source_path.as_deref().ok_or_else(|| {
            AppError::Validation("Documento MIDI sem caminho de origem definido".into())
        })?;
        let smf_bytes = write_smf(&self.document);
        let saved_path = save_versioned_midi(Path::new(source_str), &smf_bytes)?;
        self.dirty = false;
        self.offer_save_after_export = false;
        Ok(saved_path)
    }
}

/// Persiste rascunho MIDI nao salvo no SQLite para recuperacao de sessao (protecao contra perda de dados).
pub fn save_midi_draft(storage: &Storage, doc: &MidiDocument) -> AppResult<()> {
    let key = doc
        .source_path
        .as_deref()
        .unwrap_or("__unsaved_midi_scratch__");
    let json = serde_json::to_string(doc)?;
    let conn = storage.lock_conn()?;
    conn.execute(
        "
        INSERT INTO midi_drafts (source_path, draft_json, updated_at)
        VALUES (?1, ?2, datetime('now'))
        ON CONFLICT(source_path) DO UPDATE SET
            draft_json = excluded.draft_json,
            updated_at = excluded.updated_at
        ",
        params![key, json],
    )?;
    Ok(())
}

pub fn load_midi_draft(storage: &Storage, source_path: &str) -> AppResult<Option<MidiDocument>> {
    let conn = storage.lock_conn()?;
    let raw: Option<String> = conn
        .query_row(
            "SELECT draft_json FROM midi_drafts WHERE source_path = ?1",
            params![source_path],
            |r| r.get(0),
        )
        .optional()?;
    match raw {
        Some(json) => Ok(Some(serde_json::from_str(&json)?)),
        None => Ok(None),
    }
}

pub fn clear_midi_draft(storage: &Storage, source_path: &str) -> AppResult<()> {
    let conn = storage.lock_conn()?;
    conn.execute(
        "DELETE FROM midi_drafts WHERE source_path = ?1",
        params![source_path],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::midi_explorer::model::MidiTrack;
    use tempfile::tempdir;

    fn sample_progression_doc(path: &Path) -> MidiDocument {
        MidiDocument {
            source_path: Some(path.to_string_lossy().to_string()),
            ppqn: 480,
            bpm: 110.0,
            time_sig_num: 4,
            time_sig_den: 4,
            tracks: vec![MidiTrack {
                index: 0,
                name: "Acordes".into(),
                channel: 0,
                instrument: InternalInstrument::Piano,
                muted: false,
                solo: false,
                notes: vec![
                    MidiNote {
                        id: 1,
                        pitch: 60,
                        start_tick: 15, // levemente fora da grade
                        duration_ticks: 480,
                        velocity: 85,
                        channel: 0,
                    },
                    MidiNote {
                        id: 2,
                        pitch: 64,
                        start_tick: 18,
                        duration_ticks: 480,
                        velocity: 85,
                        channel: 0,
                    },
                    MidiNote {
                        id: 3,
                        pitch: 67,
                        start_tick: 12,
                        duration_ticks: 480,
                        velocity: 85,
                        channel: 0,
                    },
                ],
            }],
        }
    }

    #[test]
    fn supports_full_dec03_editing_undo_redo_temp_drag_and_non_destructive_save() {
        let dir = tempdir().expect("tempdir");
        let orig_path = dir.path().join("AcordesSoul.mid");
        let base_doc = sample_progression_doc(&orig_path);
        let orig_bytes = write_smf(&base_doc);
        std::fs::write(&orig_path, &orig_bytes).expect("write original midi");

        let mut editor = MidiEditorSession::open_file(&orig_path).expect("open midi");
        let chord_ids: Vec<u64> = editor.document().tracks[0].notes.iter().map(|n| n.id).collect();

        // Quantizar 1/16 com forca 100% -> ticks 15/18/12 alinham para 0
        editor
            .apply_transform(
                Some(0),
                Some(&chord_ids),
                &QuantizeTransform {
                    grid: QuantizeGrid::Sixteenth,
                    strength: 1.0,
                },
            )
            .expect("quantize");
        assert!(editor.document().tracks[0]
            .notes
            .iter()
            .all(|n| n.start_tick == 0));

        // Transpor +2 semitons (C -> D)
        editor
            .apply_transform(Some(0), None, &TransposeTransform { semitones: 2 })
            .expect("transpose");
        assert_eq!(editor.document().tracks[0].notes[0].pitch, 62);

        // Alterar duracao e velocidade
        editor
            .apply_transform(
                Some(0),
                Some(&chord_ids),
                &ResizeNotesTransform {
                    delta_duration_ticks: 240,
                    min_duration_ticks: 60,
                },
            )
            .expect("resize");
        assert_eq!(editor.document().tracks[0].notes[0].duration_ticks, 720);

        editor
            .apply_transform(Some(0), Some(&chord_ids), &SetVelocityTransform { velocity: 112 })
            .expect("velocity");
        assert_eq!(editor.document().tracks[0].notes[0].velocity, 112);

        // Undo e Redo
        assert!(editor.undo());
        assert_eq!(editor.document().tracks[0].notes[0].velocity, 85);
        assert!(editor.redo());
        assert_eq!(editor.document().tracks[0].notes[0].velocity, 112);

        // Exportacao drag-and-drop sem salvar definitivamente ainda (DEC-02)
        let temp_mgr = SessionTempManager::new_in(dir.path()).expect("temp mgr");
        let staged = editor.stage_export_for_daw(&temp_mgr).expect("stage");
        assert!(staged.exists());
        assert!(editor.snapshot().offer_save_after_export);
        assert!(editor.snapshot().dirty);

        // Salvamento opcional apos exportacao gera "AcordesSoul edit.mid" e preserva original
        let saved = editor.save_new_version().expect("save version");
        assert_eq!(
            saved.file_name().and_then(|n| n.to_str()),
            Some("AcordesSoul edit.mid")
        );
        assert!(!editor.snapshot().dirty);
        assert!(!editor.snapshot().offer_save_after_export);
        assert_eq!(std::fs::read(&orig_path).expect("orig intact"), orig_bytes);

        // Rascunho persistido e recuperado no SQLite
        let storage = Storage::open(&dir.path().join("seroma.db")).expect("db");
        save_midi_draft(&storage, editor.document()).expect("save draft");
        let restored = load_midi_draft(&storage, &orig_path.to_string_lossy())
            .expect("load draft")
            .expect("draft present");
        assert_eq!(restored.tracks[0].notes[0].pitch, 62);
        clear_midi_draft(&storage, &orig_path.to_string_lossy()).expect("clear draft");
        assert!(load_midi_draft(&storage, &orig_path.to_string_lossy())
            .expect("load cleared")
            .is_none());
    }
}
