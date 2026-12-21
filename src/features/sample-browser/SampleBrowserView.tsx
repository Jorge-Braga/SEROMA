import React, { useCallback, useEffect, useMemo, useState } from 'react';
import {
  AudioLines,
  FolderPlus,
  FolderTree,
  GripVertical,
  Play,
  Repeat,
  Search,
  Square,
  Star,
  Tag,
} from 'lucide-react';
import { ipcClient } from '../../shared/ipc/client';
import {
  FolderNode,
  SampleItem,
  SampleTransportState,
  VirtualCategory,
  WaveformData,
} from '../../shared/ipc/types';
import { useSessionStore } from '../../shared/state/useSessionStore';
import { Badge } from '../../shared/ui/Badge';
import { EmptyState } from '../../shared/ui/EmptyState';
import { IconButton } from '../../shared/ui/IconButton';
import { ResizableSplitPane } from '../../shared/ui/ResizableSplitPane';
import { Toolbar } from '../../shared/ui/Toolbar';
import { WaveformCanvas } from './WaveformCanvas';

export function SampleBrowserView() {
  const sidebarWidth = useSessionStore((s) => s.session.sample_sidebar_width);
  const inspectorHeight = useSessionStore((s) => s.session.sample_inspector_height);
  const updateLayout = useSessionStore((s) => s.updateLayout);
  const showToast = useSessionStore((s) => s.showToast);

  const [folderInput, setFolderInput] = useState('');
  const [folders, setFolders] = useState<FolderNode[]>([]);
  const [categories, setCategories] = useState<VirtualCategory[]>([]);
  const [newCategoryName, setNewCategoryName] = useState('');

  const [search, setSearch] = useState('');
  const [selectedFolder, setSelectedFolder] = useState<string | null>(null);
  const [selectedCategoryId, setSelectedCategoryId] = useState<number | null>(null);
  const [favoritesOnly, setFavoritesOnly] = useState(false);
  const [genreFilter, setGenreFilter] = useState('');
  const [instrumentFilter, setInstrumentFilter] = useState('');

  const [samples, setSamples] = useState<SampleItem[]>([]);
  const [selectedIds, setSelectedIds] = useState<number[]>([]);
  const [transport, setTransport] = useState<SampleTransportState>({
    audition_active: false,
    selected_index: null,
    selected_path: null,
    loop_enabled: false,
  });

  const [miniPeaks, setMiniPeaks] = useState<Record<number, [number, number][]>>({});
  const [detailWave, setDetailWave] = useState<WaveformData | null>(null);
  const [bpmStretchEnabled, setBpmStretchEnabled] = useState(false);
  const [targetBpm, setTargetBpm] = useState(120);

  const selectedSample = useMemo(() => {
    if (transport.selected_index === null) return null;
    return samples[transport.selected_index] ?? null;
  }, [samples, transport.selected_index]);

  const refreshLibrary = useCallback(async () => {
    try {
      const [fNodes, cats, items] = await Promise.all([
        ipcClient.listSampleFolders(),
        ipcClient.listVirtualCategories(),
        ipcClient.querySamples({
          search: search || null,
          folder_prefix: selectedFolder,
          category_id: selectedCategoryId,
          favorites_only: favoritesOnly,
          genre: genreFilter || null,
          instrument: instrumentFilter || null,
          limit: 500,
        }),
      ]);
      setFolders(fNodes);
      setCategories(cats);
      setSamples(items);
    } catch {
      // Ambiente web-preview retorna lista vazia silenciosamente
    }
  }, [favoritesOnly, genreFilter, instrumentFilter, search, selectedCategoryId, selectedFolder]);

  useEffect(() => {
    void refreshLibrary();
  }, [refreshLibrary]);

  // Carrega waveform ampliada do sample selecionado
  useEffect(() => {
    if (!selectedSample) {
      setDetailWave(null);
      return;
    }
    let cancelled = false;
    void ipcClient
      .getSampleWaveform(
        selectedSample.id,
        selectedSample.path,
        selectedSample.fingerprint,
        512,
      )
      .then((wf) => {
        if (!cancelled) setDetailWave(wf);
      })
      .catch(() => {
        if (!cancelled) setDetailWave(null);
      });
    return () => {
      cancelled = true;
    };
  }, [selectedSample]);

  // Carrega miniaturas em lote para itens visiveis
  useEffect(() => {
    const visible = samples.slice(0, 40).filter((s) => !miniPeaks[s.id]);
    if (visible.length === 0) return;
    let cancelled = false;
    for (const item of visible) {
      void ipcClient
        .getSampleWaveform(item.id, item.path, item.fingerprint, 64)
        .then((wf) => {
          if (!cancelled) {
            setMiniPeaks((prev) => ({ ...prev, [item.id]: wf.peaks }));
          }
        })
        .catch(() => {});
    }
    return () => {
      cancelled = true;
    };
  }, [samples, miniPeaks]);

  const handlePlayItem = useCallback(
    async (index: number, item: SampleItem) => {
      try {
        const next =
          bpmStretchEnabled && item.bpm
            ? await ipcClient.playSampleBpm(index, item.path, item.bpm, targetBpm)
            : await ipcClient.playSample(index, item.path);
        setTransport(next);
      } catch (err) {
        showToast({ message: String(err), tone: 'error' });
      }
    },
    [bpmStretchEnabled, showToast, targetBpm],
  );

  // Navegacao por teclado DEC-01 (Modo A: setas cima/baixo e Espaco)
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const tag = (event.target as HTMLElement | null)?.tagName;
      if (tag === 'INPUT' || tag === 'SELECT' || tag === 'TEXTAREA') return;

      if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
        if (samples.length === 0) return;
        event.preventDefault();
        const delta = event.key === 'ArrowDown' ? 1 : -1;
        void ipcClient
          .navigateSamples(
            samples.map((s) => s.path),
            delta,
          )
          .then(setTransport)
          .catch(() => {});
      } else if (event.key === ' ') {
        event.preventDefault();
        void ipcClient.toggleSamplePlay().then(setTransport).catch(() => {});
      }
    };

    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [samples]);

  const handleScanFolder = async (event: React.FormEvent) => {
    event.preventDefault();
    const target = folderInput.trim();
    if (!target) return;
    try {
      const rep = await ipcClient.scanSampleFolder(target);
      showToast({
        message: `Indexados ${rep.inserted} novos samples (${rep.total_found} encontrados).`,
        tone: 'ok',
      });
      setFolderInput('');
      await refreshLibrary();
    } catch (err) {
      showToast({ message: String(err), tone: 'error' });
    }
  };

  const handleCreateCategory = async (event: React.FormEvent) => {
    event.preventDefault();
    if (!newCategoryName.trim()) return;
    try {
      await ipcClient.createVirtualCategory(newCategoryName.trim(), 'category', null);
      setNewCategoryName('');
      await refreshLibrary();
    } catch (err) {
      showToast({ message: String(err), tone: 'error' });
    }
  };

  const handleAssignBatch = async (categoryId: number) => {
    if (selectedIds.length === 0) return;
    try {
      await ipcClient.assignCategoriesBatch(selectedIds, [categoryId]);
      showToast({
        message: `${selectedIds.length} sample(s) classificado(s) sem alterar originais.`,
        tone: 'ok',
      });
      await refreshLibrary();
    } catch (err) {
      showToast({ message: String(err), tone: 'error' });
    }
  };

  const sidebar = (
    <section className="seroma-panel" aria-label="Navegação de pastas e categorias">
      <Toolbar title="Biblioteca" right={<Badge tone="neutral">{folders.length} pastas</Badge>} />

      <div className="seroma-sidebar-body">
        <form className="seroma-inline-form" onSubmit={handleScanFolder}>
          <input
            className="seroma-input"
            placeholder="Caminho da pasta de samples..."
            value={folderInput}
            onChange={(e) => setFolderInput(e.target.value)}
          />
          <IconButton type="submit" title="Indexar pasta">
            <FolderPlus size={14} />
          </IconButton>
        </form>

        <div className="seroma-section-label">Pastas físicas</div>
        <button
          type="button"
          className="seroma-nav-item"
          data-active={selectedFolder === null && selectedCategoryId === null && !favoritesOnly}
          onClick={() => {
            setSelectedFolder(null);
            setSelectedCategoryId(null);
            setFavoritesOnly(false);
          }}
        >
          <span>Todos os samples</span>
        </button>
        <button
          type="button"
          className="seroma-nav-item"
          data-active={favoritesOnly}
          onClick={() => setFavoritesOnly((v) => !v)}
        >
          <Star size={13} />
          <span>Favoritos</span>
        </button>

        {folders.map((f) => (
          <button
            key={f.path}
            type="button"
            className="seroma-nav-item"
            data-active={selectedFolder === f.path}
            title={f.path}
            onClick={() => setSelectedFolder(selectedFolder === f.path ? null : f.path)}
          >
            <FolderTree size={13} />
            <span className="seroma-truncate">{f.name}</span>
            <span className="mono seroma-muted">{f.sample_count}</span>
          </button>
        ))}

        <div className="seroma-section-label">Categorias virtuais</div>
        <form className="seroma-inline-form" onSubmit={handleCreateCategory}>
          <input
            className="seroma-input"
            placeholder="Nova categoria..."
            value={newCategoryName}
            onChange={(e) => setNewCategoryName(e.target.value)}
          />
          <IconButton type="submit" title="Criar categoria">
            <Tag size={14} />
          </IconButton>
        </form>
        {categories.map((cat) => (
          <div key={cat.id} className="seroma-cat-row">
            <button
              type="button"
              className="seroma-nav-item"
              data-active={selectedCategoryId === cat.id}
              onClick={() =>
                setSelectedCategoryId(selectedCategoryId === cat.id ? null : cat.id)
              }
            >
              <Tag size={12} />
              <span className="seroma-truncate">{cat.name}</span>
            </button>
            {selectedIds.length > 0 ? (
              <IconButton
                title="Aplicar aos selecionados"
                onClick={() => void handleAssignBatch(cat.id)}
                label={`+${selectedIds.length}`}
              />
            ) : null}
          </div>
        ))}
      </div>
    </section>
  );

  const listArea = (
    <section className="seroma-panel seroma-panel-surface" aria-label="Lista de samples">
      <Toolbar
        left={
          <div className="seroma-search-wrap">
            <Search size={13} />
            <input
              className="seroma-input"
              placeholder="Buscar sample, instrumento, tonalidade..."
              value={search}
              onChange={(e) => setSearch(e.target.value)}
            />
            <input
              className="seroma-input seroma-input-sm"
              placeholder="Gênero"
              value={genreFilter}
              onChange={(e) => setGenreFilter(e.target.value)}
            />
            <input
              className="seroma-input seroma-input-sm"
              placeholder="Instrumento"
              value={instrumentFilter}
              onChange={(e) => setInstrumentFilter(e.target.value)}
            />
          </div>
        }
        right={<Badge tone="accent">Modo A · Setas ↑/↓</Badge>}
      />

      {samples.length === 0 ? (
        <EmptyState
          icon={<AudioLines size={28} />}
          title="Sample Browser pronto"
          description="Adicione o caminho de uma pasta de samples à esquerda. Você pode explorar imediatamente sem exigir classificação prévia — seus arquivos originais nunca serão alterados."
        />
      ) : (
        <div className="seroma-list" role="listbox" aria-label="Lista de samples">
          {samples.map((item, idx) => {
            const isSelected = transport.selected_index === idx;
            const isChecked = selectedIds.includes(item.id);
            return (
              <div
                key={item.id}
                role="option"
                aria-selected={isSelected}
                className="seroma-sample-row"
                data-selected={isSelected}
                onClick={() => void handlePlayItem(idx, item)}
              >
                <input
                  type="checkbox"
                  checked={isChecked}
                  onClick={(e) => e.stopPropagation()}
                  onChange={(e) => {
                    setSelectedIds((prev) =>
                      e.target.checked
                        ? [...prev, item.id]
                        : prev.filter((id) => id !== item.id),
                    );
                  }}
                />
                <IconButton
                  title="Arrastar para a DAW"
                  onMouseDown={(e) => {
                    e.stopPropagation();
                    void ipcClient.dragSampleToDaw(item.path).catch((err) => {
                      showToast({ message: String(err), tone: 'error' });
                    });
                  }}
                >
                  <GripVertical size={13} />
                </IconButton>
                <span className="seroma-truncate seroma-sample-name">{item.file_name}</span>
                <div className="seroma-mini-wave">
                  <WaveformCanvas
                    peaks={miniPeaks[item.id] ?? []}
                    height={22}
                    active={isSelected && transport.audition_active}
                  />
                </div>
                <span className="mono seroma-meta-cell">
                  {item.bpm ? `${Math.round(item.bpm)} BPM` : '—'}
                </span>
                <span className="mono seroma-meta-cell">{item.musical_key ?? '—'}</span>
                <IconButton
                  active={item.is_favorite}
                  title="Favoritar"
                  onClick={(e) => {
                    e.stopPropagation();
                    void ipcClient
                      .toggleSampleFavorite(item.path)
                      .then(() => refreshLibrary());
                  }}
                >
                  <Star size={13} />
                </IconButton>
              </div>
            );
          })}
        </div>
      )}
    </section>
  );

  const inspectorArea = (
    <section className="seroma-panel" aria-label="Waveform ampliada e transporte">
      <Toolbar
        title={selectedSample ? selectedSample.file_name : 'Waveform & Transporte'}
        left={
          <>
            <IconButton
              active={transport.audition_active}
              onClick={() => void ipcClient.toggleSamplePlay().then(setTransport)}
              label={transport.audition_active ? 'Pausar' : 'Tocar'}
            >
              {transport.audition_active ? <Square size={13} /> : <Play size={13} />}
            </IconButton>
            <IconButton
              active={transport.loop_enabled}
              onClick={() =>
                void ipcClient.setSampleLoop(!transport.loop_enabled).then(setTransport)
              }
              label="Loop"
            >
              <Repeat size={13} />
            </IconButton>
          </>
        }
        right={
          <div className="seroma-toolbar-group">
            <IconButton
              active={bpmStretchEnabled}
              onClick={() => setBpmStretchEnabled((v) => !v)}
              label="Ajuste BPM"
            />
            <input
              type="number"
              className="seroma-input seroma-input-num mono"
              min={50}
              max={220}
              value={targetBpm}
              onChange={(e) => setTargetBpm(Number(e.target.value) || 120)}
              aria-label="BPM alvo"
            />
            <span className="mono seroma-muted">BPM</span>
          </div>
        }
      />

      <div className="seroma-wave-detail">
        {detailWave ? (
          <WaveformCanvas
            peaks={detailWave.peaks}
            height={Math.max(72, inspectorHeight - 52)}
            active={transport.audition_active}
            onSeek={(ratio) => void ipcClient.seekSample(ratio)}
          />
        ) : (
          <div className="seroma-wave-placeholder">
            Selecione um sample para visualizar a waveform ampliada e ajustar o andamento.
          </div>
        )}
      </div>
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
