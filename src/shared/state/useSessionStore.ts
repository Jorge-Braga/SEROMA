import { create } from 'zustand';
import { ipcClient } from '../ipc/client';
import {
  BootstrapInfo,
  DEFAULT_SESSION_STATE,
  EnvironmentId,
  LanguageCode,
  SessionState,
} from '../ipc/types';

export interface ToastItem {
  id: number;
  message: string;
  tone: 'info' | 'ok' | 'error';
  actionLabel?: string;
  onAction?: () => void;
}

interface SessionStore {
  session: SessionState;
  bootstrap: BootstrapInfo | null;
  hydrated: boolean;
  toast: ToastItem | null;
  hydrate: () => Promise<void>;
  setActiveEnvironment: (env: EnvironmentId) => void;
  setLanguage: (lang: LanguageCode) => void;
  updateLayout: (patch: Partial<Omit<SessionState, 'active_environment'>>) => void;
  showToast: (toast: Omit<ToastItem, 'id'>) => void;
  dismissToast: () => void;
}

let toastSeq = 1;

function persistSession(next: SessionState): void {
  void ipcClient.saveSessionState(next).catch(() => {
    // Falhas de persistencia nao bloqueiam a experiencia musical
  });
}

export const useSessionStore = create<SessionStore>((set, get) => ({
  session: { ...DEFAULT_SESSION_STATE },
  bootstrap: null,
  hydrated: false,
  toast: null,

  hydrate: async () => {
    const [bootstrap, session] = await Promise.all([
      ipcClient.getBootstrapInfo(),
      ipcClient.getSessionState(),
    ]);
    set({ bootstrap, session, hydrated: true });
  },

  setActiveEnvironment: (env) => {
    const next: SessionState = { ...get().session, active_environment: env };
    set({ session: next });
    persistSession(next);
  },

  setLanguage: (language) => {
    const next: SessionState = { ...get().session, language };
    set({ session: next });
    persistSession(next);
  },

  updateLayout: (patch) => {
    const next: SessionState = { ...get().session, ...patch };
    set({ session: next });
    persistSession(next);
  },

  showToast: (toast) => {
    toastSeq += 1;
    set({ toast: { ...toast, id: toastSeq } });
  },

  dismissToast: () => set({ toast: null }),
}));
