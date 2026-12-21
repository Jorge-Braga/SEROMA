use crate::shared::contracts::{EnvironmentId, ModuleStatus};

pub fn build_status() -> ModuleStatus {
    ModuleStatus {
        module: EnvironmentId::MidiExplorer,
        ready: true,
        stage: "etapa-00".to_string(),
        message: "Modulo MIDI Explorer isolado e pronto.".to_string(),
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
