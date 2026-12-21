import React from 'react';

interface ToolbarProps {
  title?: string;
  left?: React.ReactNode;
  right?: React.ReactNode;
}

export function Toolbar({ title, left, right }: ToolbarProps) {
  return (
    <div className="seroma-toolbar">
      <div className="seroma-toolbar-group">
        {title ? <span className="seroma-toolbar-title">{title}</span> : null}
        {left}
      </div>
      {right ? <div className="seroma-toolbar-group">{right}</div> : null}
    </div>
  );
}
