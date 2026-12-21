use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnvironmentId {
    SampleBrowser,
    MidiExplorer,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BootstrapInfo {
    pub app_name: String,
    pub version: String,
    pub db_schema_version: i64,
    pub platform: String,
    pub environments: Vec<EnvironmentId>,
}

fn default_language() -> String {
    "pt".to_string()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionState {
    pub active_environment: EnvironmentId,
    pub sample_sidebar_width: u32,
    pub sample_inspector_height: u32,
    pub midi_sidebar_width: u32,
    #[serde(default)]
    pub last_sample_folder: Option<String>,
    #[serde(default)]
    pub last_midi_folder: Option<String>,
    #[serde(default)]
    pub midi_group_versions: bool,
    #[serde(default = "default_language")]
    pub language: String,
}

impl Default for SessionState {
    fn default() -> Self {
        Self {
            active_environment: EnvironmentId::SampleBrowser,
            sample_sidebar_width: 260,
            sample_inspector_height: 190,
            midi_sidebar_width: 280,
            last_sample_folder: None,
            last_midi_folder: None,
            midi_group_versions: false,
            language: default_language(),
        }
    }
}

impl SessionState {
    pub fn sanitized(mut self) -> Self {
        self.sample_sidebar_width = self.sample_sidebar_width.clamp(180, 520);
        self.sample_inspector_height = self.sample_inspector_height.clamp(120, 420);
        self.midi_sidebar_width = self.midi_sidebar_width.clamp(180, 520);
        if !matches!(
            self.language.as_str(),
            "pt" | "en" | "es" | "fr" | "it" | "zh"
        ) {
            self.language = default_language();
        }
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModuleStatus {
    pub module: EnvironmentId,
    pub ready: bool,
    pub stage: String,
    pub message: String,
}
