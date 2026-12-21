import React, { useEffect, useRef } from 'react';
import { MidiNote } from '../../shared/ipc/types';

interface PianoRollCanvasProps {
  notes: MidiNote[];
  ppqn: number;
  selectedIds: number[];
  onSelectNotes: (ids: number[]) => void;
  onAddNote: (pitch: number, startTick: number) => void;
  onPreviewPitch: (pitch: number) => void;
}

const MIN_PITCH = 36; // C2
const MAX_PITCH = 84; // C6
const KEY_COL_WIDTH = 44;
const ROW_HEIGHT = 14;
const PIXELS_PER_BEAT = 64;

const NOTE_NAMES = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];

function isBlackKey(pitch: number): boolean {
  return [1, 3, 6, 8, 10].includes(pitch % 12);
}

export function PianoRollCanvas({
  notes,
  ppqn,
  selectedIds,
  onSelectNotes,
  onAddNote,
  onPreviewPitch,
}: PianoRollCanvasProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const rows = MAX_PITCH - MIN_PITCH + 1;
  const totalHeight = rows * ROW_HEIGHT;
  const maxTick = Math.max(
    ppqn * 16,
    ...notes.map((n) => n.start_tick + n.duration_ticks + ppqn * 4),
  );
  const totalWidth = KEY_COL_WIDTH + Math.ceil((maxTick / ppqn) * PIXELS_PER_BEAT);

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
    const midiAccent = styles.getPropertyValue('--accent-midi').trim() || '#58b4d1';
    const primaryAccent = styles.getPropertyValue('--accent-primary').trim() || '#e0a44b';

    ctx.fillStyle = bgApp;
    ctx.fillRect(0, 0, totalWidth, totalHeight);

    // Linhas de pitch + teclas musicais a esquerda
    for (let p = MAX_PITCH; p >= MIN_PITCH; p--) {
      const row = MAX_PITCH - p;
      const y = row * ROW_HEIGHT;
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

    // Grade vertical de tempos e compassos
    const totalBeats = Math.ceil(maxTick / ppqn);
    for (let b = 0; b <= totalBeats; b++) {
      const x = KEY_COL_WIDTH + b * PIXELS_PER_BEAT;
      ctx.strokeStyle = b % 4 === 0 ? borderStrong : borderSubtle;
      ctx.lineWidth = b % 4 === 0 ? 1.2 : 0.7;
      ctx.beginPath();
      ctx.moveTo(x, 0);
      ctx.lineTo(x, totalHeight);
      ctx.stroke();
    }

    // Notas MIDI
    const selectedSet = new Set(selectedIds);
    for (const note of notes) {
      if (note.pitch < MIN_PITCH || note.pitch > MAX_PITCH) continue;
      const row = MAX_PITCH - note.pitch;
      const x = KEY_COL_WIDTH + (note.start_tick / ppqn) * PIXELS_PER_BEAT;
      const w = Math.max(6, (note.duration_ticks / ppqn) * PIXELS_PER_BEAT);
      const y = row * ROW_HEIGHT + 1;
      const h = ROW_HEIGHT - 2;

      const selected = selectedSet.has(note.id);
      ctx.fillStyle = selected ? primaryAccent : midiAccent;
      ctx.globalAlpha = selected ? 1.0 : 0.45 + (note.velocity / 127) * 0.55;
      ctx.fillRect(x, y, w, h);
      ctx.globalAlpha = 1.0;
    }
  }, [maxTick, notes, ppqn, selectedIds, totalHeight, totalWidth]);

  const handleClick = (event: React.MouseEvent<HTMLCanvasElement>) => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const rect = canvas.getBoundingClientRect();
    const x = event.clientX - rect.left;
    const y = event.clientY - rect.top;

    const row = Math.floor(y / ROW_HEIGHT);
    const pitch = MAX_PITCH - row;
    if (pitch < MIN_PITCH || pitch > MAX_PITCH) return;

    if (x < KEY_COL_WIDTH) {
      onPreviewPitch(pitch);
      return;
    }

    const clickedTick = Math.max(0, Math.round(((x - KEY_COL_WIDTH) / PIXELS_PER_BEAT) * ppqn));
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
      const step = Math.max(1, Math.round(ppqn / 4));
      const snapped = Math.floor(clickedTick / step) * step;
      onAddNote(pitch, snapped);
      onPreviewPitch(pitch);
    } else {
      onSelectNotes([]);
    }
  };

  return (
    <div className="seroma-pianoroll-scroll">
      <canvas
        ref={canvasRef}
        style={{ width: `${totalWidth}px`, height: `${totalHeight}px`, display: 'block' }}
        onClick={handleClick}
      />
    </div>
  );
}
