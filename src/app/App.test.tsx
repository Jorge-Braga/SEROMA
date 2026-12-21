import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';
import { App } from './App';
import { ipcClient } from '../shared/ipc/client';
import { DEFAULT_SESSION_STATE } from '../shared/ipc/types';
import { useSessionStore } from '../shared/state/useSessionStore';

describe('AppShell e alternância de ambientes', () => {
  beforeEach(async () => {
    await ipcClient.saveSessionState({ ...DEFAULT_SESSION_STATE });
    useSessionStore.setState({
      session: { ...DEFAULT_SESSION_STATE },
      bootstrap: null,
      hydrated: false,
      toast: null,
    });
  });

  it('renderiza Sample & MIDI Explorer e alterna ambientes por clique', async () => {
    render(<App />);
    expect(await screen.findByText('Sample Browser pronto')).toBeInTheDocument();
    expect(screen.getByText('Sample & MIDI Explorer')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: /MIDI Explorer/i }));
    expect(screen.getByText('MIDI Explorer pronto')).toBeInTheDocument();
  });

  it('alterna ambientes usando atalhos de teclado Ctrl+2 e Ctrl+1', async () => {
    render(<App />);
    expect(await screen.findByText('Sample Browser pronto')).toBeInTheDocument();

    fireEvent.keyDown(window, { key: '2', ctrlKey: true });
    expect(screen.getByText('MIDI Explorer pronto')).toBeInTheDocument();

    fireEvent.keyDown(window, { key: '1', ctrlKey: true });
    expect(screen.getByText('Sample Browser pronto')).toBeInTheDocument();
  });
});
