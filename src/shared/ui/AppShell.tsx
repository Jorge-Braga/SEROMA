import React from 'react';
import { EnvironmentId } from '../ipc/types';
import { EnvironmentSwitcher } from './EnvironmentSwitcher';
import { StatusBar } from './StatusBar';

interface AppShellProps {
  activeEnvironment: EnvironmentId;
  onChangeEnvironment: (env: EnvironmentId) => void;
  topRight?: React.ReactNode;
  statusLeft: React.ReactNode;
  statusRight?: React.ReactNode;
  children: React.ReactNode;
}

export function AppShell({
  activeEnvironment,
  onChangeEnvironment,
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
          <span className="seroma-brand-tagline">Menos cliques, mais música</span>
        </div>

        <EnvironmentSwitcher
          active={activeEnvironment}
          onChange={onChangeEnvironment}
        />

        <div className="seroma-topbar-right">{topRight}</div>
      </header>

      <main className="seroma-main">{children}</main>

      <StatusBar left={statusLeft} right={statusRight} />
    </div>
  );
}
