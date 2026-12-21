import { Layers, Music2, Piano } from 'lucide-react';
import { useSessionStore } from '../../shared/state/useSessionStore';
import { Badge } from '../../shared/ui/Badge';
import { EmptyState } from '../../shared/ui/EmptyState';
import { ResizableSplitPane } from '../../shared/ui/ResizableSplitPane';
import { Toolbar } from '../../shared/ui/Toolbar';

export function MidiExplorerView() {
  const sidebarWidth = useSessionStore((s) => s.session.midi_sidebar_width);
  const updateLayout = useSessionStore((s) => s.updateLayout);

  const sidebar = (
    <section className="seroma-panel" aria-label="Biblioteca MIDI">
      <Toolbar
        title="Biblioteca MIDI"
        right={<Badge tone="midi">Versões agrupáveis</Badge>}
      />
      <EmptyState
        icon={<Music2 size={24} />}
        title="Arquivos e progressões MIDI"
        description="Navegue pelas suas pastas MIDI com agrupamento visual opcional de versões, sem mover ou alterar os originais."
      />
    </section>
  );

  const workspace = (
    <section className="seroma-panel seroma-panel-surface" aria-label="Piano Roll e pistas MIDI">
      <Toolbar
        title="Piano Roll"
        left={<Badge tone="midi">5 Instrumentos Internos</Badge>}
        right={
          <>
            <Badge>Quantize</Badge>
            <Badge>Transpose</Badge>
            <Badge>Undo/Redo</Badge>
          </>
        }
      />
      <EmptyState
        icon={<Piano size={28} />}
        title="MIDI Explorer pronto"
        description="Visualização e edição não destrutiva multipista com Piano, Baixo, Guitarra, Bateria e Synth, drag-and-drop para a DAW e versionamento automático."
        action={
          <Badge tone="neutral">
            <Layers size={12} /> Edição não destrutiva
          </Badge>
        }
      />
    </section>
  );

  return (
    <ResizableSplitPane
      direction="horizontal"
      size={sidebarWidth}
      minSize={180}
      maxSize={520}
      onSizeChange={(midi_sidebar_width) => updateLayout({ midi_sidebar_width })}
      first={sidebar}
      second={workspace}
    />
  );
}
