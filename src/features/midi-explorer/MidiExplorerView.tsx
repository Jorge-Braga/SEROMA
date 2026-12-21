import React, { useCallback, useEffect, useMemo, useState } from 'react';
import {
  ArrowDown,
  ArrowUp,
  FolderPlus,
  FolderSearch,
  GripVertical,
  Layers,
  Music2,
  Piano,
  Play,
  Redo2,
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

const PAGE_SIZE = 200;

export function MidiExplorerView() {
  const { t } = useI18n();
  const sidebarWidth = useSessionStore((s) => s.session.midi_sidebar_width);
  const groupVersions = useSessionStore((s) => s.session.midi_group_versions);
  const updateLayout = useSessionStore((s) => s.updateLayout);
  const showToast = useSessionStore((s) => s.showToast);

  const [pinnedRoots, setPinnedRoots] = useState<string[]>([]);
  const [quickPathInput, setQuickPathInput] = useState('');
  const [selectedFolder, setSelectedFolder] = useState<string | null>(null);
  const [loadingFolder, setLoadingFolder] = useState(false);
  const [groups, setGroups] = useState<MidiVersionGroup[]>([]);
  const [midiSearch, setMidiSearch] = useState('');
  const [visibleLimit, setVisibleLimit] = useState(PAGE_SIZE);
  const [listWidth, setListWidth] = useState(280);
  const [expandedRoots, setExpandedRoots] = useState<Record<string, boolean>>({});
  const [snapshot, setSnapshot] = useState<MidiEditorSnapshot | null>(null);
  const [selectedNoteIds, setSelectedNoteIds] = useState<number[]>([]);
  const [quantizeGrid, setQuantizeGrid] = useState<QuantizeGrid>('sixteenth');
  const [velocityValue, setVelocityValue] = useState(100);
  const [isPlaying, setIsPlaying] = useState(false);

  const activeTrack = snapshot?.document.tracks[snapshot.active_track_index] ?? null;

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

  const handleSelectFolder = useCallback(
    async (folderPath: string, recursive = false) => {
      const cleaned = folderPath.trim().replace(/^"(.*)"$/, '$1');
      if (!cleaned) return;
      setSelectedFolder(cleaned);
      setVisibleLimit(PAGE_SIZE);
      setLoadingFolder(true);
      try {
        const loaded = await ipcClient.browseMidiFolder(cleaned, recursive);
        setGroups(loaded);
      } catch (err) {
        showToast({ message: String(err), tone: 'error' });
      } finally {
        setLoadingFolder(false);
      }
    },
    [showToast],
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
      // segue para navegar mesmo se nao fixar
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
      if (selectedFolder) {
        const refreshed = await ipcClient.browseMidiFolder(selectedFolder, false);
        setGroups(refreshed);
      }
    } catch (err) {
      showToast({ message: String(err), tone: 'error' });
    }
  }, [selectedFolder, showToast]);

  const handleOpenMidi = useCallback(
    async (path: string) => {
      try {
        const snap = await ipcClient.openMidiFile(path);
        setSnapshot(snap);
        setSelectedNoteIds([]);
      } catch (err) {
        showToast({ message: String(err), tone: 'error' });
      }
    },
    [showToast],
  );

  const filteredGroups = useMemo(() => {
    const q = midiSearch.trim().toLowerCase();
    if (!q) return groups;
    return groups.filter(
      (g) =>
        g.root_name.toLowerCase().includes(q) ||
        g.items.some((item) => item.file_name.toLowerCase().includes(q)),
    );
  }, [groups, midiSearch]);

  const flatItems = useMemo(() => {
    const q = midiSearch.trim().toLowerCase();
    const all = groups.flatMap((g) => g.items);
    if (!q) return all;
    return all.filter((item) => item.file_name.toLowerCase().includes(q));
  }, [groups, midiSearch]);

  // Atalhos Ctrl+Z / Ctrl+Y / Ctrl+S / Delete e setas ↑/↓ na lista de MIDIs
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const tag = (event.target as HTMLElement | null)?.tagName;
      if (tag === 'INPUT' || tag === 'SELECT' || tag === 'TEXTAREA') return;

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
        void ipcClient.undoMidi().then(setSnapshot);
      } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'y') {
        event.preventDefault();
        void ipcClient.redoMidi().then(setSnapshot);
      } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 's') {
        event.preventDefault();
        void handleSaveVersion();
      } else if (
        (event.key === 'Delete' || event.key === 'Backspace') &&
        selectedNoteIds.length > 0 &&
        activeTrack
      ) {
        event.preventDefault();
        void ipcClient
          .deleteMidiNotes(activeTrack.index, selectedNoteIds)
          .then((next) => {
            setSnapshot(next);
            setSelectedNoteIds([]);
          });
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [activeTrack, flatItems, handleOpenMidi, handleSaveVersion, selectedNoteIds, snapshot]);

  const handleDragToDaw = async () => {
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
  };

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

  const visibleGroups = filteredGroups.slice(0, visibleLimit);
  const visibleFlat = flatItems.slice(0, visibleLimit);
  const hasMoreItems = groupVersions
    ? filteredGroups.length > visibleLimit
    : flatItems.length > visibleLimit;

  const midiListPane = (
    <section className="seroma-panel seroma-midi-list-pane" aria-label="Lista de arquivos MIDI">
      <Toolbar
        title={`${t.midiFiles} (${flatItems.length})`}
        right={
          <>
            {selectedFolder ? (
              <IconButton
                variant="midi"
                onClick={() => void handleSelectFolder(selectedFolder, true)}
                title={t.searchSubfolders}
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

      <div className="seroma-midi-search-bar">
        <Search size={12} />
        <input
          className="seroma-input"
          placeholder={t.searchMidiPlaceholder}
          value={midiSearch}
          onChange={(e) => {
            setMidiSearch(e.target.value);
            setVisibleLimit(PAGE_SIZE);
          }}
        />
      </div>

      <div className="seroma-midi-list-scroll">
        {loadingFolder ? (
          <div className="seroma-tree-loading">{t.loading}</div>
        ) : groups.length === 0 ? (
          <div className="seroma-midi-empty-list">
            <div className="seroma-tree-loading">
              {selectedFolder ? t.noDirectSamplesTitle : t.midiSelectFolderHint}
            </div>
            {selectedFolder ? (
              <IconButton
                variant="midi"
                onClick={() => void handleSelectFolder(selectedFolder, true)}
                label={t.searchSubfolders}
              >
                <FolderSearch size={13} />
              </IconButton>
            ) : null}
          </div>
        ) : groupVersions ? (
          <>
            {visibleGroups.map((grp) => {
              const expanded = !!expandedRoots[grp.primary_path];
              return (
                <div key={grp.primary_path} className="seroma-midi-group">
                  <button
                    type="button"
                    className="seroma-nav-item"
                    data-active={snapshot?.document.source_path === grp.primary_path}
                    title={grp.primary_path}
                    onClick={() => {
                      void handleOpenMidi(grp.primary_path);
                      if (grp.total_versions > 1) {
                        setExpandedRoots((prev) => ({
                          ...prev,
                          [grp.primary_path]: !expanded,
                        }));
                      }
                    }}
                  >
                    <Music2 size={13} />
                    <span className="seroma-truncate">{grp.root_name}</span>
                    {grp.total_versions > 1 ? (
                      <Badge tone="midi" mono>
                        {grp.total_versions}v
                      </Badge>
                    ) : null}
                  </button>
                  {expanded && grp.total_versions > 1 ? (
                    <div className="seroma-midi-sublist">
                      {grp.items.map((item) => (
                        <button
                          key={item.path}
                          type="button"
                          className="seroma-nav-item"
                          data-active={snapshot?.document.source_path === item.path}
                          onClick={() => void handleOpenMidi(item.path)}
                        >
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
                onClick={() => setVisibleLimit((n) => n + PAGE_SIZE)}
              >
                {t.loadMore} (+{Math.min(PAGE_SIZE, filteredGroups.length - visibleLimit)})
              </button>
            ) : null}
          </>
        ) : (
          <>
            {visibleFlat.map((item) => (
              <button
                key={item.path}
                type="button"
                className="seroma-nav-item"
                data-active={snapshot?.document.source_path === item.path}
                title={item.path}
                onClick={() => void handleOpenMidi(item.path)}
              >
                <Music2 size={13} />
                <span className="seroma-truncate">{item.file_name}</span>
              </button>
            ))}
            {hasMoreItems ? (
              <button
                type="button"
                className="seroma-load-more-btn"
                onClick={() => setVisibleLimit((n) => n + PAGE_SIZE)}
              >
                {t.loadMore} (+{Math.min(PAGE_SIZE, flatItems.length - visibleLimit)})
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
              onClick={() => {
                if (isPlaying) {
                  void ipcClient.stopMidi().then(() => setIsPlaying(false));
                } else {
                  void ipcClient.playMidi(true).then(() => setIsPlaying(true));
                }
              }}
              label={isPlaying ? t.stop : t.play}
            >
              {isPlaying ? <Square size={13} /> : <Play size={13} />}
            </IconButton>

            <IconButton
              disabled={!snapshot}
              title="Transpor -1 semitom"
              onClick={() =>
                void ipcClient
                  .transposeMidi(
                    activeTrack?.index ?? null,
                    selectedNoteIds.length ? selectedNoteIds : null,
                    -1,
                  )
                  .then(setSnapshot)
              }
              label="-1st"
            >
              <ArrowDown size={13} />
            </IconButton>
            <IconButton
              disabled={!snapshot}
              title="Transpor +1 semitom"
              onClick={() =>
                void ipcClient
                  .transposeMidi(
                    activeTrack?.index ?? null,
                    selectedNoteIds.length ? selectedNoteIds : null,
                    1,
                  )
                  .then(setSnapshot)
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
                void ipcClient
                  .quantizeMidi(
                    activeTrack?.index ?? null,
                    selectedNoteIds.length ? selectedNoteIds : null,
                    quantizeGrid,
                    1.0,
                  )
                  .then(setSnapshot)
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
              onClick={() => void ipcClient.undoMidi().then(setSnapshot)}
            >
              <Undo2 size={14} />
            </IconButton>
            <IconButton
              disabled={!snapshot?.can_redo}
              title={t.redo}
              onClick={() => void ipcClient.redoMidi().then(setSnapshot)}
            >
              <Redo2 size={14} />
            </IconButton>
            <IconButton
              variant="midi"
              disabled={!snapshot}
              onMouseDown={(e) => {
                if (e.button !== 0) return;
                e.preventDefault();
                void handleDragToDaw();
              }}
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
                    void ipcClient
                      .setMidiTrackInstrument(
                        track.index,
                        e.target.value as InternalInstrument,
                      )
                      .then(setSnapshot)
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
                  onClick={() => void ipcClient.toggleMidiMute(track.index).then(setSnapshot)}
                  label="M"
                />
                <IconButton
                  variant="midi"
                  active={track.solo}
                  onClick={() => void ipcClient.toggleMidiSolo(track.index).then(setSnapshot)}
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
                      void ipcClient
                        .setMidiVelocity(activeTrack.index, selectedNoteIds, v)
                        .then(setSnapshot);
                    }}
                  />
                </label>
                <IconButton
                  title="Remover selecionadas"
                  onClick={() =>
                    void ipcClient
                      .deleteMidiNotes(activeTrack.index, selectedNoteIds)
                      .then((s) => {
                        setSnapshot(s);
                        setSelectedNoteIds([]);
                      })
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
            selectedIds={selectedNoteIds}
            onSelectNotes={setSelectedNoteIds}
            onAddNote={(pitch, startTick) =>
              void ipcClient
                .addMidiNote(
                  activeTrack.index,
                  pitch,
                  startTick,
                  Math.max(60, Math.round(snapshot.document.ppqn / 2)),
                  velocityValue,
                )
                .then(setSnapshot)
            }
            onPreviewPitch={(pitch) =>
              void ipcClient.previewMidiNote(pitch, velocityValue, activeTrack.instrument)
            }
          />
        </div>
      )}
    </section>
  );

  const rightWorkspace = (
    <ResizableSplitPane
      direction="horizontal"
      size={listWidth}
      minSize={200}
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
