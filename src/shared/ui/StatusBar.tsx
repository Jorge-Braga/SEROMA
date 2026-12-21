import React from 'react';

interface StatusBarProps {
  left: React.ReactNode;
  right?: React.ReactNode;
}

export function StatusBar({ left, right }: StatusBarProps) {
  return (
    <footer className="seroma-statusbar" role="status">
      <div className="seroma-statusbar-group">{left}</div>
      {right ? <div className="seroma-statusbar-group">{right}</div> : null}
    </footer>
  );
}
