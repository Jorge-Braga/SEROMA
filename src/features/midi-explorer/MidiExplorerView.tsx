import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  ArrowDown,
  ArrowUp,
  ChevronDown,
  ChevronRight,
  FolderPlus,
  FolderSearch,
  GripVertical,
  Layers,
  Music2,
  Piano,
  Play,
  Redo2,
  Repeat,
  Save,
  Search,
  Square,
  Trash2,
  Undo2,
} from 'lucide-react';
import { ipcClient } from '../../shared/ipc/client';
import { useI18n } from '../../shared/i18n/useI18n';
import {
  InternalInstrument,
  MidiDocument,
  MidiEditorSnapshot,
  MidiVersionGroup,
  QuantizeGrid,
} from '../../shared/ipc/types';
import { useSessionStore } from '../../shared/state/useSessionStore';
import { Badge } from '../../shared/ui/Badge';
import { EmptyState } from '../../shared/ui/EmptyState';
import { FileSystemTree } from '../../shared/ui/FileSystemTree';
import { IconButton } from '../../shared/ui/IconButton';
import { ResizableSplitPane } from '../../shared/ui/ResizableSplitPane';
import { Toolbar } from '../../shared/ui/Toolbar';
import { PianoRollCanvas } from './PianoRollCanvas';

const INSTRUMENTS: { id: InternalInstrument; label: string }[] = [
  { id: 'piano', label: 'Piano' },
  { id: 'bass', label: 'Baixo' },
  { id: 'guitar', label: 'Guitarra' },
  { id: 'drums', label: 'Bateria' },
  { id: 'synth', label: 'Synth' },
];

const QUANTIZE_OPTIONS: { id: QuantizeGrid; label: string }[] = [
  { id: 'quarter', label: '1/4' },
  { id: 'eighth', label: '1/8' },
  { id: 'sixteenth', label: '1/16' },
  { id: 'thirty_second', label: '1/32' },
  { id: 'eighth_triplet', label: '1/8T' },
  { id: 'sixteenth_triplet', label: '1/16T' },
];

const KEY_GRID_OPTIONS = [
  'C', 'C#', 'D', 'D#', 'E', 'F',
  'F#', 'G', 'G#', 'A', 'A#', 'B',
  'Cm', 'C#m', 'Dm', 'D#m', 'Em', 'Fm',
  'F#m', 'Gm', 'G#m', 'Am', 'A#m', 'Bm',
];

const PAGE_SIZE = 200;

function computeDocumentTotalTicks(doc: MidiDocument | undefined): number {
  if (!doc) return 0;
  let maxEnd = doc.ppqn * 4;
  for (const track of doc.tracks) {
    for (const note of track.notes) {
      const end = note.start_tick + note.duration_ticks;
      if (end > maxEnd) maxEnd = end;
    }
  }
  return maxEnd;
}

function computeLoopEndTick(doc: MidiDocument | undefined): number {
  if (!doc) return 0;
  const ppqn = Math.max(1, doc.ppqn);
  const barTicks = Math.max(ppqn * 4, ppqn * Math.max(1, doc.time_sig_num));
  const raw = Math.max(ppqn, computeDocumentTotalTicks(doc));
  return Math.ceil(raw / barTicks) * barTicks;
}

export function MidiExplorerView() {
  const { t } = useI18n();
  const sidebarWidth = useSessionStore((s) => s.session.midi_sidebar_width);
  const groupVersions = useSessionStore((s) => s.session.midi_group_versions);
  const updateLayout = useSessionStore((s) => s.updateLayout);
  const showToast = useSessionStore((s) => s.showToast);

  const [pinnedRoots, setPinnedRoots] = useState<string[]>([]);
  const [quickPathInput, setQuickPathInput] = useState('');
  const [selectedFolder, setSelectedFolder] = useState<string | null>(null);
  const [indexingFolder, setIndexingFolder] = useState(false);
  const [loadingQuery, setLoadingQuery] = useState(false);

  const [groups, setGroups] = useState<MidiVersionGroup[]>([]);
  const [totalMatched, setTotalMatched] = useState(0);
  const [totalIndexed, setTotalIndexed] = useState(0);
  const [loadedCount, setLoadedCount] = useState(0);

  const [midiSearch, setMidiSearch] = useState('');
  const [midiBpmMin, setMidiBpmMin] = useState('');
  const [midiBpmMax, setMidiBpmMax] = useState('');
  const [midiKeyFilter, setMidiKeyFilter] = useState('');
  const [midiFiltersOpen, setMidiFiltersOpen] = useState(true);
  const [listWidth, setListWidth] = useState(290);
  const [expandedRoots, setExpandedRoots] = useState<Record<string, boolean>>({});
  const [snapshot, setSnapshot] = useState<MidiEditorSnapshot | null>(null);
  const [selectedNoteIds, setSelectedNoteIds] = useState<number[]>([]);
  const [quantizeGrid, setQuantizeGrid] = useState<QuantizeGrid>('sixteenth');
  const [velocityValue, setVelocityValue] = useState(100);
  const [isPlaying, setIsPlaying] = useState(false);
  const [loopEnabled, setLoopEnabled] = useState(true);
  const [playheadTick, setPlayheadTick] = useState<number | null>(null);

  const playSyncRef = useRef<{ ratio: number; ts: number }>({ ratio: 0, ts: 0 });
  const isPlayingRef = useRef(false);
  const loopEnabledRef = useRef(true);
  isPlayingRef.current = isPlaying;
  loopEnabledRef.current = loopEnabled;

  const activeTrack = snapshot?.document.tracks[snapshot.active_track_index] ?? null;

  const playbackSpanTicks = useMemo(() => {
    const doc = snapshot?.document;
    if (!doc || doc.ppqn <= 0 || doc.bpm <= 0) return 0;
    if (loopEnabled) {
      return computeLoopEndTick(doc);
    }
    const ticksPerSec = (doc.bpm * doc.ppqn) / 60;
    return computeDocumentTotalTicks(doc) + ticksPerSec * 0.6;
  }, [loopEnabled, snapshot]);

  const loopEndTick = useMemo(
    () => (snapshot ? computeLoopEndTick(snapshot.document) : null),
    [snapshot],
  );

  const refreshRoots = useCallback(async () => {
    try {
      const roots = await ipcClient.listMidiRoots();
      setPinnedRoots(roots);
    } catch {
      // web-preview
    }
  }, []);

  useEffect(() => {
    void refreshRoots();
  }, [refreshRoots]);

  const queryMidiDb = useCallback(
    async (offset = 0, append = false, folderOverride?: string | null) => {
      const folderToQuery = folderOverride !== undefined ? folderOverride : selectedFolder;
      const parsedMin = midiBpmMin.trim() ? Number(midiBpmMin) : null;
      const parsedMax = midiBpmMax.trim() ? Number(midiBpmMax) : null;

      setLoadingQuery(true);
      try {
        const res = await ipcClient.queryMidiLibrary({
          search: midiSearch.trim() || null,
          folder_prefix: folderToQuery,
          bpm_min: parsedMin !== null && !Number.isNaN(parsedMin) ? parsedMin : null,
          bpm_max: parsedMax !== null && !Number.isNaN(parsedMax) ? parsedMax : null,
          musical_key: midiKeyFilter || null,
          limit: PAGE_SIZE,
          offset,
        });
        setTotalMatched(res.total_matched);
        setTotalIndexed(res.total_indexed);
        if (append) {
          setGroups((prev) => [...prev, ...res.groups]);
          setLoadedCount((prev) => prev + res.groups.reduce((acc, g) => acc + g.items.length, 0));
        } else {
          setGroups(res.groups);
          setLoadedCount(res.groups.reduce((acc, g) => acc + g.items.length, 0));
        }
        return res;
      } catch (err) {
        showToast({ message: String(err), tone: 'error' });
        return null;
      } finally {
        setLoadingQuery(false);
      }
    },
    [midiBpmMax, midiBpmMin, midiKeyFilter, midiSearch, selectedFolder, showToast],
  );

  // Re-consulta instantanea no SQLite ao mudar busca, BPM, Tom ou pasta selecionada
  useEffect(() => {
    void queryMidiDb(0, false);
  }, [queryMidiDb]);

  // Seleciona pasta: usa o indice SQLite imediatamente; se ainda nao foi indexada, indexa 1x (rasa)
  const handleSelectFolder = useCallback(
    async (folderPath: string, recursive = false) => {
      const cleaned = folderPath.trim().replace(/^"(.*)"$/, '$1');
      if (!cleaned) return;
      setSelectedFolder(cleaned);

      if (recursive) {
        setIndexingFolder(true);
        try {
          const report = await ipcClient.indexMidiFolder(cleaned, true);
          await refreshRoots();
          showToast({
            message: `Biblioteca MIDI indexada no SQLite: ${report.total_found} arquivo(s) (novos/atualizados: ${report.indexed}). Próximas buscas serão instantâneas.`,
            tone: 'ok',
          });
          await queryMidiDb(0, false, cleaned);
        } catch (err) {
          showToast({ message: String(err), tone: 'error' });
        } finally {
          setIndexingFolder(false);
        }
        return;
      }

      // Verifica primeiro se ja existe no SQLite (instantaneo!)
      const existing = await ipcClient
        .queryMidiLibrary({
          folder_prefix: cleaned,
          limit: 1,
          offset: 0,
        })
        .catch(() => null);

      if (existing && existing.total_matched === 0) {
        setIndexingFolder(true);
        try {
          await ipcClient.indexMidiFolder(cleaned, false);
        } catch (err) {
          showToast({ message: String(err), tone: 'error' });
        } finally {
          setIndexingFolder(false);
        }
      }
      await queryMidiDb(0, false, cleaned);
    },
    [queryMidiDb, refreshRoots, showToast],
  );

  // Botao Buscar sempre ativo: funciona com Nome, BPM e/ou Tom isolados ou combinados.
  // Se a pasta selecionada ainda nao foi indexada no SQLite, indexa suas subpastas automaticamente 1x.
  const handleRunMidiSearch = useCallback(
    async (event?: React.FormEvent) => {
      event?.preventDefault();
      if (selectedFolder) {
        const folderCheck = await ipcClient
          .queryMidiLibrary({
            folder_prefix: selectedFolder,
            limit: 1,
            offset: 0,
          })
          .catch(() => null);
        if (folderCheck && folderCheck.total_matched === 0) {
          setIndexingFolder(true);
          try {
            const report = await ipcClient.indexMidiFolder(selectedFolder, true);
            await refreshRoots();
            if (report.total_found > 0) {
              showToast({
                message: `Pasta indexada no SQLite (${report.total_found.toLocaleString()} MIDIs). Aplicando sua busca...`,
                tone: 'ok',
              });
            }
          } catch (err) {
            showToast({ message: String(err), tone: 'error' });
          } finally {
            setIndexingFolder(false);
          }
        }
      }
      await queryMidiDb(0, false);
    },
    [queryMidiDb, refreshRoots, selectedFolder, showToast],
  );

  const handleQuickJumpPath = async (event: React.FormEvent) => {
    event.preventDefault();
    const cleaned = quickPathInput.trim().replace(/^"(.*)"$/, '$1');
    if (!cleaned) return;
    setQuickPathInput('');
    try {
      await ipcClient.pinMidiRoot(cleaned);
      await refreshRoots();
    } catch {
      // segue para abrir mesmo se nao fixar
    }
    await handleSelectFolder(cleaned, false);
  };

  const handleSaveVersion = useCallback(async () => {
    try {
      const [savedPath, nextSnap] = await ipcClient.saveMidiVersion();
      setSnapshot(nextSnap);
      showToast({
        message: `Nova versão salva sem alterar o original: ${savedPath}`,
        tone: 'ok',
      });
      await queryMidiDb(0, false);
    } catch (err) {
      showToast({ message: String(err), tone: 'error' });
    }
  }, [queryMidiDb, showToast]);

  const startPlayback = useCallback(
    async (withLoop: boolean, resumeRatio?: number) => {
      try {
        await ipcClient.playMidi(withLoop);
        const startRatio =
          resumeRatio !== undefined ? Math.max(0, Math.min(0.99, resumeRatio)) : 0;
        if (startRatio > 0) {
          await ipcClient.seekMidi(startRatio).catch(() => {});
        }
        playSyncRef.current = { ratio: startRatio, ts: performance.now() };
        setPlayheadTick(startRatio * Math.max(1, playbackSpanTicks));
        setIsPlaying(true);
      } catch (err) {
        showToast({ message: String(err), tone: 'error' });
      }
    },
    [playbackSpanTicks, showToast],
  );

  const stopPlayback = useCallback(async () => {
    try {
      await ipcClient.stopMidi();
    } catch {
      // ignora em web-preview
    }
    setIsPlaying(false);
    setPlayheadTick(null);
  }, []);

  // Aplica qualquer edicao mantendo o loop tocando ao vivo na posicao atual (para testar edicoes!)
  const applyLiveEdit = useCallback(
    async (mutation: Promise<MidiEditorSnapshot>) => {
      try {
        const nextSnap = await mutation;
        setSnapshot(nextSnap);
        if (isPlayingRef.current) {
          const metrics = await ipcClient.getAudioMetrics().catch(() => null);
          const resumeRatio = metrics?.position_ratio ?? playSyncRef.current.ratio;
          await startPlayback(loopEnabledRef.current, resumeRatio);
        }
      } catch (err) {
        showToast({ message: String(err), tone: 'error' });
      }
    },
    [showToast, startPlayback],
  );

  const handleTogglePlay = useCallback(() => {
    if (!snapshot) return;
    if (isPlaying) {
      void stopPlayback();
    } else {
      void startPlayback(loopEnabled);
    }
  }, [isPlaying, loopEnabled, snapshot, startPlayback, stopPlayback]);

  const handleToggleLoop = useCallback(() => {
    const next = !loopEnabled;
    setLoopEnabled(next);
    if (isPlaying && snapshot) {
      void startPlayback(next, playSyncRef.current.ratio);
    } else {
      void ipcClient.setMidiLoop(next).catch(() => {});
    }
  }, [isPlaying, loopEnabled, snapshot, startPlayback]);

  const handleSeekTick = useCallback(
    (tick: number) => {
      if (!snapshot || playbackSpanTicks <= 0) return;
      const ratio = Math.max(0, Math.min(1, tick / playbackSpanTicks));
      playSyncRef.current = { ratio, ts: performance.now() };
      setPlayheadTick(tick);
      if (isPlaying) {
        void ipcClient.seekMidi(ratio).catch(() => {});
      }
    },
    [isPlaying, playbackSpanTicks, snapshot],
  );

  const handleOpenMidi = useCallback(
    async (path: string) => {
      try {
        const snap = await ipcClient.openMidiFile(path);
        setSnapshot(snap);
        setSelectedNoteIds([]);
        if (isPlayingRef.current) {
          await startPlayback(loopEnabledRef.current, 0);
        } else {
          setPlayheadTick(null);
        }
      } catch (err) {
        showToast({ message: String(err), tone: 'error' });
      }
    },
    [showToast, startPlayback],
  );

  // Animacao fluida a 60fps da linha verde acompanhando + sincronia real com AudioEngine
  useEffect(() => {
    if (!isPlaying || !snapshot || playbackSpanTicks <= 0) return;
    const doc = snapshot.document;
    const totalSeconds = (playbackSpanTicks / Math.max(1, doc.ppqn)) * (60 / Math.max(1, doc.bpm));
    if (totalSeconds <= 0) return;

    let cancelled = false;
    let rafId = 0;

    const pollMetrics = async () => {
      try {
        const metrics = await ipcClient.getAudioMetrics();
        if (cancelled || !metrics) return;
        if (!metrics.is_playing) {
          setIsPlaying(false);
          setPlayheadTick(null);
          return;
        }
        playSyncRef.current = {
          ratio: metrics.position_ratio,
          ts: performance.now(),
        };
      } catch {
        // segue interpolacao local
      }
    };

    const pollInterval = window.setInterval(() => {
      void pollMetrics();
    }, 60);

    const step = (now: number) => {
      if (cancelled) return;
      const elapsedSec = Math.max(0, (now - playSyncRef.current.ts) / 1000);
      let estimatedRatio = playSyncRef.current.ratio + elapsedSec / totalSeconds;
      if (loopEnabled) {
        estimatedRatio = estimatedRatio % 1;
      } else {
        estimatedRatio = Math.min(1, estimatedRatio);
      }
      setPlayheadTick(estimatedRatio * playbackSpanTicks);
      rafId = window.requestAnimationFrame(step);
    };
    rafId = window.requestAnimationFrame(step);

    return () => {
      cancelled = true;
      window.clearInterval(pollInterval);
      window.cancelAnimationFrame(rafId);
    };
  }, [isPlaying, loopEnabled, playbackSpanTicks, snapshot]);

  const flatItems = useMemo(() => groups.flatMap((g) => g.items), [groups]);
  const activeFilterCount = [midiBpmMin || midiBpmMax, midiKeyFilter].filter(Boolean).length;
  const hasMoreItems = loadedCount < totalMatched;

  // Atalhos Espaco / Ctrl+Z / Ctrl+Y / Ctrl+S / Delete e setas ↑/↓ na lista de MIDIs
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const tag = (event.target as HTMLElement | null)?.tagName;
      if (tag === 'INPUT' || tag === 'SELECT' || tag === 'TEXTAREA') return;

      if (event.code === 'Space' && snapshot) {
        event.preventDefault();
        handleTogglePlay();
        return;
      }

      if ((event.key === 'ArrowDown' || event.key === 'ArrowUp') && flatItems.length > 0) {
        event.preventDefault();
        const curIdx = flatItems.findIndex((it) => it.path === snapshot?.document.source_path);
        const delta = event.key === 'ArrowDown' ? 1 : -1;
        const nextIdx =
          curIdx < 0
            ? 0
            : Math.max(0, Math.min(flatItems.length - 1, curIdx + delta));
        const target = flatItems[nextIdx];
        if (target) {
          void handleOpenMidi(target.path);
        }
        return;
      }

      if (!snapshot) return;

      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'z') {
        event.preventDefault();
        void applyLiveEdit(ipcClient.undoMidi());
      } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'y') {
        event.preventDefault();
        void applyLiveEdit(ipcClient.redoMidi());
      } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 's') {
        event.preventDefault();
        void handleSaveVersion();
      } else if (
        (event.key === 'Delete' || event.key === 'Backspace') &&
        selectedNoteIds.length > 0 &&
        activeTrack
      ) {
        event.preventDefault();
        void applyLiveEdit(ipcClient.deleteMidiNotes(activeTrack.index, selectedNoteIds)).then(
          () => setSelectedNoteIds([]),
        );
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [
    activeTrack,
    applyLiveEdit,
    flatItems,
    handleOpenMidi,
    handleSaveVersion,
    handleTogglePlay,
    selectedNoteIds,
    snapshot,
  ]);

  const handleDragToDaw = useCallback(async () => {
    try {
      const [, nextSnap] = await ipcClient.dragMidiToDaw();
      setSnapshot(nextSnap);
      if (nextSnap.offer_save_after_export) {
        showToast({
          message: 'MIDI exportado para a DAW. Deseja salvar esta edição como nova versão?',
          tone: 'ok',
          actionLabel: 'Salvar versão',
          onAction: () => void handleSaveVersion(),
        });
      }
    } catch (err) {
      showToast({ message: String(err), tone: 'error' });
    }
  }, [handleSaveVersion, showToast]);

  // Arraste nativo para a DAW a partir de qualquer linha da lista de MIDIs ou do botao Arrastar DAW (threshold 6px)
  const startMidiDragListener = useCallback(
    (event: React.MouseEvent, filePath?: string) => {
      if (event.button !== 0) return;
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
          const useEditorSession =
            !filePath ||
            (snapshot?.dirty && snapshot.document.source_path === filePath);
          if (useEditorSession) {
            void handleDragToDaw();
          } else {
            void ipcClient.dragMidiFileToDaw(filePath).catch((err) => {
              showToast({ message: String(err), tone: 'error' });
            });
          }
        }
      };

      const cleanup = () => {
        window.removeEventListener('mousemove', onMove);
        window.removeEventListener('mouseup', cleanup);
      };

      window.addEventListener('mousemove', onMove);
      window.addEventListener('mouseup', cleanup);
    },
    [handleDragToDaw, showToast, snapshot],
  );

  const sidebar = (
    <section className="seroma-panel" aria-label="Navegação de raízes e pastas MIDI">
      <Toolbar title={t.midiLibrary} />

      <div className="seroma-sidebar-body">
        <form className="seroma-inline-form" onSubmit={handleQuickJumpPath}>
          <input
            className="seroma-input"
            placeholder={t.jumpMidiFolderPlaceholder}
            value={quickPathInput}
            onChange={(e) => setQuickPathInput(e.target.value)}
          />
          <IconButton type="submit" title="Abrir e fixar pasta MIDI">
            <FolderPlus size={14} />
          </IconButton>
        </form>

        <button
          type="button"
          className="seroma-nav-item"
          data-active={selectedFolder === null}
          onClick={() => setSelectedFolder(null)}
        >
          <span className="seroma-truncate">{t.allIndexed}</span>
          {totalIndexed > 0 ? (
            <Badge tone="midi" mono>
              {totalIndexed.toLocaleString()}
            </Badge>
          ) : null}
        </button>

        <FileSystemTree
          pinnedRoots={pinnedRoots}
          selectedPath={selectedFolder}
          onSelectFolder={(path) => void handleSelectFolder(path, false)}
          onPinRoot={(path) =>
            void ipcClient.pinMidiRoot(path).then(() => refreshRoots())
          }
          onUnpinRoot={(path) =>
            void ipcClient.unpinMidiRoot(path).then(() => refreshRoots())
          }
          onRecursiveIndex={(path) => void handleSelectFolder(path, true)}
        />
      </div>
    </section>
  );

  const midiListPane = (
    <section className="seroma-panel seroma-midi-list-pane" aria-label="Lista de arquivos MIDI">
      <Toolbar
        title={`${t.midiFiles} (${totalMatched.toLocaleString()})`}
        right={
          <>
            {selectedFolder ? (
              <IconButton
                variant="midi"
                disabled={indexingFolder}
                onClick={() => void handleSelectFolder(selectedFolder, true)}
                title={`${t.indexSubfolders} (salva no SQLite)`}
              >
                <FolderSearch size={13} />
              </IconButton>
            ) : null}
            <IconButton
              variant="midi"
              active={groupVersions}
              onClick={() => updateLayout({ midi_group_versions: !groupVersions })}
              title="Agrupamento visual opcional das versões (não altera arquivos físicos)"
              label={t.groupVersions}
            >
              <Layers size={13} />
            </IconButton>
          </>
        }
      />

      <form className="seroma-midi-search-bar" onSubmit={(e) => void handleRunMidiSearch(e)}>
        <Search size={12} />
        <input
          className="seroma-input"
          placeholder={t.searchMidiPlaceholder}
          value={midiSearch}
          onChange={(e) => setMidiSearch(e.target.value)}
        />
        <button
          type="submit"
          className="seroma-search-submit-btn seroma-search-submit-midi"
          disabled={indexingFolder}
          title={`${t.searchBtn} (${t.colSample} / ${t.colBpm} / ${t.keyFilter})`}
        >
          {t.searchBtn}
        </button>
      </form>

      {/* Filtros rapidos de BPM e 24 Tons consultando direto no SQLite */}
      <div className="seroma-midi-filters-wrap">
        <div className="seroma-collapsible-head">
          <button
            type="button"
            className="seroma-collapsible-toggle"
            onClick={() => setMidiFiltersOpen((v) => !v)}
            aria-expanded={midiFiltersOpen}
          >
            {midiFiltersOpen ? <ChevronDown size={12} /> : <ChevronRight size={12} />}
            <span>
              {t.colBpm} · {t.keyFilter}
            </span>
            {activeFilterCount > 0 ? (
              <Badge tone="midi" mono>
                {activeFilterCount}
              </Badge>
            ) : null}
          </button>
          {activeFilterCount > 0 ? (
            <button
              type="button"
              className="seroma-text-link"
              onClick={() => {
                setMidiBpmMin('');
                setMidiBpmMax('');
                setMidiKeyFilter('');
              }}
            >
              {t.clearFilters}
            </button>
          ) : null}
        </div>

        {midiFiltersOpen ? (
          <form className="seroma-filter-box" onSubmit={(e) => void handleRunMidiSearch(e)}>
            <div className="seroma-filter-group">
              <span className="seroma-filter-label">{t.colBpm}</span>
              <div className="seroma-bpm-range">
                <input
                  type="number"
                  min={40}
                  max={240}
                  className="seroma-input mono"
                  placeholder={t.bpmMin}
                  aria-label={`MIDI BPM ${t.bpmMin}`}
                  value={midiBpmMin}
                  onChange={(e) => setMidiBpmMin(e.target.value)}
                />
                <span className="seroma-muted">–</span>
                <input
                  type="number"
                  min={40}
                  max={240}
                  className="seroma-input mono"
                  placeholder={t.bpmMax}
                  aria-label={`MIDI BPM ${t.bpmMax}`}
                  value={midiBpmMax}
                  onChange={(e) => setMidiBpmMax(e.target.value)}
                />
              </div>
            </div>

            <div className="seroma-filter-group">
              <span className="seroma-filter-label">{t.keyFilter}</span>
              <div className="seroma-key-grid" role="group" aria-label={`MIDI ${t.keyFilter}`}>
                {KEY_GRID_OPTIONS.map((k) => {
                  const active = midiKeyFilter === k;
                  return (
                    <button
                      key={k}
                      type="button"
                      className="seroma-key-btn seroma-key-btn-midi mono"
                      data-active={active}
                      aria-pressed={active}
                      onClick={() => setMidiKeyFilter(active ? '' : k)}
                    >
                      {k}
                    </button>
                  );
                })}
              </div>
            </div>

            <button
              type="submit"
              className="seroma-search-submit-btn seroma-search-submit-midi seroma-search-submit-full"
              disabled={indexingFolder}
            >
              <Search size={12} />
              <span>
                {indexingFolder ? t.indexing : t.searchBtn}
              </span>
            </button>
          </form>
        ) : null}
      </div>

      <div className="seroma-midi-list-scroll">
        {indexingFolder ? (
          <div className="seroma-tree-loading">{t.indexing}</div>
        ) : loadingQuery && groups.length === 0 ? (
          <div className="seroma-tree-loading">{t.loading}</div>
        ) : groups.length === 0 ? (
          <div className="seroma-midi-empty-list">
            <div className="seroma-tree-loading">
              {selectedFolder
                ? activeFilterCount > 0 || midiSearch
                  ? `0 ${t.midiFiles}`
                  : t.noDirectSamplesTitle
                : t.midiSelectFolderHint}
            </div>
            {selectedFolder ? (
              <IconButton
                variant="midi"
                disabled={indexingFolder}
                onClick={() => void handleSelectFolder(selectedFolder, true)}
                label={t.indexSubfolders}
              >
                <FolderSearch size={13} />
              </IconButton>
            ) : null}
            {activeFilterCount > 0 || midiSearch ? (
              <button
                type="button"
                className="seroma-text-link"
                onClick={() => {
                  setMidiSearch('');
                  setMidiBpmMin('');
                  setMidiBpmMax('');
                  setMidiKeyFilter('');
                }}
              >
                {t.clearFilters}
              </button>
            ) : null}
          </div>
        ) : groupVersions ? (
          <>
            {groups.map((grp) => {
              const primary = grp.items[0];
              if (!primary) return null;
              const expanded = !!expandedRoots[grp.primary_path];
              return (
                <div key={grp.primary_path} className="seroma-midi-group">
                  <button
                    type="button"
                    className="seroma-nav-item seroma-midi-draggable-row"
                    data-active={snapshot?.document.source_path === primary.path}
                    title={`${primary.path} · Arraste direto para a DAW`}
                    onMouseDown={(e) => startMidiDragListener(e, primary.path)}
                    onDragStart={(e) => e.preventDefault()}
                    onClick={() => {
                      void handleOpenMidi(primary.path);
                      if (grp.items.length > 1) {
                        setExpandedRoots((prev) => ({
                          ...prev,
                          [grp.primary_path]: !expanded,
                        }));
                      }
                    }}
                  >
                    <GripVertical size={11} className="seroma-muted" />
                    <Music2 size={13} />
                    <span className="seroma-truncate">{grp.root_name}</span>
                    {primary.musical_key || primary.bpm ? (
                      <span className="seroma-midi-item-tags mono">
                        {primary.musical_key ?? ''}
                        {primary.musical_key && primary.bpm ? '·' : ''}
                        {primary.bpm ? Math.round(primary.bpm) : ''}
                      </span>
                    ) : null}
                    {grp.items.length > 1 ? (
                      <Badge tone="midi" mono>
                        {grp.items.length}v
                      </Badge>
                    ) : null}
                  </button>
                  {expanded && grp.items.length > 1 ? (
                    <div className="seroma-midi-sublist">
                      {grp.items.map((item) => (
                        <button
                          key={item.path}
                          type="button"
                          className="seroma-nav-item seroma-midi-draggable-row"
                          data-active={snapshot?.document.source_path === item.path}
                          title={`${item.path} · Arraste direto para a DAW`}
                          onMouseDown={(e) => startMidiDragListener(e, item.path)}
                          onDragStart={(e) => e.preventDefault()}
                          onClick={() => void handleOpenMidi(item.path)}
                        >
                          <GripVertical size={11} className="seroma-muted" />
                          <span className="seroma-truncate">{item.file_name}</span>
                          <span className="mono seroma-muted">{item.version_label}</span>
                        </button>
                      ))}
                    </div>
                  ) : null}
                </div>
              );
            })}
            {hasMoreItems ? (
              <button
                type="button"
                className="seroma-load-more-btn"
                disabled={loadingQuery}
                onClick={() => void queryMidiDb(loadedCount, true)}
              >
                {t.loadMore} (+{Math.min(PAGE_SIZE, totalMatched - loadedCount)})
              </button>
            ) : null}
          </>
        ) : (
          <>
            {flatItems.map((item) => (
              <button
                key={item.path}
                type="button"
                className="seroma-nav-item seroma-midi-draggable-row"
                data-active={snapshot?.document.source_path === item.path}
                title={`${item.path} · Arraste direto para a DAW`}
                onMouseDown={(e) => startMidiDragListener(e, item.path)}
                onDragStart={(e) => e.preventDefault()}
                onClick={() => void handleOpenMidi(item.path)}
              >
                <GripVertical size={11} className="seroma-muted" />
                <Music2 size={13} />
                <span className="seroma-truncate">{item.file_name}</span>
                {item.musical_key || item.bpm ? (
                  <span className="seroma-midi-item-tags mono">
                    {item.musical_key ?? ''}
                    {item.musical_key && item.bpm ? '·' : ''}
                    {item.bpm ? Math.round(item.bpm) : ''}
                  </span>
                ) : null}
              </button>
            ))}
            {hasMoreItems ? (
              <button
                type="button"
                className="seroma-load-more-btn"
                disabled={loadingQuery}
                onClick={() => void queryMidiDb(loadedCount, true)}
              >
                {t.loadMore} (+{Math.min(PAGE_SIZE, totalMatched - loadedCount)})
              </button>
            ) : null}
          </>
        )}
      </div>
    </section>
  );

  const pianoWorkspace = (
    <section className="seroma-panel seroma-panel-surface" aria-label="Piano Roll e pistas MIDI">
      <Toolbar
        left={
          <>
            <IconButton
              variant="midi"
              active={isPlaying}
              disabled={!snapshot}
              onClick={handleTogglePlay}
              label={isPlaying ? t.stop : t.play}
            >
              {isPlaying ? <Square size={13} /> : <Play size={13} />}
            </IconButton>

            <IconButton
              variant="midi"
              active={loopEnabled}
              disabled={!snapshot}
              onClick={handleToggleLoop}
              title={t.loop}
              label={t.loop}
            >
              <Repeat size={13} />
            </IconButton>

            {snapshot ? (
              <Badge tone="midi" mono>
                {Math.round(snapshot.document.bpm)} BPM
              </Badge>
            ) : null}

            <IconButton
              disabled={!snapshot}
              title="Transpor -1 semitom"
              onClick={() =>
                void applyLiveEdit(
                  ipcClient.transposeMidi(
                    activeTrack?.index ?? null,
                    selectedNoteIds.length ? selectedNoteIds : null,
                    -1,
                  ),
                )
              }
              label="-1st"
            >
              <ArrowDown size={13} />
            </IconButton>
            <IconButton
              disabled={!snapshot}
              title="Transpor +1 semitom"
              onClick={() =>
                void applyLiveEdit(
                  ipcClient.transposeMidi(
                    activeTrack?.index ?? null,
                    selectedNoteIds.length ? selectedNoteIds : null,
                    1,
                  ),
                )
              }
              label="+1st"
            >
              <ArrowUp size={13} />
            </IconButton>

            <select
              className="seroma-select mono"
              value={quantizeGrid}
              onChange={(e) => setQuantizeGrid(e.target.value as QuantizeGrid)}
              aria-label="Grade de quantização"
            >
              {QUANTIZE_OPTIONS.map((q) => (
                <option key={q.id} value={q.id}>
                  Q {q.label}
                </option>
              ))}
            </select>
            <IconButton
              disabled={!snapshot}
              onClick={() =>
                void applyLiveEdit(
                  ipcClient.quantizeMidi(
                    activeTrack?.index ?? null,
                    selectedNoteIds.length ? selectedNoteIds : null,
                    quantizeGrid,
                    1.0,
                  ),
                )
              }
              label={t.quantize}
            />
          </>
        }
        right={
          <>
            <IconButton
              disabled={!snapshot?.can_undo}
              title={t.undo}
              onClick={() => void applyLiveEdit(ipcClient.undoMidi())}
            >
              <Undo2 size={14} />
            </IconButton>
            <IconButton
              disabled={!snapshot?.can_redo}
              title={t.redo}
              onClick={() => void applyLiveEdit(ipcClient.redoMidi())}
            >
              <Redo2 size={14} />
            </IconButton>
            <IconButton
              variant="midi"
              disabled={!snapshot}
              title="Clique, segure e arraste para a DAW"
              onMouseDown={(e) => startMidiDragListener(e)}
              onDragStart={(e) => e.preventDefault()}
              label={t.dragDaw}
            >
              <GripVertical size={14} />
            </IconButton>
            <IconButton
              active={!!snapshot?.dirty}
              disabled={!snapshot}
              onClick={() => void handleSaveVersion()}
              label={t.saveVersion}
            >
              <Save size={14} />
            </IconButton>
          </>
        }
      />

      {!snapshot || !activeTrack ? (
        <EmptyState
          icon={<Piano size={28} />}
          title={t.midiExplorerReady}
          description={t.midiEmptyDesc}
        />
      ) : (
        <div className="seroma-midi-workspace">
          <div className="seroma-track-strip" role="list" aria-label="Pistas MIDI">
            {snapshot.document.tracks.map((track) => (
              <div
                key={track.index}
                role="listitem"
                className="seroma-track-chip"
                data-active={track.index === snapshot.active_track_index}
              >
                <button
                  type="button"
                  className="seroma-track-name"
                  onClick={() =>
                    void ipcClient.setMidiActiveTrack(track.index).then((s) => {
                      setSnapshot(s);
                      setSelectedNoteIds([]);
                    })
                  }
                >
                  {track.name}
                </button>
                <select
                  className="seroma-select"
                  value={track.instrument}
                  aria-label={`Instrumento da pista ${track.name}`}
                  onChange={(e) =>
                    void applyLiveEdit(
                      ipcClient.setMidiTrackInstrument(
                        track.index,
                        e.target.value as InternalInstrument,
                      ),
                    )
                  }
                >
                  {INSTRUMENTS.map((inst) => (
                    <option key={inst.id} value={inst.id}>
                      {inst.label}
                    </option>
                  ))}
                </select>
                <IconButton
                  active={track.muted}
                  onClick={() => void applyLiveEdit(ipcClient.toggleMidiMute(track.index))}
                  label="M"
                />
                <IconButton
                  variant="midi"
                  active={track.solo}
                  onClick={() => void applyLiveEdit(ipcClient.toggleMidiSolo(track.index))}
                  label="S"
                />
              </div>
            ))}

            {selectedNoteIds.length > 0 ? (
              <div className="seroma-selection-bar">
                <span className="mono">{selectedNoteIds.length} sel.</span>
                <label className="seroma-vel-label mono">
                  Vel
                  <input
                    type="range"
                    min={1}
                    max={127}
                    value={velocityValue}
                    onChange={(e) => {
                      const v = Number(e.target.value);
                      setVelocityValue(v);
                      void applyLiveEdit(
                        ipcClient.setMidiVelocity(activeTrack.index, selectedNoteIds, v),
                      );
                    }}
                  />
                </label>
                <IconButton
                  title="Remover selecionadas"
                  onClick={() =>
                    void applyLiveEdit(
                      ipcClient.deleteMidiNotes(activeTrack.index, selectedNoteIds),
                    ).then(() => setSelectedNoteIds([]))
                  }
                >
                  <Trash2 size={13} />
                </IconButton>
              </div>
            ) : null}
          </div>

          <PianoRollCanvas
            notes={activeTrack.notes}
            ppqn={snapshot.document.ppqn}
            timeSigNum={snapshot.document.time_sig_num}
            selectedIds={selectedNoteIds}
            playheadTick={playheadTick}
            isPlaying={isPlaying}
            loopEnabled={loopEnabled}
            loopEndTick={loopEndTick}
            onSelectNotes={setSelectedNoteIds}
            onAddNote={(pitch, startTick) =>
              void applyLiveEdit(
                ipcClient.addMidiNote(
                  activeTrack.index,
                  pitch,
                  startTick,
                  Math.max(60, Math.round(snapshot.document.ppqn / 2)),
                  velocityValue,
                ),
              )
            }
            onPreviewPitch={(pitch) =>
              void ipcClient.previewMidiNote(pitch, velocityValue, activeTrack.instrument)
            }
            onSeekTick={handleSeekTick}
          />
        </div>
      )}
    </section>
  );

  const rightWorkspace = (
    <ResizableSplitPane
      direction="horizontal"
      size={listWidth}
      minSize={220}
      maxSize={460}
      onSizeChange={setListWidth}
      first={midiListPane}
      second={pianoWorkspace}
    />
  );

  return (
    <ResizableSplitPane
      direction="horizontal"
      size={sidebarWidth}
      minSize={180}
      maxSize={460}
      onSizeChange={(midi_sidebar_width) => updateLayout({ midi_sidebar_width })}
      first={sidebar}
      second={rightWorkspace}
    />
  );
}
