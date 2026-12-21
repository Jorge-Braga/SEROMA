import React from 'react';

interface BadgeProps {
  children: React.ReactNode;
  tone?: 'neutral' | 'accent' | 'midi' | 'ok';
  mono?: boolean;
}

export function Badge({ children, tone = 'neutral', mono = false }: BadgeProps) {
  return (
    <span className={`seroma-badge${mono ? ' mono' : ''}`} data-tone={tone}>
      {children}
    </span>
  );
}
