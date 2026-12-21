import { useEffect } from 'react';
import { MidiExplorerView } from '../features/midi-explorer/MidiExplorerView';
import { SampleBrowserView } from '../features/sample-browser/SampleBrowserView';
import { useSessionStore } from '../shared/state/useSessionStore';
import { AppShell } from '../shared/ui/AppShell';
import { Badge } from '../shared/ui/Badge';
import { ToastNotice } from '../shared/ui/ToastNotice';

export function App() {
  const activeEnvironment = useSessionStore((s) => s.session.active_environment);
  const bootstrap = useSessionStore((s) => s.bootstrap);
  const toast = useSessionStore((s) => s.toast);
  const hydrate = useSessionStore((s) => s.hydrate);
  const setActiveEnvironment = useSessionStore((s) => s.setActiveEnvironment);
  const dismissToast = useSessionStore((s) => s.dismissToast);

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
    activeEnvironment === 'sample_browser' ? 'Sample Browser' : 'MIDI Explorer';

  return (
    <>
      <AppShell
        activeEnvironment={activeEnvironment}
        onChangeEnvironment={setActiveEnvironment}
        topRight={
          <Badge mono tone="neutral">
            v{bootstrap?.version ?? '0.1.0'}
          </Badge>
        }
        statusLeft={
          <>
            <span>Ambiente: <strong>{envLabel}</strong></span>
            <span className="mono">
              SQLite v{bootstrap?.db_schema_version ?? 1}
            </span>
          </>
        }
        statusRight={
          <span className="mono">Ctrl+1 Samples · Ctrl+2 MIDI</span>
        }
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
