import React from 'react';

interface IconButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  active?: boolean;
  variant?: 'default' | 'midi';
  label?: string;
}

export function IconButton({
  active = false,
  variant = 'default',
  label,
  children,
  className = '',
  ...props
}: IconButtonProps) {
  return (
    <button
      type="button"
      className={`seroma-icon-btn ${className}`.trim()}
      data-active={active}
      data-variant={variant}
      {...props}
    >
      {children}
      {label ? <span>{label}</span> : null}
    </button>
  );
}
