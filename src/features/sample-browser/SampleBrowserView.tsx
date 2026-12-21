import { AudioLines, FolderTree, SlidersHorizontal } from 'lucide-react';
import { useSessionStore } from '../../shared/state/useSessionStore';
import { Badge } from '../../shared/ui/Badge';
import { EmptyState } from '../../shared/ui/EmptyState';
import { ResizableSplitPane } from '../../shared/ui/ResizableSplitPane';
import { Toolbar } from '../../shared/ui/Toolbar';

export function SampleBrowserView() {
  const sidebarWidth = useSessionStore((s) => s.session.sample_sidebar_width);
  const inspectorHeight = useSessionStore((s) => s.session.sample_inspector_height);
  const updateLayout = useSessionStore((s) => s.updateLayout);

  const sidebar = (
    <section className="seroma-panel" aria-label="Navegação de pastas e filtros">
      <Toolbar
        title="Biblioteca"
        right={<Badge tone="neutral">Pastas & Categorias</Badge>}
      />
      <EmptyState
        icon={<FolderTree size={24} />}
        title="Pastas físicas e categorias"
        description="Adicione suas pastas de samples na Etapa 2. A estrutura física original será sempre preservada."
      />
    </section>
  );

  const listArea = (
    <section className="seroma-panel seroma-panel-surface" aria-label="Lista de samples">
      <Toolbar
        title="Samples"
        right={<Badge tone="accent">Modo A · Setas ↑/↓</Badge>}
      />
      <EmptyState
        icon={<AudioLines size={28} />}
        title="Sample Browser pronto"
        description="Lista virtualizada com miniaturas de waveform, busca instantânea, filtros musicais e drag-and-drop para Ableton Live e FL Studio."
      />
    </section>
  );

  const inspectorArea = (
    <section className="seroma-panel" aria-label="Waveform ampliada e transporte">
      <Toolbar
        title="Waveform & Transporte"
        right={<Badge mono>BPM · Time-Stretch</Badge>}
      />
      <EmptyState
        icon={<SlidersHorizontal size={22} />}
        title="Visualização ampliada"
        description="A waveform detalhada do sample selecionado e o ajuste manual de BPM preservando tonalidade serão exibidos aqui."
      />
    </section>
  );

  const rightContent = (
    <ResizableSplitPane
      direction="vertical"
      invert
      size={inspectorHeight}
      minSize={120}
      maxSize={420}
      onSizeChange={(sample_inspector_height) => updateLayout({ sample_inspector_height })}
      first={listArea}
      second={inspectorArea}
    />
  );

  return (
    <ResizableSplitPane
      direction="horizontal"
      size={sidebarWidth}
      minSize={180}
      maxSize={520}
      onSizeChange={(sample_sidebar_width) => updateLayout({ sample_sidebar_width })}
      first={sidebar}
      second={rightContent}
    />
  );
}
