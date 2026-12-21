import { useEffect } from 'react';
import { MidiExplorerView } from '../features/midi-explorer/MidiExplorerView';
import { SampleBrowserView } from '../features/sample-browser/SampleBrowserView';
import { useI18n } from '../shared/i18n/useI18n';
import { useSessionStore } from '../shared/state/useSessionStore';
import { AppShell } from '../shared/ui/AppShell';
import { Badge } from '../shared/ui/Badge';
import { LanguageSelector } from '../shared/ui/LanguageSelector';
import { ToastNotice } from '../shared/ui/ToastNotice';

export function App() {
  const activeEnvironment = useSessionStore((s) => s.session.active_environment);
  const bootstrap = useSessionStore((s) => s.bootstrap);
  const toast = useSessionStore((s) => s.toast);
  const hydrate = useSessionStore((s) => s.hydrate);
  const setActiveEnvironment = useSessionStore((s) => s.setActiveEnvironment);
  const dismissToast = useSessionStore((s) => s.dismissToast);
  const { language, t, setLanguage } = useI18n();

  useEffect(() => {
    void hydrate();
  }, [hydrate]);

  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && !event.altKey) {
        if (event.key === '1') {
          event.preventDefault();
          setActiveEnvironment('sample_browser');
        } else if (event.key === '2') {
          event.preventDefault();
          setActiveEnvironment('midi_explorer');
        }
      }
    };

    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [setActiveEnvironment]);

  const envLabel =
    activeEnvironment === 'sample_browser' ? t.envSampleBrowser : t.envMidiExplorer;

  return (
    <>
      <AppShell
        activeEnvironment={activeEnvironment}
        onChangeEnvironment={setActiveEnvironment}
        subtitle={t.subtitle}
        sampleLabel={t.envSampleBrowser}
        midiLabel={t.envMidiExplorer}
        topRight={
          <>
            <LanguageSelector value={language} onChange={setLanguage} />
            <Badge mono tone="neutral">
              v{bootstrap?.version ?? '0.1.0'}
            </Badge>
          </>
        }
        statusLeft={
          <>
            <span>
              {t.statusEnv}: <strong>{envLabel}</strong>
            </span>
            <span className="mono">
              SQLite v{bootstrap?.db_schema_version ?? 4}
            </span>
          </>
        }
        statusRight={<span className="mono">{t.statusShortcuts}</span>}
      >
        {activeEnvironment === 'sample_browser' ? (
          <SampleBrowserView />
        ) : (
          <MidiExplorerView />
        )}
      </AppShell>

      {toast ? (
        <ToastNotice
          message={toast.message}
          tone={toast.tone}
          actionLabel={toast.actionLabel}
          onAction={toast.onAction}
          onDismiss={dismissToast}
        />
      ) : null}
    </>
  );
}
