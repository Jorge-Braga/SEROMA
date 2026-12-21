import { X } from 'lucide-react';
import { IconButton } from './IconButton';

interface ToastNoticeProps {
  message: string;
  tone?: 'info' | 'ok' | 'error';
  actionLabel?: string;
  onAction?: () => void;
  onDismiss: () => void;
}

export function ToastNotice({
  message,
  tone = 'info',
  actionLabel,
  onAction,
  onDismiss,
}: ToastNoticeProps) {
  return (
    <div className="seroma-toast" data-tone={tone} role="alert">
      <span>{message}</span>
      {actionLabel && onAction ? (
        <IconButton active onClick={onAction} label={actionLabel} />
      ) : null}
      <IconButton aria-label="Fechar aviso" onClick={onDismiss}>
        <X size={14} />
      </IconButton>
    </div>
  );
}
