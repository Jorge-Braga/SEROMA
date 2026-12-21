pub mod midi_explorer;
pub mod sample_browser;
pub mod shared;

use crate::shared::contracts::{BootstrapInfo, EnvironmentId};

pub fn build_bootstrap_info(schema_version: i64) -> BootstrapInfo {
    BootstrapInfo {
        app_name: "SEROMA".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        db_schema_version: schema_version,
        platform: std::env::consts::OS.to_string(),
        environments: vec![EnvironmentId::SampleBrowser, EnvironmentId::MidiExplorer],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bootstrap_info_declares_two_independent_environments() {
        let info = build_bootstrap_info(1);
        assert_eq!(info.app_name, "SEROMA");
        assert_eq!(info.db_schema_version, 1);
        assert_eq!(
            info.environments,
            vec![EnvironmentId::SampleBrowser, EnvironmentId::MidiExplorer]
        );
    }
}
