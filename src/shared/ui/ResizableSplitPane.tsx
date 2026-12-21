import React, { useCallback, useRef, useState } from 'react';

interface ResizableSplitPaneProps {
  direction: 'horizontal' | 'vertical';
  size: number;
  minSize: number;
  maxSize: number;
  /** Quando invertido (ex.: painel inferior em split vertical), arrastar para cima aumenta o tamanho */
  invert?: boolean;
  onSizeChange: (nextSize: number) => void;
  first: React.ReactNode;
  second: React.ReactNode;
}

export function clampSplitSize(value: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, Math.round(value)));
}

export function ResizableSplitPane({
  direction,
  size,
  minSize,
  maxSize,
  invert = false,
  onSizeChange,
  first,
  second,
}: ResizableSplitPaneProps) {
  const [dragging, setDragging] = useState(false);
  const startPosRef = useRef(0);
  const startSizeRef = useRef(size);

  const clamped = clampSplitSize(size, minSize, maxSize);

  const handleMouseDown = useCallback(
    (event: React.MouseEvent) => {
      event.preventDefault();
      setDragging(true);
      startPosRef.current = direction === 'horizontal' ? event.clientX : event.clientY;
      startSizeRef.current = clamped;

      const handleMouseMove = (moveEvent: MouseEvent) => {
        const current = direction === 'horizontal' ? moveEvent.clientX : moveEvent.clientY;
        const rawDelta = current - startPosRef.current;
        const delta = invert ? -rawDelta : rawDelta;
        const next = clampSplitSize(startSizeRef.current + delta, minSize, maxSize);
        onSizeChange(next);
      };

      const handleMouseUp = () => {
        setDragging(false);
        window.removeEventListener('mousemove', handleMouseMove);
        window.removeEventListener('mouseup', handleMouseUp);
      };

      window.addEventListener('mousemove', handleMouseMove);
      window.addEventListener('mouseup', handleMouseUp);
    },
    [clamped, direction, invert, maxSize, minSize, onSizeChange],
  );

  const handleKeyDown = useCallback(
    (event: React.KeyboardEvent) => {
      const step = event.shiftKey ? 32 : 12;
      const increaseKey = direction === 'horizontal' ? 'ArrowRight' : invert ? 'ArrowUp' : 'ArrowDown';
      const decreaseKey = direction === 'horizontal' ? 'ArrowLeft' : invert ? 'ArrowDown' : 'ArrowUp';

      if (event.key === increaseKey) {
        event.preventDefault();
        onSizeChange(clampSplitSize(clamped + step, minSize, maxSize));
      } else if (event.key === decreaseKey) {
        event.preventDefault();
        onSizeChange(clampSplitSize(clamped - step, minSize, maxSize));
      }
    },
    [clamped, direction, invert, maxSize, minSize, onSizeChange],
  );

  const firstStyle: React.CSSProperties = invert
    ? { flex: 1 }
    : direction === 'horizontal'
      ? { width: `${clamped}px` }
      : { height: `${clamped}px` };

  const secondStyle: React.CSSProperties = invert
    ? direction === 'horizontal'
      ? { width: `${clamped}px`, flex: 'none' }
      : { height: `${clamped}px`, flex: 'none' }
    : {};

  return (
    <div className="seroma-split" data-direction={direction}>
      <div className="seroma-split-first" style={firstStyle}>
        {first}
      </div>
      <div
        role="separator"
        tabIndex={0}
        aria-orientation={direction === 'horizontal' ? 'vertical' : 'horizontal'}
        aria-valuenow={clamped}
        aria-valuemin={minSize}
        aria-valuemax={maxSize}
        className="seroma-split-handle"
        data-dragging={dragging}
        onMouseDown={handleMouseDown}
        onKeyDown={handleKeyDown}
      />
      <div className="seroma-split-second" style={secondStyle}>
        {second}
      </div>
    </div>
  );
}
