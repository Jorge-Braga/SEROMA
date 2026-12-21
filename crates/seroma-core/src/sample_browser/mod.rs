pub mod catalog;
pub mod metadata;
pub mod player;
pub mod scanner;
pub mod timestretch;
pub mod waveform;

use crate::shared::contracts::{EnvironmentId, ModuleStatus};

pub fn build_status() -> ModuleStatus {
    ModuleStatus {
        module: EnvironmentId::SampleBrowser,
        ready: true,
        stage: "etapa-03".to_string(),
        message: "Sample Browser completo (FTS5, filtros, categorias virtuais, lote e BPM WSOLA)."
            .to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_browser_status_reports_isolated_module() {
        let status = build_status();
        assert_eq!(status.module, EnvironmentId::SampleBrowser);
        assert!(status.ready);
    }
}
