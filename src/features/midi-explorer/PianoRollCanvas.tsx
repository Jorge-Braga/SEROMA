import React, { useEffect, useRef } from 'react';
import { MidiNote } from '../../shared/ipc/types';

interface PianoRollCanvasProps {
  notes: MidiNote[];
  ppqn: number;
  timeSigNum?: number;
  selectedIds: number[];
  playheadTick?: number | null;
  isPlaying?: boolean;
  loopEnabled?: boolean;
  loopEndTick?: number | null;
  onSelectNotes: (ids: number[]) => void;
  onAddNote: (pitch: number, startTick: number) => void;
  onPreviewPitch: (pitch: number) => void;
  onSeekTick?: (tick: number) => void;
}

const MIN_PITCH = 36; // C2
const MAX_PITCH = 84; // C6
const KEY_COL_WIDTH = 44;
const RULER_HEIGHT = 22;
const ROW_HEIGHT = 14;
const PIXELS_PER_BEAT = 64;

const NOTE_NAMES = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];

function isBlackKey(pitch: number): boolean {
  return [1, 3, 6, 8, 10].includes(pitch % 12);
}

export function PianoRollCanvas({
  notes,
  ppqn,
  timeSigNum = 4,
  selectedIds,
  playheadTick = null,
  isPlaying = false,
  loopEnabled = false,
  loopEndTick = null,
  onSelectNotes,
  onAddNote,
  onPreviewPitch,
  onSeekTick,
}: PianoRollCanvasProps) {
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const rows = MAX_PITCH - MIN_PITCH + 1;
  const gridHeight = rows * ROW_HEIGHT;
  const totalHeight = RULER_HEIGHT + gridHeight;
  const safePpqn = Math.max(1, ppqn);
  const beatsPerBar = Math.max(1, timeSigNum);
  const maxTick = Math.max(
    safePpqn * 16,
    loopEndTick ?? 0,
    ...notes.map((n) => n.start_tick + n.duration_ticks + safePpqn * 4),
  );
  const totalWidth = KEY_COL_WIDTH + Math.ceil((maxTick / safePpqn) * PIXELS_PER_BEAT);

  // Auto-scroll horizontal suave acompanhando a barra durante a reproducao
  useEffect(() => {
    if (!isPlaying || playheadTick === null) return;
    const container = scrollRef.current;
    if (!container) return;
    const x = KEY_COL_WIDTH + (playheadTick / safePpqn) * PIXELS_PER_BEAT;
    const viewLeft = container.scrollLeft;
    const viewRight = viewLeft + container.clientWidth;
    if (x < viewLeft + KEY_COL_WIDTH + 20) {
      container.scrollLeft = Math.max(0, x - KEY_COL_WIDTH - 40);
    } else if (x > viewRight - 60) {
      container.scrollLeft = Math.max(0, x - container.clientWidth * 0.35);
    }
  }, [isPlaying, playheadTick, safePpqn]);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const dpr = window.devicePixelRatio || 1;
    canvas.width = Math.floor(totalWidth * dpr);
    canvas.height = Math.floor(totalHeight * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    const styles = getComputedStyle(document.documentElement);
    const bgApp = styles.getPropertyValue('--bg-app').trim() || '#111317';
    const bgPanel = styles.getPropertyValue('--bg-panel').trim() || '#171a20';
    const bgElevated = styles.getPropertyValue('--bg-elevated').trim() || '#1f232b';
    const borderSubtle = styles.getPropertyValue('--border-subtle').trim() || '#2a2f3a';
    const borderStrong = styles.getPropertyValue('--border-strong').trim() || '#3a4150';
    const textMuted = styles.getPropertyValue('--text-muted').trim() || '#6c7486';
    const textPrimary = styles.getPropertyValue('--text-primary').trim() || '#e8ecf2';
    const midiAccent = styles.getPropertyValue('--accent-midi').trim() || '#58b4d1';
    const primaryAccent = styles.getPropertyValue('--accent-primary').trim() || '#e0a44b';
    const playheadGreen = styles.getPropertyValue('--playhead-green').trim() || '#4ade80';
    const playheadGreenSoft =
      styles.getPropertyValue('--playhead-green-soft').trim() || 'rgba(74, 222, 128, 0.2)';

    ctx.fillStyle = bgApp;
    ctx.fillRect(0, 0, totalWidth, totalHeight);

    // Regua superior de compassos (clicavel para seek)
    ctx.fillStyle = bgElevated;
    ctx.fillRect(0, 0, totalWidth, RULER_HEIGHT);

    if (loopEnabled && loopEndTick && loopEndTick > 0) {
      const loopW = (loopEndTick / safePpqn) * PIXELS_PER_BEAT;
      ctx.fillStyle = playheadGreenSoft;
      ctx.fillRect(KEY_COL_WIDTH, 0, loopW, RULER_HEIGHT);
      ctx.fillStyle = playheadGreen;
      ctx.fillRect(KEY_COL_WIDTH, 0, loopW, 2);
    }

    ctx.strokeStyle = borderStrong;
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(0, RULER_HEIGHT);
    ctx.lineTo(totalWidth, RULER_HEIGHT);
    ctx.stroke();

    // Linhas de pitch + teclas musicais a esquerda
    for (let p = MAX_PITCH; p >= MIN_PITCH; p--) {
      const row = MAX_PITCH - p;
      const y = RULER_HEIGHT + row * ROW_HEIGHT;
      const black = isBlackKey(p);

      ctx.fillStyle = black ? bgApp : bgPanel;
      ctx.fillRect(KEY_COL_WIDTH, y, totalWidth - KEY_COL_WIDTH, ROW_HEIGHT);

      ctx.fillStyle = black ? bgApp : bgElevated;
      ctx.fillRect(0, y, KEY_COL_WIDTH, ROW_HEIGHT);

      ctx.strokeStyle = borderSubtle;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(0, y + ROW_HEIGHT);
      ctx.lineTo(totalWidth, y + ROW_HEIGHT);
      ctx.stroke();

      if (p % 12 === 0) {
        const octave = Math.floor(p / 12) - 1;
        ctx.fillStyle = textMuted;
        ctx.font = '10px Consolas, monospace';
        ctx.fillText(`${NOTE_NAMES[0]}${octave}`, 6, y + ROW_HEIGHT - 3);
      }
    }

    // Grade vertical de tempos e compassos + numeracao na regua
    const totalBeats = Math.ceil(maxTick / safePpqn);
    for (let b = 0; b <= totalBeats; b++) {
      const x = KEY_COL_WIDTH + b * PIXELS_PER_BEAT;
      const isBar = b % beatsPerBar === 0;
      ctx.strokeStyle = isBar ? borderStrong : borderSubtle;
      ctx.lineWidth = isBar ? 1.2 : 0.7;
      ctx.beginPath();
      ctx.moveTo(x, isBar ? 0 : RULER_HEIGHT);
      ctx.lineTo(x, totalHeight);
      ctx.stroke();

      if (isBar) {
        const barNum = Math.floor(b / beatsPerBar) + 1;
        ctx.fillStyle = textMuted;
        ctx.font = '10px Consolas, monospace';
        ctx.fillText(`${barNum}`, x + 4, 14);
      }
    }

    // Marcador de fim do loop
    if (loopEnabled && loopEndTick && loopEndTick > 0) {
      const loopX = KEY_COL_WIDTH + (loopEndTick / safePpqn) * PIXELS_PER_BEAT;
      ctx.strokeStyle = playheadGreen;
      ctx.lineWidth = 1.5;
      ctx.setLineDash([4, 3]);
      ctx.beginPath();
      ctx.moveTo(loopX, RULER_HEIGHT);
      ctx.lineTo(loopX, totalHeight);
      ctx.stroke();
      ctx.setLineDash([]);
    }

    // Notas MIDI (com brilho verde de alto contraste ao vivo quando a barra passa por elas)
    const selectedSet = new Set(selectedIds);
    for (const note of notes) {
      if (note.pitch < MIN_PITCH || note.pitch > MAX_PITCH) continue;
      const row = MAX_PITCH - note.pitch;
      const x = KEY_COL_WIDTH + (note.start_tick / safePpqn) * PIXELS_PER_BEAT;
      const w = Math.max(6, (note.duration_ticks / safePpqn) * PIXELS_PER_BEAT);
      const y = RULER_HEIGHT + row * ROW_HEIGHT + 1;
      const h = ROW_HEIGHT - 2;

      const selected = selectedSet.has(note.id);
      const activeNow =
        isPlaying &&
        playheadTick !== null &&
        playheadTick >= note.start_tick &&
        playheadTick <= note.start_tick + note.duration_ticks;

      ctx.fillStyle = activeNow ? playheadGreen : selected ? primaryAccent : midiAccent;
      ctx.globalAlpha = activeNow || selected ? 1.0 : 0.45 + (note.velocity / 127) * 0.55;
      ctx.fillRect(x, y, w, h);
      ctx.globalAlpha = 1.0;

      if (activeNow) {
        ctx.strokeStyle = textPrimary;
        ctx.lineWidth = 1.2;
        ctx.strokeRect(x, y, w, h);
      }
    }

    // Barra verde de alto contraste acompanhando a evolucao das notas (Playhead)
    if (playheadTick !== null && playheadTick >= 0) {
      const px = KEY_COL_WIDTH + (playheadTick / safePpqn) * PIXELS_PER_BEAT;
      ctx.fillStyle = playheadGreenSoft;
      ctx.fillRect(px - 3, RULER_HEIGHT, 6, gridHeight);

      ctx.strokeStyle = playheadGreen;
      ctx.lineWidth = 2.5;
      ctx.beginPath();
      ctx.moveTo(px, 0);
      ctx.lineTo(px, totalHeight);
      ctx.stroke();

      // Cabecote triangular verde na regua superior
      ctx.fillStyle = playheadGreen;
      ctx.beginPath();
      ctx.moveTo(px - 6, 0);
      ctx.lineTo(px + 6, 0);
      ctx.lineTo(px, 10);
      ctx.closePath();
      ctx.fill();
    }
  }, [
    beatsPerBar,
    gridHeight,
    isPlaying,
    loopEnabled,
    loopEndTick,
    maxTick,
    notes,
    playheadTick,
    safePpqn,
    selectedIds,
    totalHeight,
    totalWidth,
  ]);

  const handleClick = (event: React.MouseEvent<HTMLCanvasElement>) => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const rect = canvas.getBoundingClientRect();
    const x = event.clientX - rect.left;
    const y = event.clientY - rect.top;

    // Clique na regua superior faz seek instantaneo
    if (y < RULER_HEIGHT) {
      if (x >= KEY_COL_WIDTH && onSeekTick) {
        const clickedTick = Math.max(
          0,
          Math.round(((x - KEY_COL_WIDTH) / PIXELS_PER_BEAT) * safePpqn),
        );
        onSeekTick(clickedTick);
      }
      return;
    }

    const row = Math.floor((y - RULER_HEIGHT) / ROW_HEIGHT);
    const pitch = MAX_PITCH - row;
    if (pitch < MIN_PITCH || pitch > MAX_PITCH) return;

    if (x < KEY_COL_WIDTH) {
      onPreviewPitch(pitch);
      return;
    }

    const clickedTick = Math.max(
      0,
      Math.round(((x - KEY_COL_WIDTH) / PIXELS_PER_BEAT) * safePpqn),
    );
    const hit = notes.find(
      (n) =>
        n.pitch === pitch &&
        clickedTick >= n.start_tick &&
        clickedTick <= n.start_tick + n.duration_ticks,
    );

    if (hit) {
      onPreviewPitch(hit.pitch);
      if (event.shiftKey) {
        const exists = selectedIds.includes(hit.id);
        onSelectNotes(
          exists ? selectedIds.filter((id) => id !== hit.id) : [...selectedIds, hit.id],
        );
      } else {
        onSelectNotes([hit.id]);
      }
    } else if (event.detail >= 2) {
      // Duplo clique cria nota na grade de semicolcheia
      const step = Math.max(1, Math.round(safePpqn / 4));
      const snapped = Math.floor(clickedTick / step) * step;
      onAddNote(pitch, snapped);
      onPreviewPitch(pitch);
    } else {
      onSelectNotes([]);
    }
  };

  return (
    <div ref={scrollRef} className="seroma-pianoroll-scroll">
      <canvas
        ref={canvasRef}
        style={{ width: `${totalWidth}px`, height: `${totalHeight}px`, display: 'block' }}
        onClick={handleClick}
      />
    </div>
  );
}
