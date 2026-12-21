import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { EmptyState } from './EmptyState';
import { LanguageSelector } from './LanguageSelector';
import { ResizableSplitPane, clampSplitSize } from './ResizableSplitPane';
import { ToastNotice } from './ToastNotice';

describe('Componentes reutilizáveis DEC-04', () => {
  it('ResizableSplitPane respeita limites mínimo/máximo e dispara callback por teclado', () => {
    const onSizeChange = vi.fn();
    render(
      <ResizableSplitPane
        direction="horizontal"
        size={200}
        minSize={180}
        maxSize={300}
        onSizeChange={onSizeChange}
        first={<div>Painel A</div>}
        second={<div>Painel B</div>}
      />,
    );

    const sep = screen.getByRole('separator');
    fireEvent.keyDown(sep, { key: 'ArrowRight' });
    expect(onSizeChange).toHaveBeenCalledWith(212);

    expect(clampSplitSize(50, 180, 300)).toBe(180);
    expect(clampSplitSize(500, 180, 300)).toBe(300);
  });

  it('ToastNotice renderiza mensagem, ação opcional e botão de fechamento', () => {
    const onAction = vi.fn();
    const onDismiss = vi.fn();
    render(
      <ToastNotice
        message="MIDI exportado para a DAW"
        tone="ok"
        actionLabel="Salvar versão"
        onAction={onAction}
        onDismiss={onDismiss}
      />,
    );

    expect(screen.getByRole('alert')).toHaveTextContent('MIDI exportado para a DAW');
    fireEvent.click(screen.getByRole('button', { name: 'Salvar versão' }));
    expect(onAction).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole('button', { name: 'Fechar aviso' }));
    expect(onDismiss).toHaveBeenCalledTimes(1);
  });

  it('EmptyState exibe título e descrição limpos', () => {
    render(
      <EmptyState
        title="Biblioteca vazia"
        description="Adicione uma pasta para começar."
      />,
    );
    expect(screen.getByText('Biblioteca vazia')).toBeInTheDocument();
    expect(screen.getByText('Adicione uma pasta para começar.')).toBeInTheDocument();
  });

  it('LanguageSelector exibe opções textuais (sem bandeiras) e permite trocar idioma', () => {
    const onChange = vi.fn();
    render(<LanguageSelector value="pt" onChange={onChange} />);

    fireEvent.click(screen.getByRole('button', { name: 'Idioma da interface' }));
    expect(screen.getByRole('option', { name: 'English' })).toBeInTheDocument();
    expect(screen.getByRole('option', { name: 'Español' })).toBeInTheDocument();
    expect(screen.getByRole('option', { name: 'Français' })).toBeInTheDocument();
    expect(screen.getByRole('option', { name: 'Italiano' })).toBeInTheDocument();
    expect(screen.getByRole('option', { name: '中文' })).toBeInTheDocument();

    fireEvent.click(screen.getByRole('option', { name: '中文' }));
    expect(onChange).toHaveBeenCalledWith('zh');
  });
});
