import { invoke } from '@tauri-apps/api/core';
import {
  BootstrapInfo,
  DEFAULT_SESSION_STATE,
  ModuleStatus,
  SessionState,
} from './types';

function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

let memorySession: SessionState = { ...DEFAULT_SESSION_STATE };

export const ipcClient = {
  async getBootstrapInfo(): Promise<BootstrapInfo> {
    if (!isTauriRuntime()) {
      return {
        app_name: 'SEROMA',
        version: '0.1.0',
        db_schema_version: 1,
        platform: 'web-preview',
        environments: ['sample_browser', 'midi_explorer'],
      };
    }
    return invoke<BootstrapInfo>('app_get_bootstrap_info');
  },

  async getSessionState(): Promise<SessionState> {
    if (!isTauriRuntime()) {
      return { ...memorySession };
    }
    return invoke<SessionState>('session_get_state');
  },

  async saveSessionState(session: SessionState): Promise<void> {
    memorySession = { ...session };
    if (!isTauriRuntime()) {
      return;
    }
    await invoke<void>('session_save_state', { session });
  },

  async getSampleBrowserStatus(): Promise<ModuleStatus> {
    if (!isTauriRuntime()) {
      return {
        module: 'sample_browser',
        ready: true,
        stage: 'etapa-00',
        message: 'Sample Browser pronto (preview)',
      };
    }
    return invoke<ModuleStatus>('sample_browser_get_status');
  },

  async getMidiExplorerStatus(): Promise<ModuleStatus> {
    if (!isTauriRuntime()) {
      return {
        module: 'midi_explorer',
        ready: true,
        stage: 'etapa-00',
        message: 'MIDI Explorer pronto (preview)',
      };
    }
    return invoke<ModuleStatus>('midi_explorer_get_status');
  },
};
