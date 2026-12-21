import React, { useEffect, useRef } from 'react';

interface WaveformCanvasProps {
  peaks: [number, number][];
  height: number;
  playheadRatio?: number;
  active?: boolean;
  onSeek?: (ratio: number) => void;
}

export function WaveformCanvas({
  peaks,
  height,
  playheadRatio,
  active = false,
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
      : styles.getPropertyValue('--text-secondary').trim() || '#9ba3b4';
    const centerLine = styles.getPropertyValue('--border-subtle').trim() || '#2a2f3a';
    const headColor = styles.getPropertyValue('--text-primary').trim() || '#eceff4';

    ctx.clearRect(0, 0, width, height);

    const midY = height / 2;
    ctx.strokeStyle = centerLine;
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(0, midY);
    ctx.lineTo(width, midY);
    ctx.stroke();

    if (peaks.length > 0) {
      const barW = width / peaks.length;
      ctx.fillStyle = waveColor;
      for (let i = 0; i < peaks.length; i++) {
        const [minV, maxV] = peaks[i];
        const amp = Math.max(Math.abs(minV), Math.abs(maxV));
        const barH = Math.max(1.5, amp * (height - 4));
        ctx.fillRect(i * barW, midY - barH / 2, Math.max(1, barW - 0.6), barH);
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
  }, [peaks, height, playheadRatio, active]);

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
