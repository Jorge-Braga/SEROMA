import React, { useEffect, useRef } from 'react';

interface WaveformCanvasProps {
  peaks: [number, number][];
  height: number;
  playheadRatio?: number;
  active?: boolean;
  compact?: boolean;
  onSeek?: (ratio: number) => void;
}

export function WaveformCanvas({
  peaks,
  height,
  playheadRatio,
  active = false,
  compact = false,
  onSeek,
}: WaveformCanvasProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const width = canvas.clientWidth || 160;
    const dpr = window.devicePixelRatio || 1;
    canvas.width = Math.max(1, Math.floor(width * dpr));
    canvas.height = Math.max(1, Math.floor(height * dpr));
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    const styles = getComputedStyle(document.documentElement);
    const waveColor = active
      ? styles.getPropertyValue('--accent-primary').trim() || '#e0a44b'
      : styles.getPropertyValue('--text-muted').trim() || '#6c7486';
    const centerLine = styles.getPropertyValue('--border-subtle').trim() || '#2a2f3a';
    const headColor = styles.getPropertyValue('--text-primary').trim() || '#eceff4';

    ctx.clearRect(0, 0, width, height);

    const midY = height / 2;
    if (!compact) {
      ctx.strokeStyle = centerLine;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(0, midY);
      ctx.lineTo(width, midY);
      ctx.stroke();
    }

    if (peaks.length > 0) {
      // Barras verticais finas e espacadas estilo referencia
      const targetBars = compact ? Math.min(peaks.length, Math.floor(width / 3.5)) : peaks.length;
      const step = peaks.length / Math.max(1, targetBars);
      const slotW = width / Math.max(1, targetBars);
      const barW = compact ? Math.max(1.5, Math.min(2.2, slotW - 1.4)) : Math.max(1.2, slotW - 0.8);

      ctx.fillStyle = waveColor;
      for (let i = 0; i < targetBars; i++) {
        const srcIdx = Math.min(peaks.length - 1, Math.floor(i * step));
        const [minV, maxV] = peaks[srcIdx];
        const amp = Math.max(Math.abs(minV), Math.abs(maxV));
        const barH = Math.max(2, amp * (height - (compact ? 4 : 8)));
        const x = i * slotW + (slotW - barW) / 2;
        const y = midY - barH / 2;
        ctx.fillRect(x, y, barW, barH);
      }
    }

    if (typeof playheadRatio === 'number' && playheadRatio >= 0 && playheadRatio <= 1) {
      const x = playheadRatio * width;
      ctx.strokeStyle = headColor;
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      ctx.moveTo(x, 0);
      ctx.lineTo(x, height);
      ctx.stroke();
    }
  }, [peaks, height, playheadRatio, active, compact]);

  const handleClick = (event: React.MouseEvent<HTMLCanvasElement>) => {
    if (!onSeek || !canvasRef.current) return;
    const rect = canvasRef.current.getBoundingClientRect();
    const ratio = Math.max(0, Math.min(1, (event.clientX - rect.left) / rect.width));
    onSeek(ratio);
  };

  return (
    <canvas
      ref={canvasRef}
      style={{
        width: '100%',
        height: `${height}px`,
        display: 'block',
        cursor: onSeek ? 'pointer' : 'default',
      }}
      onClick={handleClick}
    />
  );
}
