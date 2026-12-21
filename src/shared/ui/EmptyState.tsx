import React from 'react';

interface EmptyStateProps {
  icon?: React.ReactNode;
  title: string;
  description: string;
  action?: React.ReactNode;
}

export function EmptyState({ icon, title, description, action }: EmptyStateProps) {
  return (
    <div className="seroma-empty">
      {icon ? <div className="seroma-empty-icon">{icon}</div> : null}
      <h3 className="seroma-empty-title">{title}</h3>
      <p className="seroma-empty-desc">{description}</p>
      {action ? <div>{action}</div> : null}
    </div>
  );
}
