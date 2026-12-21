import React from 'react';
import { EnvironmentId } from '../ipc/types';
import { EnvironmentSwitcher } from './EnvironmentSwitcher';
import { StatusBar } from './StatusBar';

interface AppShellProps {
  activeEnvironment: EnvironmentId;
  onChangeEnvironment: (env: EnvironmentId) => void;
  subtitle?: string;
  sampleLabel?: string;
  midiLabel?: string;
  topRight?: React.ReactNode;
  statusLeft: React.ReactNode;
  statusRight?: React.ReactNode;
  children: React.ReactNode;
}

export function AppShell({
  activeEnvironment,
  onChangeEnvironment,
  subtitle = 'Sample & MIDI Explorer',
  sampleLabel,
  midiLabel,
  topRight,
  statusLeft,
  statusRight,
  children,
}: AppShellProps) {
  return (
    <div className="seroma-shell">
      <header className="seroma-topbar">
        <div className="seroma-brand">
          <span className="seroma-brand-dot" aria-hidden="true" />
          <span className="seroma-brand-name">SEROMA</span>
          <span className="seroma-brand-tagline">{subtitle}</span>
        </div>

        <EnvironmentSwitcher
          active={activeEnvironment}
          onChange={onChangeEnvironment}
          sampleLabel={sampleLabel}
          midiLabel={midiLabel}
        />

        <div className="seroma-topbar-right">{topRight}</div>
      </header>

      <main className="seroma-main">{children}</main>

      <StatusBar left={statusLeft} right={statusRight} />
    </div>
  );
}
