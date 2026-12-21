pub mod editor;
pub mod library;
pub mod model;
pub mod parser;
pub mod synth;
pub mod versioning;

use crate::shared::contracts::{EnvironmentId, ModuleStatus};

pub fn build_status() -> ModuleStatus {
    ModuleStatus {
        module: EnvironmentId::MidiExplorer,
        ready: true,
        stage: "etapa-05".to_string(),
        message: "MIDI Explorer completo (edicao nao destrutiva, Undo/Redo, drag DAW e versionamento DEC-02)."
            .to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midi_explorer_status_reports_isolated_module() {
        let status = build_status();
        assert_eq!(status.module, EnvironmentId::MidiExplorer);
        assert!(status.ready);
    }
}
