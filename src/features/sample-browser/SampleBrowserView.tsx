import React, { useCallback, useEffect, useMemo, useState } from 'react';
import {
  AudioLines,
  ChevronDown,
  ChevronRight,
  Folder,
  FolderPlus,
  GripVertical,
  Play,
  Repeat,
  Search,
  Square,
  Star,
  Trash2,
} from 'lucide-react';
import { ipcClient } from '../../shared/ipc/client';
import {
  SampleItem,
  SampleTransportState,
  VirtualCategory,
  WaveformData,
} from '../../shared/ipc/types';
import { useSessionStore } from '../../shared/state/useSessionStore';
import { Badge } from '../../shared/ui/Badge';
import { EmptyState } from '../../shared/ui/EmptyState';
import { FileSystemTree } from '../../shared/ui/FileSystemTree';
import { IconButton } from '../../shared/ui/IconButton';
import { ResizableSplitPane } from '../../shared/ui/ResizableSplitPane';
import { Toolbar } from '../../shared/ui/Toolbar';
import { WaveformCanvas } from './WaveformCanvas';

export function SampleBrowserView() {
  const sidebarWidth = useSessionStore((s) => s.session.sample_sidebar_width);
  const inspectorHeight = useSessionStore((s) => s.session.sample_inspector_height);
  const updateLayout = useSessionStore((s) => s.updateLayout);
  const showToast = useSessionStore((s) => s.showToast);

  const [pinnedRoots, setPinnedRoots] = useState<string[]>([]);
  const [categories, setCategories] = useState<VirtualCategory[]>([]);
  const [expandedCats, setExpandedCats] = useState<Record<number, boolean>>({});
  const [newCategoryName, setNewCategoryName] = useState('');
  const [newCategoryParentId, setNewCategoryParentId] = useState<number | null>(null);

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
      const [roots, cats, items] = await Promise.all([
        ipcClient.listSampleRoots(),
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
      setPinnedRoots(roots);
      setCategories(cats);
      setExpandedCats((prev) => {
        if (Object.keys(prev).length > 0) return prev;
        const initial: Record<number, boolean> = {};
        for (const c of cats) {
          if (c.name === 'Drums' || c.name === 'Cordas') initial[c.id] = true;
        }
        return initial;
      });
      setSamples(items);
    } catch {
      // Ambiente web-preview retorna lista vazia silenciosamente
    }
  }, [favoritesOnly, genreFilter, instrumentFilter, search, selectedCategoryId, selectedFolder]);

  useEffect(() => {
    void refreshLibrary();
  }, [refreshLibrary]);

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

  const handleSelectTreeFolder = async (folderPath: string) => {
    setSelectedFolder(folderPath);
    setSelectedCategoryId(null);
    setFavoritesOnly(false);
    try {
      await ipcClient.browseSampleFolder(folderPath);
      await refreshLibrary();
    } catch (err) {
      showToast({ message: String(err), tone: 'error' });
    }
  };

  const handleRecursiveIndex = async (folderPath: string) => {
    try {
      const rep = await ipcClient.scanSampleFolder(folderPath);
      showToast({
        message: `Subpastas indexadas: ${rep.inserted} novos (${rep.total_found} samples).`,
        tone: 'ok',
      });
      await refreshLibrary();
    } catch (err) {
      showToast({ message: String(err), tone: 'error' });
    }
  };

  const handleCreateCategory = async (event: React.FormEvent) => {
    event.preventDefault();
    if (!newCategoryName.trim()) return;
    try {
      await ipcClient.createVirtualCategory(
        newCategoryName.trim(),
        'instrument',
        newCategoryParentId,
      );
      setNewCategoryName('');
      if (newCategoryParentId !== null) {
        setExpandedCats((prev) => ({ ...prev, [newCategoryParentId]: true }));
      }
      setNewCategoryParentId(null);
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
    <section className="seroma-panel" aria-label="Navegação por raízes, pastas e categorias">
      <Toolbar
        title="Navegador"
        right={
          <IconButton
            active={favoritesOnly}
            title="Filtrar favoritos"
            onClick={() => setFavoritesOnly((v) => !v)}
          >
            <Star size={13} />
          </IconButton>
        }
      />

      <div className="seroma-sidebar-body">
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
          <span>Toda a biblioteca indexada</span>
        </button>

        <div className="seroma-section-label">Coleções & Instrumentos</div>
        <button
          type="button"
          className="seroma-nav-item"
          data-active={favoritesOnly}
          onClick={() => setFavoritesOnly((v) => !v)}
        >
          <Star size={13} />
          <span>Favoritos</span>
        </button>

        {categories
          .filter((c) => c.parent_id === null)
          .map((cat) => {
            const subcats = categories.filter((sub) => sub.parent_id === cat.id);
            const isOpen = !!expandedCats[cat.id];
            return (
              <div key={cat.id}>
                <div className="seroma-cat-row">
                  {subcats.length > 0 ? (
                    <button
                      type="button"
                      className="seroma-tree-chevron"
                      aria-label={isOpen ? `Recolher ${cat.name}` : `Expandir ${cat.name}`}
                      onClick={() =>
                        setExpandedCats((prev) => ({ ...prev, [cat.id]: !isOpen }))
                      }
                    >
                      {isOpen ? <ChevronDown size={12} /> : <ChevronRight size={12} />}
                    </button>
                  ) : (
                    <span className="seroma-tree-spacer" />
                  )}
                  <button
                    type="button"
                    className="seroma-nav-item"
                    data-active={selectedCategoryId === cat.id}
                    onClick={() => {
                      setSelectedFolder(null);
                      setSelectedCategoryId(selectedCategoryId === cat.id ? null : cat.id);
                    }}
                  >
                    <Folder size={13} />
                    <span className="seroma-truncate">{cat.name}</span>
                  </button>
                  {selectedIds.length > 0 ? (
                    <IconButton
                      title={`Adicionar ${selectedIds.length} sample(s) em ${cat.name}`}
                      onClick={() => void handleAssignBatch(cat.id)}
                      label={`+${selectedIds.length}`}
                    />
                  ) : (
                    <div className="seroma-tree-actions">
                      <button
                        type="button"
                        className="seroma-tree-action-btn"
                        title={`Criar subpasta em ${cat.name}`}
                        onClick={() => setNewCategoryParentId(cat.id)}
                      >
                        <FolderPlus size={11} />
                      </button>
                      <button
                        type="button"
                        className="seroma-tree-action-btn"
                        title={`Remover pasta ${cat.name}`}
                        onClick={() =>
                          void ipcClient
                            .deleteVirtualCategory(cat.id)
                            .then(() => refreshLibrary())
                        }
                      >
                        <Trash2 size={11} />
                      </button>
                    </div>
                  )}
                </div>

                {isOpen && subcats.length > 0 ? (
                  <div className="seroma-midi-sublist">
                    {subcats.map((sub) => (
                      <div key={sub.id} className="seroma-cat-row">
                        <button
                          type="button"
                          className="seroma-nav-item"
                          data-active={selectedCategoryId === sub.id}
                          onClick={() => {
                            setSelectedFolder(null);
                            setSelectedCategoryId(
                              selectedCategoryId === sub.id ? null : sub.id,
                            );
                          }}
                        >
                          <Folder size={12} />
                          <span className="seroma-truncate">{sub.name}</span>
                        </button>
                        {selectedIds.length > 0 ? (
                          <IconButton
                            title={`Adicionar ${selectedIds.length} sample(s) em ${sub.name}`}
                            onClick={() => void handleAssignBatch(sub.id)}
                            label={`+${selectedIds.length}`}
                          />
                        ) : (
                          <div className="seroma-tree-actions">
                            <button
                              type="button"
                              className="seroma-tree-action-btn"
                              title={`Remover subpasta ${sub.name}`}
                              onClick={() =>
                                void ipcClient
                                  .deleteVirtualCategory(sub.id)
                                  .then(() => refreshLibrary())
                              }
                            >
                              <Trash2 size={11} />
                            </button>
                          </div>
                        )}
                      </div>
                    ))}
                  </div>
                ) : null}
              </div>
            );
          })}

        <form className="seroma-inline-form" onSubmit={handleCreateCategory}>
          <input
            className="seroma-input"
            placeholder={
              newCategoryParentId
                ? `Subpasta em ${categories.find((c) => c.id === newCategoryParentId)?.name ?? ''}...`
                : 'Nova pasta musical...'
            }
            value={newCategoryName}
            onChange={(e) => setNewCategoryName(e.target.value)}
          />
          <IconButton type="submit" title="Criar pasta virtual">
            <FolderPlus size={14} />
          </IconButton>
        </form>

        <FileSystemTree
          pinnedRoots={pinnedRoots}
          selectedPath={selectedFolder}
          onSelectFolder={(path) => void handleSelectTreeFolder(path)}
          onPinRoot={(path) =>
            void ipcClient.pinSampleRoot(path).then(() => refreshLibrary())
          }
          onUnpinRoot={(path) =>
            void ipcClient.unpinSampleRoot(path).then(() => refreshLibrary())
          }
          onRecursiveIndex={(path) => void handleRecursiveIndex(path)}
        />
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
          description="Navegue pelas unidades do computador à esquerda a partir da raiz. Clique em qualquer pasta para ouvir seus samples imediatamente — sem alterar nenhum arquivo original."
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
