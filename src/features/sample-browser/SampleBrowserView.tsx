import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  AudioLines,
  Check,
  ChevronsUpDown,
  ChevronDown,
  ChevronRight,
  Copy,
  ExternalLink,
  Folder,
  FolderPlus,
  GripVertical,
  Heart,
  MoreVertical,
  Music,
  Pencil,
  Play,
  Plus,
  Repeat,
  Search,
  Square,
  Trash2,
  X,
} from 'lucide-react';
import { ipcClient } from '../../shared/ipc/client';
import { useI18n } from '../../shared/i18n/useI18n';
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

type SortField = 'name' | 'time' | 'key' | 'bpm';
type SortDir = 'asc' | 'desc';

const QUICK_GENRE_SUGGESTIONS = [
  'House',
  'Funk',
  'Jazz',
  'Soul',
  'Hip-Hop',
  'MPB',
  'Trap',
  'Techno',
  'Disco',
  'Rock',
];

const KEY_GRID_OPTIONS = [
  'C', 'C#', 'D', 'D#', 'E', 'F',
  'F#', 'G', 'G#', 'A', 'A#', 'B',
  'Cm', 'C#m', 'Dm', 'D#m', 'Em', 'Fm',
  'F#m', 'Gm', 'G#m', 'Am', 'A#m', 'Bm',
];

function formatDuration(ms: number): string {
  if (!ms || ms <= 0) return '0:00';
  const totalSec = Math.round(ms / 1000);
  const mins = Math.floor(totalSec / 60);
  const secs = totalSec % 60;
  return `${mins}:${secs.toString().padStart(2, '0')}`;
}

function formatKeyLabel(raw: string | null): string {
  if (!raw) return '—';
  if (raw.endsWith('m') && !raw.endsWith('min')) {
    return `${raw.slice(0, -1)} min`;
  }
  return raw;
}

function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return '—';
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function formatSampleRate(sr: number): string {
  if (!sr || sr <= 0) return '—';
  return `${(sr / 1000).toFixed(1)} kHz`;
}

export function SampleBrowserView() {
  const { t } = useI18n();
  const sidebarWidth = useSessionStore((s) => s.session.sample_sidebar_width);
  const inspectorHeight = useSessionStore((s) => s.session.sample_inspector_height);
  const updateLayout = useSessionStore((s) => s.updateLayout);
  const showToast = useSessionStore((s) => s.showToast);

  const [pinnedRoots, setPinnedRoots] = useState<string[]>([]);
  const [quickPathInput, setQuickPathInput] = useState('');
  const [indexingFolder, setIndexingFolder] = useState(false);
  const [categories, setCategories] = useState<VirtualCategory[]>([]);
  const [expandedCats, setExpandedCats] = useState<Record<number, boolean>>({});
  const [newCategoryName, setNewCategoryName] = useState('');
  const [newCategoryParentId, setNewCategoryParentId] = useState<number | null>(null);
  const [newCategoryAsGenre, setNewCategoryAsGenre] = useState(false);
  const [renamingCatId, setRenamingCatId] = useState<number | null>(null);
  const [renameCatValue, setRenameCatValue] = useState('');
  const newCategoryInputRef = useRef<HTMLInputElement | null>(null);

  const [search, setSearch] = useState('');
  const [selectedFolder, setSelectedFolder] = useState<string | null>(null);
  const [selectedCategoryId, setSelectedCategoryId] = useState<number | null>(null);
  const [favoritesOnly, setFavoritesOnly] = useState(false);
  const [genreFilter, setGenreFilter] = useState('');
  const [instrumentFilter, setInstrumentFilter] = useState('');
  const [sampleTypeFilter, setSampleTypeFilter] = useState<'' | 'Loop' | 'One-Shot'>('');
  const [bpmMin, setBpmMin] = useState('');
  const [bpmMax, setBpmMax] = useState('');
  const [keyFilter, setKeyFilter] = useState('');
  const [quickFiltersOpen, setQuickFiltersOpen] = useState(true);
  const [favoritesSectionOpen, setFavoritesSectionOpen] = useState(true);

  const [sortField, setSortField] = useState<SortField>('name');
  const [sortDir, setSortDir] = useState<SortDir>('asc');

  const [samples, setSamples] = useState<SampleItem[]>([]);
  const [selectedIds, setSelectedIds] = useState<number[]>([]);
  const [copiedPaths, setCopiedPaths] = useState<string[]>([]);
  const [openAddMenuFor, setOpenAddMenuFor] = useState<number | null>(null);
  const [openMoreMenuFor, setOpenMoreMenuFor] = useState<number | null>(null);
  const rowRefs = useRef<Record<number, HTMLDivElement | null>>({});

  const startRowDragListener = useCallback(
    (event: React.MouseEvent, filePath: string) => {
      if (event.button !== 0) return;
      const target = event.target as HTMLElement | null;
      if (target && target.closest('input, button')) return;

      const startX = event.clientX;
      const startY = event.clientY;
      let triggered = false;

      const onMove = (moveEvent: MouseEvent) => {
        if (triggered) return;
        const dx = moveEvent.clientX - startX;
        const dy = moveEvent.clientY - startY;
        if (Math.hypot(dx, dy) >= 6) {
          triggered = true;
          cleanup();
          void ipcClient.dragSampleToDaw(filePath).catch((err) => {
            showToast({ message: String(err), tone: 'error' });
          });
        }
      };

      const cleanup = () => {
        window.removeEventListener('mousemove', onMove);
        window.removeEventListener('mouseup', cleanup);
      };

      window.addEventListener('mousemove', onMove);
      window.addEventListener('mouseup', cleanup);
    },
    [showToast],
  );

  const [transport, setTransport] = useState<SampleTransportState>({
    audition_active: false,
    selected_index: null,
    selected_path: null,
    loop_enabled: false,
  });

  const [miniPeaks, setMiniPeaks] = useState<Record<number, [number, number][]>>({});
  const miniPeaksRef = useRef<Record<number, [number, number][]>>({});
  const waveQueueRef = useRef<SampleItem[]>([]);
  const wavePendingIdsRef = useRef<Set<number>>(new Set());
  const waveActiveCountRef = useRef(0);
  const listContainerRef = useRef<HTMLDivElement | null>(null);
  const sampleMapRef = useRef<Map<number, SampleItem>>(new Map());
  const [detailWave, setDetailWave] = useState<WaveformData | null>(null);
  const [bpmStretchEnabled, setBpmStretchEnabled] = useState(false);
  const [targetBpm, setTargetBpm] = useState(120);

  const [editingMeta, setEditingMeta] = useState(false);
  const [metaDraft, setMetaDraft] = useState({
    bpm: '',
    musical_key: '',
    genre: '',
    instrument: '',
    sample_type: '',
  });

  const sortedSamples = useMemo(() => {
    const copy = [...samples];
    const mult = sortDir === 'asc' ? 1 : -1;
    copy.sort((a, b) => {
      switch (sortField) {
        case 'time':
          return (a.duration_ms - b.duration_ms) * mult;
        case 'bpm':
          return ((a.bpm ?? -1) - (b.bpm ?? -1)) * mult;
        case 'key':
          return (a.musical_key ?? 'zzz').localeCompare(b.musical_key ?? 'zzz') * mult;
        case 'name':
        default:
          return a.file_name.localeCompare(b.file_name) * mult;
      }
    });
    return copy;
  }, [samples, sortDir, sortField]);

  const toggleSort = (field: SortField) => {
    if (sortField === field) {
      setSortDir((d) => (d === 'asc' ? 'desc' : 'asc'));
    } else {
      setSortField(field);
      setSortDir('asc');
    }
  };

  const selectedSample = useMemo(() => {
    if (transport.selected_index === null) return null;
    return sortedSamples[transport.selected_index] ?? null;
  }, [sortedSamples, transport.selected_index]);

  const refreshLibrary = useCallback(async () => {
    try {
      const parsedMin = bpmMin.trim() ? Number(bpmMin) : null;
      const parsedMax = bpmMax.trim() ? Number(bpmMax) : null;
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
          sample_type: sampleTypeFilter || null,
          musical_key: keyFilter || null,
          bpm_min: parsedMin !== null && !Number.isNaN(parsedMin) ? parsedMin : null,
          bpm_max: parsedMax !== null && !Number.isNaN(parsedMax) ? parsedMax : null,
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
  }, [
    bpmMax,
    bpmMin,
    favoritesOnly,
    genreFilter,
    instrumentFilter,
    keyFilter,
    sampleTypeFilter,
    search,
    selectedCategoryId,
    selectedFolder,
  ]);

  useEffect(() => {
    void refreshLibrary();
  }, [refreshLibrary]);

  // Fecha menus popovers ao clicar fora
  useEffect(() => {
    const closeMenus = () => {
      setOpenAddMenuFor(null);
      setOpenMoreMenuFor(null);
    };
    window.addEventListener('click', closeMenus);
    return () => window.removeEventListener('click', closeMenus);
  }, []);

  useEffect(() => {
    if (!selectedSample) {
      setDetailWave(null);
      setEditingMeta(false);
      return;
    }
    setEditingMeta(false);
    setMetaDraft({
      bpm: selectedSample.bpm ? String(selectedSample.bpm) : '',
      musical_key: selectedSample.musical_key ?? '',
      genre: selectedSample.genre ?? '',
      instrument: selectedSample.instrument ?? '',
      sample_type: selectedSample.sample_type ?? '',
    });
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

  // Fila controlada de mini-waveforms (nunca se autocancela quando miniPeaks atualiza)
  const pumpWaveQueue = useCallback(() => {
    const MAX_CONCURRENT = 4;
    while (waveActiveCountRef.current < MAX_CONCURRENT && waveQueueRef.current.length > 0) {
      const next = waveQueueRef.current.shift();
      if (!next) break;
      if (miniPeaksRef.current[next.id]) {
        wavePendingIdsRef.current.delete(next.id);
        continue;
      }
      waveActiveCountRef.current += 1;
      void ipcClient
        .getSampleWaveform(next.id, next.path, next.fingerprint, 64)
        .then((wf) => {
          miniPeaksRef.current[next.id] = wf.peaks;
          setMiniPeaks((prev) => ({ ...prev, [next.id]: wf.peaks }));
        })
        .catch(() => {})
        .finally(() => {
          wavePendingIdsRef.current.delete(next.id);
          waveActiveCountRef.current = Math.max(0, waveActiveCountRef.current - 1);
          pumpWaveQueue();
        });
    }
  }, []);

  const enqueueWaveform = useCallback(
    (item: SampleItem) => {
      if (miniPeaksRef.current[item.id] || wavePendingIdsRef.current.has(item.id)) {
        return;
      }
      wavePendingIdsRef.current.add(item.id);
      waveQueueRef.current.push(item);
      pumpWaveQueue();
    },
    [pumpWaveQueue],
  );

  // Carrega sob demanda todas as mini-waveforms visiveis ao abrir ou rolar a lista
  useEffect(() => {
    const map = new Map<number, SampleItem>();
    for (const s of sortedSamples) {
      map.set(s.id, s);
    }
    sampleMapRef.current = map;

    // Pre-carrega imediatamente as primeiras 20 linhas visiveis
    for (const item of sortedSamples.slice(0, 20)) {
      enqueueWaveform(item);
    }

    if (typeof IntersectionObserver === 'undefined') {
      for (const item of sortedSamples) {
        enqueueWaveform(item);
      }
      return;
    }

    const observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (!entry.isIntersecting) continue;
          const idAttr = (entry.target as HTMLElement).dataset.sampleId;
          if (!idAttr) continue;
          const item = sampleMapRef.current.get(Number(idAttr));
          if (item) enqueueWaveform(item);
        }
      },
      {
        root: listContainerRef.current,
        rootMargin: '260px 0px',
        threshold: 0.01,
      },
    );

    for (const item of sortedSamples) {
      const el = rowRefs.current[item.id];
      if (el) observer.observe(el);
    }

    return () => observer.disconnect();
  }, [enqueueWaveform, sortedSamples]);

  const handleCopyPaths = useCallback(
    (paths: string[], label?: string) => {
      if (paths.length === 0) return;
      setCopiedPaths(paths);
      const summary =
        paths.length === 1 && label ? label : `${paths.length} sample(s)`;
      showToast({
        message: `Copiado: ${summary} — clique no scroll (botão do meio) em qualquer pasta/HD para colar.`,
        tone: 'ok',
      });
    },
    [showToast],
  );

  const handlePasteIntoFolder = useCallback(
    async (destFolder: string) => {
      if (copiedPaths.length === 0) return;
      try {
        const copied = await ipcClient.copyFilesToFolder(copiedPaths, destFolder);
        showToast({
          message: `${copied.length} arquivo(s) copiado(s) para ${destFolder} (originais preservados).`,
          tone: 'ok',
        });
        if (selectedFolder === destFolder) {
          await ipcClient.browseSampleFolder(destFolder);
          await refreshLibrary();
        }
      } catch (err) {
        showToast({ message: String(err), tone: 'error' });
      }
    },
    [copiedPaths, refreshLibrary, selectedFolder, showToast],
  );

  const handlePlayItem = useCallback(
    async (index: number, item: SampleItem) => {
      // Atualiza selecao imediatamente na UI (0ms) antes do IPC de audio
      setTransport((prev) => ({
        ...prev,
        audition_active: true,
        selected_index: index,
        selected_path: item.path,
      }));
      try {
        const next =
          bpmStretchEnabled && item.bpm
            ? await ipcClient.playSampleBpm(index, item.path, item.bpm, targetBpm)
            : await ipcClient.playSample(index, item.path);
        setTransport((prev) =>
          prev.selected_path === item.path ? next : prev,
        );
      } catch (err) {
        showToast({ message: String(err), tone: 'error' });
      }
    },
    [bpmStretchEnabled, showToast, targetBpm],
  );

  // Navegacao por teclado DEC-01 (Modo A): 1 toque = 1 movimento imediato (0ms na UI)
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null;
      const tag = target?.tagName;
      if (tag === 'INPUT' || tag === 'SELECT' || tag === 'TEXTAREA') return;

      if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
        if (sortedSamples.length === 0) return;
        event.preventDefault();
        event.stopPropagation();

        const delta = event.key === 'ArrowDown' ? 1 : -1;
        const cur = transport.selected_index ?? (delta > 0 ? -1 : sortedSamples.length);
        const nextIdx = Math.max(0, Math.min(sortedSamples.length - 1, cur + delta));
        const nextItem = sortedSamples[nextIdx];
        if (!nextItem) return;

        // Rola imediatamente para manter o item visivel
        rowRefs.current[nextItem.id]?.scrollIntoView({ block: 'nearest' });

        if (transport.audition_active) {
          void handlePlayItem(nextIdx, nextItem);
        } else {
          // Modo A pausado -> navegacao silenciosa instantanea
          setTransport((prev) => ({
            ...prev,
            selected_index: nextIdx,
            selected_path: nextItem.path,
          }));
        }
      } else if (event.key === ' ') {
        event.preventDefault();
        if (transport.audition_active) {
          setTransport((prev) => ({ ...prev, audition_active: false }));
          void ipcClient.stopSample().catch(() => {});
        } else {
          const idx = transport.selected_index ?? 0;
          const item = sortedSamples[idx];
          if (item) {
            void handlePlayItem(idx, item);
          }
        }
      } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'c') {
        if (selectedIds.length > 0) {
          const paths = sortedSamples
            .filter((s) => selectedIds.includes(s.id))
            .map((s) => s.path);
          if (paths.length > 0) {
            event.preventDefault();
            handleCopyPaths(paths);
          }
        } else if (selectedSample) {
          event.preventDefault();
          handleCopyPaths([selectedSample.path], selectedSample.file_name);
        }
      }
    };

    window.addEventListener('keydown', onKeyDown, { capture: true });
    return () => window.removeEventListener('keydown', onKeyDown, { capture: true });
  }, [
    handleCopyPaths,
    handlePlayItem,
    selectedIds,
    selectedSample,
    sortedSamples,
    transport.audition_active,
    transport.selected_index,
  ]);

  const handleSelectTreeFolder = async (folderPath: string) => {
    setSelectedFolder(folderPath);
    setSelectedCategoryId(null);
    setFavoritesOnly(false);
    setTransport((prev) => ({ ...prev, selected_index: null, selected_path: null }));
    try {
      await ipcClient.browseSampleFolder(folderPath);
      await refreshLibrary();
    } catch (err) {
      showToast({ message: String(err), tone: 'error' });
    }
  };

  const handleRecursiveIndex = async (folderPath: string) => {
    setIndexingFolder(true);
    showToast({
      message: `Indexando subpastas de ${folderPath} em segundo plano...`,
      tone: 'info',
    });
    try {
      const rep = await ipcClient.scanSampleFolder(folderPath);
      showToast({
        message: `Indexação concluída: ${rep.inserted} novos (${rep.total_found} samples no total).`,
        tone: 'ok',
      });
      await refreshLibrary();
    } catch (err) {
      showToast({ message: String(err), tone: 'error' });
    } finally {
      setIndexingFolder(false);
    }
  };

  const handleQuickJumpPath = async (event: React.FormEvent) => {
    event.preventDefault();
    const clean = quickPathInput.trim().replace(/^["']+|["']+$/g, '');
    if (!clean) return;
    try {
      await ipcClient.pinSampleRoot(clean);
      setQuickPathInput('');
      await handleSelectTreeFolder(clean);
      showToast({
        message: `Raiz fixada: ${clean}. Clique no brilho (✦) se quiser indexar todas as subpastas.`,
        tone: 'ok',
      });
    } catch (err) {
      showToast({ message: String(err), tone: 'error' });
    }
  };

  const handleCreateCategory = async (event: React.FormEvent) => {
    event.preventDefault();
    if (!newCategoryName.trim()) return;
    try {
      if (newCategoryAsGenre && newCategoryParentId === null) {
        const created = await ipcClient.createGenrePack(newCategoryName.trim());
        setExpandedCats((prev) => ({ ...prev, [created.id]: true }));
        showToast({
          message: `Gênero "${created.name}" criado com subpastas musicais (sem cópias físicas).`,
          tone: 'ok',
        });
      } else {
        // Quando criada dentro de um elemento (ex.: Kick -> House/Funk/Jazz), salva como kind='genre'
        const kind = newCategoryParentId !== null ? 'genre' : 'category';
        await ipcClient.createVirtualCategory(
          newCategoryName.trim(),
          kind,
          newCategoryParentId,
        );
        if (newCategoryParentId !== null) {
          setExpandedCats((prev) => ({ ...prev, [newCategoryParentId]: true }));
        }
      }
      setNewCategoryName('');
      setNewCategoryParentId(null);
      setNewCategoryAsGenre(false);
      await refreshLibrary();
    } catch (err) {
      showToast({ message: String(err), tone: 'error' });
    }
  };

  const handleQuickAddSubgenre = async (parentId: number, genreName: string) => {
    const exists = categories.some(
      (c) => c.parent_id === parentId && c.name.toLowerCase() === genreName.toLowerCase(),
    );
    if (exists) {
      setExpandedCats((prev) => ({ ...prev, [parentId]: true }));
      return;
    }
    try {
      await ipcClient.createVirtualCategory(genreName, 'genre', parentId);
      setExpandedCats((prev) => ({ ...prev, [parentId]: true }));
      await refreshLibrary();
    } catch (err) {
      showToast({ message: String(err), tone: 'error' });
    }
  };

  const handleCommitRenameCategory = async (event: React.FormEvent) => {
    event.preventDefault();
    if (renamingCatId === null || !renameCatValue.trim()) {
      setRenamingCatId(null);
      return;
    }
    try {
      await ipcClient.renameVirtualCategory(renamingCatId, renameCatValue.trim());
      setRenamingCatId(null);
      setRenameCatValue('');
      await refreshLibrary();
    } catch (err) {
      showToast({ message: String(err), tone: 'error' });
    }
  };

  const handleToggleSampleCategory = async (
    sample: SampleItem,
    categoryId: number,
    catName: string,
  ) => {
    const alreadyIn = sample.category_ids.includes(categoryId);
    try {
      if (alreadyIn) {
        await ipcClient.unassignCategory(sample.id, categoryId);
        showToast({
          message: `Removido de "${catName}" (arquivo original preservado).`,
          tone: 'info',
        });
      } else {
        await ipcClient.assignCategoriesBatch([sample.id], [categoryId]);
        showToast({
          message: `Vinculado em "${catName}" (sem cópia física).`,
          tone: 'ok',
        });
      }
      await refreshLibrary();
    } catch (err) {
      showToast({ message: String(err), tone: 'error' });
    }
  };

  const handleAssignBatchToCategory = async (
    sampleIds: number[],
    categoryId: number,
    catName: string,
  ) => {
    if (sampleIds.length === 0) return;
    try {
      await ipcClient.assignCategoriesBatch(sampleIds, [categoryId]);
      showToast({
        message: `${sampleIds.length} sample(s) vinculado(s) em "${catName}" sem cópia física.`,
        tone: 'ok',
      });
      await refreshLibrary();
    } catch (err) {
      showToast({ message: String(err), tone: 'error' });
    }
  };

  const renderCategoryTree = (parentId: number | null, depth: number): React.ReactNode => {
    const nodes = categories.filter((c) => c.parent_id === parentId);
    if (nodes.length === 0) return null;

    return nodes.map((cat) => {
      const hasChildren = categories.some((sub) => sub.parent_id === cat.id);
      const isOpen = !!expandedCats[cat.id];
      return (
        <div key={cat.id}>
          <div
            className="seroma-cat-row"
            style={{ paddingLeft: `${depth * 12}px` }}
          >
            {hasChildren ? (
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

            {renamingCatId === cat.id ? (
              <form className="seroma-inline-form" onSubmit={handleCommitRenameCategory}>
                <input
                  className="seroma-input"
                  autoFocus
                  value={renameCatValue}
                  onChange={(e) => setRenameCatValue(e.target.value)}
                  onBlur={() => setRenamingCatId(null)}
                />
              </form>
            ) : (
              <button
                type="button"
                className="seroma-nav-item"
                data-active={selectedCategoryId === cat.id}
                onClick={() => {
                  setSelectedFolder(null);
                  setSelectedCategoryId(selectedCategoryId === cat.id ? null : cat.id);
                }}
              >
                {cat.kind === 'genre' ? <Music size={12} /> : <Folder size={12} />}
                <span className="seroma-truncate">{cat.name}</span>
              </button>
            )}

            {selectedIds.length > 0 ? (
              <IconButton
                title={`Vincular ${selectedIds.length} sample(s) em ${cat.name}`}
                onClick={() =>
                  void handleAssignBatchToCategory(selectedIds, cat.id, cat.name)
                }
                label={`+${selectedIds.length}`}
              />
            ) : (
              <div className="seroma-tree-actions">
                <button
                  type="button"
                  className="seroma-tree-action-btn"
                  title={`${t.addSubgenre} ${cat.name}`}
                  onClick={() => {
                    setNewCategoryAsGenre(false);
                    setNewCategoryParentId(cat.id);
                    setExpandedCats((prev) => ({ ...prev, [cat.id]: true }));
                    setTimeout(() => newCategoryInputRef.current?.focus(), 0);
                  }}
                >
                  <FolderPlus size={11} />
                </button>
                <button
                  type="button"
                  className="seroma-tree-action-btn"
                  title={`${t.rename} ${cat.name}`}
                  onClick={() => {
                    setRenamingCatId(cat.id);
                    setRenameCatValue(cat.name);
                  }}
                >
                  <Pencil size={11} />
                </button>
                <button
                  type="button"
                  className="seroma-tree-action-btn"
                  title={`${t.remove} ${cat.name}`}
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

          {isOpen && hasChildren ? renderCategoryTree(cat.id, depth + 1) : null}
        </div>
      );
    });
  };

  // Lista achatada com trilha hierarquica para o menu "+" de multi-alocacao
  const flatCategoryOptions = useMemo(() => {
    const result: { id: number; label: string }[] = [];
    const walk = (parentId: number | null, prefix: string) => {
      for (const c of categories.filter((x) => x.parent_id === parentId)) {
        const label = prefix ? `${prefix} › ${c.name}` : c.name;
        result.push({ id: c.id, label });
        walk(c.id, label);
      }
    };
    walk(null, '');
    return result;
  }, [categories]);

  const handleSaveMetaDraft = async (event: React.FormEvent) => {
    event.preventDefault();
    if (!selectedSample) return;
    try {
      const parsedBpm = metaDraft.bpm.trim() ? Number(metaDraft.bpm) : null;
      await ipcClient.updateSampleMetadataBatch([selectedSample.id], {
        bpm: parsedBpm && !Number.isNaN(parsedBpm) ? parsedBpm : null,
        musical_key: metaDraft.musical_key.trim() || null,
        genre: metaDraft.genre.trim() || null,
        instrument: metaDraft.instrument.trim() || null,
        sample_type: metaDraft.sample_type.trim() || null,
      });
      setEditingMeta(false);
      showToast({
        message: 'Informações atualizadas localmente (arquivo original preservado).',
        tone: 'ok',
      });
      await refreshLibrary();
    } catch (err) {
      showToast({ message: String(err), tone: 'error' });
    }
  };

  const sidebar = (
    <section className="seroma-panel" aria-label="Navegação por coleções e raízes">
      <Toolbar
        title={t.navigator}
        right={
          <IconButton
            active={favoritesOnly}
            title={t.favorites}
            onClick={() => setFavoritesOnly((v) => !v)}
          >
            <Heart size={13} fill={favoritesOnly ? 'currentColor' : 'none'} />
          </IconButton>
        }
      />

      <div className="seroma-sidebar-body">
        {/* 1. ATALHO RÁPIDO + RAÍZES DO COMPUTADOR NO TOPO */}
        <form className="seroma-inline-form" onSubmit={handleQuickJumpPath}>
          <input
            className="seroma-input"
            placeholder={t.jumpFolderPlaceholder}
            value={quickPathInput}
            onChange={(e) => setQuickPathInput(e.target.value)}
          />
          <IconButton type="submit" title="Abrir e fixar pasta como raiz">
            <FolderPlus size={14} />
          </IconButton>
        </form>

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
          <span>{t.allIndexed}</span>
        </button>

        <FileSystemTree
          pinnedRoots={pinnedRoots}
          selectedPath={selectedFolder}
          hasClipboardFiles={copiedPaths.length > 0}
          onSelectFolder={(path) => void handleSelectTreeFolder(path)}
          onPinRoot={(path) =>
            void ipcClient.pinSampleRoot(path).then(() => refreshLibrary())
          }
          onUnpinRoot={(path) =>
            void ipcClient.unpinSampleRoot(path).then(() => refreshLibrary())
          }
          onRecursiveIndex={(path) => void handleRecursiveIndex(path)}
          onPasteIntoFolder={(dest) => void handlePasteIntoFolder(dest)}
        />

        {/* 2. FILTROS RÁPIDOS (TIPO · BPM MÍN–MÁX · GRADE DE 24 TONS) */}
        <div className="seroma-collapsible-section">
          <div className="seroma-collapsible-head">
            <button
              type="button"
              className="seroma-collapsible-toggle"
              onClick={() => setQuickFiltersOpen((v) => !v)}
              aria-expanded={quickFiltersOpen}
            >
              {quickFiltersOpen ? <ChevronDown size={12} /> : <ChevronRight size={12} />}
              <span>{t.quickFilters}</span>
              {(sampleTypeFilter || bpmMin || bpmMax || keyFilter) ? (
                <Badge tone="accent" mono>
                  {[sampleTypeFilter, bpmMin || bpmMax, keyFilter].filter(Boolean).length}
                </Badge>
              ) : null}
            </button>
            {(sampleTypeFilter || bpmMin || bpmMax || keyFilter) ? (
              <button
                type="button"
                className="seroma-text-link"
                onClick={() => {
                  setSampleTypeFilter('');
                  setBpmMin('');
                  setBpmMax('');
                  setKeyFilter('');
                }}
              >
                {t.clearFilters}
              </button>
            ) : null}
          </div>

          {quickFiltersOpen ? (
            <form
              className="seroma-filter-box"
              onSubmit={(e) => {
                e.preventDefault();
                void refreshLibrary();
              }}
            >
              <div className="seroma-filter-group">
                <span className="seroma-filter-label">{t.filterType}</span>
                <div className="seroma-segmented" role="group" aria-label={t.filterType}>
                  <button
                    type="button"
                    className="seroma-seg-btn"
                    data-active={sampleTypeFilter === ''}
                    onClick={() => setSampleTypeFilter('')}
                  >
                    {t.typeAll}
                  </button>
                  <button
                    type="button"
                    className="seroma-seg-btn"
                    data-active={sampleTypeFilter === 'Loop'}
                    onClick={() => setSampleTypeFilter('Loop')}
                  >
                    {t.typeLoops}
                  </button>
                  <button
                    type="button"
                    className="seroma-seg-btn"
                    data-active={sampleTypeFilter === 'One-Shot'}
                    onClick={() => setSampleTypeFilter('One-Shot')}
                  >
                    {t.typeOneShots}
                  </button>
                </div>
              </div>

              <div className="seroma-filter-group">
                <span className="seroma-filter-label">{t.colBpm}</span>
                <div className="seroma-bpm-range">
                  <input
                    type="number"
                    min={40}
                    max={240}
                    className="seroma-input mono"
                    placeholder={t.bpmMin}
                    aria-label={`BPM ${t.bpmMin}`}
                    value={bpmMin}
                    onChange={(e) => setBpmMin(e.target.value)}
                  />
                  <span className="seroma-muted">–</span>
                  <input
                    type="number"
                    min={40}
                    max={240}
                    className="seroma-input mono"
                    placeholder={t.bpmMax}
                    aria-label={`BPM ${t.bpmMax}`}
                    value={bpmMax}
                    onChange={(e) => setBpmMax(e.target.value)}
                  />
                </div>
              </div>

              <div className="seroma-filter-group">
                <span className="seroma-filter-label">{t.keyFilter}</span>
                <div className="seroma-key-grid" role="group" aria-label={t.keyFilter}>
                  {KEY_GRID_OPTIONS.map((k) => {
                    const active = keyFilter === k;
                    return (
                      <button
                        key={k}
                        type="button"
                        className="seroma-key-btn mono"
                        data-active={active}
                        aria-pressed={active}
                        onClick={() => setKeyFilter(active ? '' : k)}
                      >
                        {k}
                      </button>
                    );
                  })}
                </div>
              </div>

              <button
                type="submit"
                className="seroma-search-submit-btn seroma-search-submit-full"
                disabled={indexingFolder}
              >
                <Search size={12} />
                <span>{indexingFolder ? t.indexing : t.searchBtn}</span>
              </button>
            </form>
          ) : null}
        </div>

        {/* 3. FAVORITOS & ELEMENTOS COM BOTÃO DE EXPANSÃO (SEM CÓPIA FÍSICA) */}
        <div className="seroma-collapsible-section">
          <div className="seroma-collapsible-head">
            <button
              type="button"
              className="seroma-collapsible-toggle"
              onClick={() => setFavoritesSectionOpen((v) => !v)}
              aria-expanded={favoritesSectionOpen}
            >
              {favoritesSectionOpen ? <ChevronDown size={12} /> : <ChevronRight size={12} />}
              <span>{t.favoritesAndFolders}</span>
            </button>
          </div>

          {favoritesSectionOpen ? (
            <>
              <button
                type="button"
                className="seroma-nav-item"
                data-active={favoritesOnly}
                onClick={() => setFavoritesOnly((v) => !v)}
              >
                <Heart size={13} fill={favoritesOnly ? 'currentColor' : 'none'} />
                <span>{t.favorites}</span>
              </button>

              {renderCategoryTree(null, 0)}

              {newCategoryParentId !== null ? (
                <div className="seroma-quick-genres">
                  <div className="seroma-quick-genres-head">
                    <span>
                      {t.quickGenresHint} →{' '}
                      <strong>
                        {categories.find((c) => c.id === newCategoryParentId)?.name ?? ''}
                      </strong>
                    </span>
                    <button
                      type="button"
                      className="seroma-tree-action-btn"
                      title={t.cancel}
                      onClick={() => setNewCategoryParentId(null)}
                    >
                      <X size={11} />
                    </button>
                  </div>
                  <div className="seroma-chip-row">
                    {QUICK_GENRE_SUGGESTIONS.map((g) => (
                      <button
                        key={g}
                        type="button"
                        className="seroma-chip-btn"
                        onClick={() => void handleQuickAddSubgenre(newCategoryParentId, g)}
                      >
                        + {g}
                      </button>
                    ))}
                  </div>
                </div>
              ) : null}

              <form className="seroma-inline-form" onSubmit={handleCreateCategory}>
                <input
                  ref={newCategoryInputRef}
                  className="seroma-input"
                  placeholder={
                    newCategoryParentId
                      ? `${t.newGenreSubfolderIn} ${categories.find((c) => c.id === newCategoryParentId)?.name ?? ''}...`
                      : newCategoryAsGenre
                        ? `${t.genre}...`
                        : t.newVirtualFolder
                  }
                  value={newCategoryName}
                  onChange={(e) => setNewCategoryName(e.target.value)}
                />
                <IconButton
                  active={newCategoryAsGenre}
                  title="Criar gênero completo com subpastas"
                  onClick={() => {
                    setNewCategoryParentId(null);
                    setNewCategoryAsGenre((v) => !v);
                  }}
                >
                  <Music size={13} />
                </IconButton>
                <IconButton type="submit" title="Criar">
                  <FolderPlus size={14} />
                </IconButton>
              </form>
            </>
          ) : null}
        </div>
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
              placeholder={t.searchSamples}
              value={search}
              onChange={(e) => setSearch(e.target.value)}
            />
            <input
              className="seroma-input seroma-input-sm"
              placeholder={t.genre}
              value={genreFilter}
              onChange={(e) => setGenreFilter(e.target.value)}
            />
            <input
              className="seroma-input seroma-input-sm"
              placeholder={t.instrument}
              value={instrumentFilter}
              onChange={(e) => setInstrumentFilter(e.target.value)}
            />
          </div>
        }
        right={
          <>
            {copiedPaths.length > 0 ? (
              <Badge tone="accent">
                <Copy size={11} /> {copiedPaths.length} {t.copiedBadge}
              </Badge>
            ) : null}
            <Badge tone="neutral">{t.modeABadge}</Badge>
          </>
        }
      />

      {sortedSamples.length === 0 ? (
        <EmptyState
          icon={<AudioLines size={28} />}
          title={selectedFolder ? t.noDirectSamplesTitle : t.sampleBrowserReady}
          description={selectedFolder ? t.noDirectSamplesDesc : t.sampleBrowserEmptyDesc}
          action={
            selectedFolder ? (
              <IconButton
                active
                disabled={indexingFolder}
                onClick={() => void handleRecursiveIndex(selectedFolder)}
                label={indexingFolder ? t.indexing : t.indexSubfolders}
              />
            ) : undefined
          }
        />
      ) : (
        <div className="seroma-list-container">
          <div className="seroma-sample-header">
            <span />
            <button
              type="button"
              className="seroma-sort-btn"
              data-active={sortField === 'name'}
              onClick={() => toggleSort('name')}
            >
              <span>{t.colSample}</span>
              <ChevronsUpDown size={11} />
            </button>
            <span className="seroma-header-spacer" />
            <button
              type="button"
              className="seroma-sort-btn"
              data-active={sortField === 'time'}
              onClick={() => toggleSort('time')}
            >
              <span>{t.colTime}</span>
              <ChevronsUpDown size={11} />
            </button>
            <button
              type="button"
              className="seroma-sort-btn"
              data-active={sortField === 'key'}
              onClick={() => toggleSort('key')}
            >
              <span>{t.colKey}</span>
              <ChevronsUpDown size={11} />
            </button>
            <button
              type="button"
              className="seroma-sort-btn"
              data-active={sortField === 'bpm'}
              onClick={() => toggleSort('bpm')}
            >
              <span>{t.colBpm}</span>
              <ChevronsUpDown size={11} />
            </button>
            <span />
          </div>

          <div
            ref={listContainerRef}
            className="seroma-list"
            role="listbox"
            aria-label="Lista de samples"
          >
            {sortedSamples.map((item, idx) => {
              const isSelected = transport.selected_index === idx;
              const isChecked = selectedIds.includes(item.id);
              return (
                <div
                  key={item.id}
                  data-sample-id={item.id}
                  ref={(el) => {
                    rowRefs.current[item.id] = el;
                  }}
                  role="option"
                  aria-selected={isSelected}
                  className="seroma-sample-row-modern"
                  data-selected={isSelected}
                  onMouseDown={(e) => startRowDragListener(e, item.path)}
                  onDragStart={(e) => e.preventDefault()}
                  onContextMenu={(e) => {
                    e.preventDefault();
                    const batchPaths =
                      selectedIds.includes(item.id) && selectedIds.length > 1
                        ? sortedSamples
                            .filter((s) => selectedIds.includes(s.id))
                            .map((s) => s.path)
                        : [item.path];
                    handleCopyPaths(batchPaths, item.file_name);
                  }}
                  onClick={() => void handlePlayItem(idx, item)}
                >
                  <div className="seroma-row-lead">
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
                    <button
                      type="button"
                      className="seroma-drag-grip"
                      title="Arrastar para Ableton Live / FL Studio"
                      onMouseDown={(e) => {
                        e.stopPropagation();
                        void ipcClient.dragSampleToDaw(item.path).catch((err) => {
                          showToast({ message: String(err), tone: 'error' });
                        });
                      }}
                    >
                      <GripVertical size={14} />
                    </button>
                  </div>

                  <div className="seroma-sample-title-col">
                    <span className="seroma-truncate seroma-sample-name">{item.file_name}</span>
                    {item.instrument || item.genre ? (
                      <span className="seroma-sample-sub">
                        {[item.instrument, item.genre, item.sample_type]
                          .filter(Boolean)
                          .join(' · ')}
                      </span>
                    ) : null}
                  </div>

                  <div className="seroma-mini-wave-modern">
                    <WaveformCanvas
                      peaks={miniPeaks[item.id] ?? []}
                      height={28}
                      compact
                      active={isSelected && transport.audition_active}
                    />
                  </div>

                  <span className="mono seroma-col-val">{formatDuration(item.duration_ms)}</span>
                  <span className="seroma-col-val">{formatKeyLabel(item.musical_key)}</span>
                  <span className="mono seroma-col-val">
                    {item.bpm ? Math.round(item.bpm) : '—'}
                  </span>

                  <div
                    className="seroma-row-actions"
                    onClick={(e) => e.stopPropagation()}
                  >
                    <button
                      type="button"
                      className="seroma-row-icon"
                      data-active={item.is_favorite}
                      title="Favoritar"
                      onClick={() =>
                        void ipcClient
                          .toggleSampleFavorite(item.path)
                          .then(() => refreshLibrary())
                      }
                    >
                      <Heart size={15} fill={item.is_favorite ? 'currentColor' : 'none'} />
                    </button>

                    <div className="seroma-popover-anchor">
                      <button
                        type="button"
                        className="seroma-row-icon"
                        title="Adicionar a pasta musical"
                        onClick={() => {
                          setOpenMoreMenuFor(null);
                          setOpenAddMenuFor(openAddMenuFor === item.id ? null : item.id);
                        }}
                      >
                        <Plus size={16} />
                      </button>

                      {openAddMenuFor === item.id ? (
                        <div className="seroma-popover-menu">
                          <div className="seroma-popover-title">
                            {t.linkFoldersNoCopy}
                          </div>
                          {flatCategoryOptions.map((opt) => {
                            const checked = item.category_ids.includes(opt.id);
                            return (
                              <button
                                key={opt.id}
                                type="button"
                                className="seroma-popover-item"
                                data-checked={checked}
                                onClick={() =>
                                  void handleToggleSampleCategory(item, opt.id, opt.label)
                                }
                              >
                                <span>{checked ? '✓ ' : ''}{opt.label}</span>
                              </button>
                            );
                          })}
                        </div>
                      ) : null}
                    </div>

                    <div className="seroma-popover-anchor">
                      <button
                        type="button"
                        className="seroma-row-icon"
                        title="Mais ações"
                        onClick={() => {
                          setOpenAddMenuFor(null);
                          setOpenMoreMenuFor(openMoreMenuFor === item.id ? null : item.id);
                        }}
                      >
                        <MoreVertical size={15} />
                      </button>

                      {openMoreMenuFor === item.id ? (
                        <div className="seroma-popover-menu">
                          <button
                            type="button"
                            className="seroma-popover-item"
                            onClick={() => {
                              setOpenMoreMenuFor(null);
                              handleCopyPaths([item.path], item.file_name);
                            }}
                          >
                            {t.copyFileOtherHd}
                          </button>
                          <button
                            type="button"
                            className="seroma-popover-item"
                            onMouseDown={() => {
                              setOpenMoreMenuFor(null);
                              void ipcClient.dragSampleToDaw(item.path).catch((err) => {
                                showToast({ message: String(err), tone: 'error' });
                              });
                            }}
                          >
                            {t.dragToDaw}
                          </button>
                          <button
                            type="button"
                            className="seroma-popover-item"
                            onClick={() => {
                              setOpenMoreMenuFor(null);
                              void ipcClient.revealInExplorer(item.path).catch((err) => {
                                showToast({ message: String(err), tone: 'error' });
                              });
                            }}
                          >
                            {t.openInExplorer}
                          </button>
                        </div>
                      ) : null}
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      )}
    </section>
  );

  const inspectorArea = (
    <section className="seroma-panel" aria-label="Waveform ampliada e transporte">
      <Toolbar
        title={selectedSample ? selectedSample.file_name : t.waveformTransport}
        left={
          <>
            <IconButton
              active={transport.audition_active}
              onClick={() => void ipcClient.toggleSamplePlay().then(setTransport)}
              label={transport.audition_active ? t.pause : t.play}
            >
              {transport.audition_active ? <Square size={13} /> : <Play size={13} />}
            </IconButton>
            <IconButton
              active={transport.loop_enabled}
              onClick={() =>
                void ipcClient.setSampleLoop(!transport.loop_enabled).then(setTransport)
              }
              label={t.loop}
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
              label={t.bpmAdjust}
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
            height={Math.max(58, inspectorHeight - (selectedSample ? 92 : 52))}
            active={transport.audition_active}
            onSeek={(ratio) => void ipcClient.seekSample(ratio)}
          />
        ) : (
          <div className="seroma-wave-placeholder">{t.selectSampleHint}</div>
        )}
      </div>

      {selectedSample ? (
        <div className="seroma-sample-info-strip" aria-label="Informações do sample selecionado">
          {!editingMeta ? (
            <>
              <div className="seroma-info-group">
                <Badge tone="neutral" mono>{selectedSample.format}</Badge>
                <span className="seroma-info-item mono">
                  {formatDuration(selectedSample.duration_ms)}
                </span>
                <span className="seroma-info-sep">·</span>
                <span className="seroma-info-item mono">
                  {formatSampleRate(selectedSample.sample_rate)}
                </span>
                <span className="seroma-info-sep">·</span>
                <span className="seroma-info-item">
                  {selectedSample.channels === 1
                    ? t.mono
                    : selectedSample.channels >= 2
                      ? t.stereo
                      : '—'}
                </span>
                <span className="seroma-info-sep">·</span>
                <span className="seroma-info-item mono">
                  {formatBytes(selectedSample.size_bytes)}
                </span>
              </div>

              <div className="seroma-info-group">
                <span className="seroma-info-tag">
                  <strong>BPM:</strong>{' '}
                  <span className="mono">
                    {selectedSample.bpm ? Math.round(selectedSample.bpm) : '—'}
                  </span>
                </span>
                <span className="seroma-info-tag">
                  <strong>Key:</strong> {formatKeyLabel(selectedSample.musical_key)}
                </span>
                <span className="seroma-info-tag">
                  <strong>{t.genre}:</strong> {selectedSample.genre ?? '—'}
                </span>
                <span className="seroma-info-tag">
                  <strong>{t.instrument}:</strong> {selectedSample.instrument ?? '—'}
                </span>
                <span className="seroma-info-tag">
                  <strong>{t.type}:</strong> {selectedSample.sample_type ?? '—'}
                </span>
                <span
                  className="seroma-info-path seroma-truncate"
                  title={selectedSample.path}
                >
                  {selectedSample.folder}
                </span>
                <IconButton
                  title={t.openInExplorer}
                  onClick={() =>
                    void ipcClient.revealInExplorer(selectedSample.path).catch((err) => {
                      showToast({ message: String(err), tone: 'error' });
                    })
                  }
                  label={t.explorer}
                >
                  <ExternalLink size={12} />
                </IconButton>
                <IconButton
                  title={t.editInfo}
                  onClick={() => setEditingMeta(true)}
                  label={t.editInfo}
                >
                  <Pencil size={12} />
                </IconButton>
              </div>
            </>
          ) : (
            <form className="seroma-meta-edit-form" onSubmit={handleSaveMetaDraft}>
              <input
                className="seroma-input seroma-input-num mono"
                placeholder="BPM"
                value={metaDraft.bpm}
                onChange={(e) => setMetaDraft((d) => ({ ...d, bpm: e.target.value }))}
              />
              <input
                className="seroma-input seroma-input-sm"
                placeholder="Key (ex: G min)"
                value={metaDraft.musical_key}
                onChange={(e) => setMetaDraft((d) => ({ ...d, musical_key: e.target.value }))}
              />
              <input
                className="seroma-input seroma-input-sm"
                placeholder={t.genre}
                value={metaDraft.genre}
                onChange={(e) => setMetaDraft((d) => ({ ...d, genre: e.target.value }))}
              />
              <input
                className="seroma-input seroma-input-sm"
                placeholder={t.instrument}
                value={metaDraft.instrument}
                onChange={(e) => setMetaDraft((d) => ({ ...d, instrument: e.target.value }))}
              />
              <input
                className="seroma-input seroma-input-sm"
                placeholder={t.type}
                value={metaDraft.sample_type}
                onChange={(e) => setMetaDraft((d) => ({ ...d, sample_type: e.target.value }))}
              />
              <IconButton type="submit" active label={t.save}>
                <Check size={13} />
              </IconButton>
              <IconButton onClick={() => setEditingMeta(false)} title={t.cancel}>
                <X size={13} />
              </IconButton>
            </form>
          )}
        </div>
      ) : null}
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
