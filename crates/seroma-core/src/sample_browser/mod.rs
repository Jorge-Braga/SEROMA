use crate::shared::contracts::{EnvironmentId, ModuleStatus};

pub fn build_status() -> ModuleStatus {
    ModuleStatus {
        module: EnvironmentId::SampleBrowser,
        ready: true,
        stage: "etapa-00".to_string(),
        message: "Modulo Sample Browser isolado e pronto.".to_string(),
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
