export type EnvironmentId = 'sample_browser' | 'midi_explorer';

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
}

export interface ModuleStatus {
  module: EnvironmentId;
  ready: boolean;
  stage: string;
  message: string;
}

export const DEFAULT_SESSION_STATE: SessionState = {
  active_environment: 'sample_browser',
  sample_sidebar_width: 260,
  sample_inspector_height: 190,
  midi_sidebar_width: 280,
};
