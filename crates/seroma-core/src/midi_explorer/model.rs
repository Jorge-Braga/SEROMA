use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InternalInstrument {
    Piano,
    Bass,
    Guitar,
    Drums,
    Synth,
}

impl InternalInstrument {
    pub fn from_gm_program(program: u8, channel: u8) -> Self {
        if channel == 9 {
            return Self::Drums;
        }
        match program {
            0..=7 => Self::Piano,
            24..=31 => Self::Guitar,
            32..=39 => Self::Bass,
            80..=103 => Self::Synth,
            _ => Self::Piano,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Piano => "Piano",
            Self::Bass => "Baixo",
            Self::Guitar => "Guitarra",
            Self::Drums => "Bateria",
            Self::Synth => "Synth",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MidiNote {
    pub id: u64,
    pub pitch: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
    pub channel: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MidiTrack {
    pub index: usize,
    pub name: String,
    pub channel: u8,
    pub instrument: InternalInstrument,
    pub muted: bool,
    pub solo: bool,
    pub notes: Vec<MidiNote>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MidiDocument {
    pub source_path: Option<String>,
    pub ppqn: u16,
    pub bpm: f64,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub tracks: Vec<MidiTrack>,
}

impl MidiDocument {
    pub fn total_ticks(&self) -> u64 {
        self.tracks
            .iter()
            .flat_map(|t| t.notes.iter())
            .map(|n| n.start_tick + n.duration_ticks)
            .max()
            .unwrap_or(self.ppqn as u64 * 4)
    }

    /// Retorna indices das pistas audiveis respeitando regras padrao de Solo e Mute.
    pub fn audible_track_indices(&self) -> Vec<usize> {
        let any_solo = self.tracks.iter().any(|t| t.solo);
        self.tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| if any_solo { t.solo } else { !t.muted })
            .map(|(idx, _)| idx)
            .collect()
    }

    pub fn next_note_id(&self) -> u64 {
        self.tracks
            .iter()
            .flat_map(|t| t.notes.iter())
            .map(|n| n.id)
            .max()
            .unwrap_or(0)
            + 1
    }
}
