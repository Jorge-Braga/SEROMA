import React, { useCallback, useEffect, useState } from 'react';
import {
  ChevronDown,
  ChevronRight,
  ClipboardPaste,
  ExternalLink,
  Folder,
  FolderOpen,
  HardDrive,
  Pin,
  PinOff,
  Sparkles,
} from 'lucide-react';
import { ipcClient } from '../ipc/client';
import { FsEntry } from '../ipc/types';
import { useI18n } from '../i18n/useI18n';

interface FileSystemTreeProps {
  pinnedRoots: string[];
  selectedPath: string | null;
  hasClipboardFiles?: boolean;
  onSelectFolder: (path: string) => void;
  onPinRoot: (path: string) => void;
  onUnpinRoot: (path: string) => void;
  onRecursiveIndex?: (path: string) => void;
  onPasteIntoFolder?: (destFolder: string) => void;
}

function basename(path: string): string {
  const clean = path.replace(/[\\/]+$/, '');
  const parts = clean.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

export function FileSystemTree({
  pinnedRoots,
  selectedPath,
  hasClipboardFiles = false,
  onSelectFolder,
  onPinRoot,
  onUnpinRoot,
  onRecursiveIndex,
  onPasteIntoFolder,
}: FileSystemTreeProps) {
  const { t } = useI18n();
  const [systemRoots, setSystemRoots] = useState<FsEntry[]>([]);
  const [expanded, setExpanded] = useState<Record<string, boolean>>({});
  const [childrenMap, setChildrenMap] = useState<Record<string, FsEntry[]>>({});
  const [loadingMap, setLoadingMap] = useState<Record<string, boolean>>({});

  useEffect(() => {
    let active = true;
    void ipcClient
      .listSystemRoots()
      .then((roots) => {
        if (active) setSystemRoots(roots);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, []);

  const toggleExpand = useCallback(
    async (path: string) => {
      const nextOpen = !expanded[path];
      setExpanded((prev) => ({ ...prev, [path]: nextOpen }));

      if (nextOpen && !childrenMap[path]) {
        setLoadingMap((prev) => ({ ...prev, [path]: true }));
        try {
          const kids = await ipcClient.listDirChildren(path);
          setChildrenMap((prev) => ({ ...prev, [path]: kids }));
        } catch {
          setChildrenMap((prev) => ({ ...prev, [path]: [] }));
        } finally {
          setLoadingMap((prev) => ({ ...prev, [path]: false }));
        }
      }
    },
    [childrenMap, expanded],
  );

  const renderNode = (
    entry: FsEntry,
    depth: number,
    isPinnedSection: boolean,
  ): React.ReactNode => {
    const isOpen = !!expanded[entry.path];
    const isSelected = selectedPath === entry.path;
    const isPinned = pinnedRoots.includes(entry.path);
    const kids = childrenMap[entry.path] ?? [];
    const isLoading = !!loadingMap[entry.path];

    const icon =
      entry.kind === 'drive' ? (
        <HardDrive size={13} />
      ) : isOpen ? (
        <FolderOpen size={13} />
      ) : (
        <Folder size={13} />
      );

    return (
      <div key={`${isPinnedSection ? 'pin' : 'sys'}:${entry.path}`}>
        <div
          className="seroma-tree-row"
          data-selected={isSelected}
          style={{ paddingLeft: `${depth * 14 + 4}px` }}
          onMouseDown={(e) => {
            // Clique no scroll (botao do meio do mouse) cola os arquivos copiados nesta pasta/HD
            if (e.button === 1 && hasClipboardFiles && onPasteIntoFolder) {
              e.preventDefault();
              e.stopPropagation();
              onPasteIntoFolder(entry.path);
            }
          }}
          onAuxClick={(e) => {
            if (e.button === 1) {
              e.preventDefault();
            }
          }}
        >
          <button
            type="button"
            className="seroma-tree-chevron"
            aria-label={isOpen ? `Recolher ${entry.name}` : `Expandir ${entry.name}`}
            onClick={() => void toggleExpand(entry.path)}
          >
            {entry.has_children ? (
              isOpen ? (
                <ChevronDown size={12} />
              ) : (
                <ChevronRight size={12} />
              )
            ) : (
              <span className="seroma-tree-spacer" />
            )}
          </button>

          <button
            type="button"
            className="seroma-tree-label"
            title={entry.path}
            onClick={() => {
              onSelectFolder(entry.path);
              if (!isOpen && entry.has_children) {
                void toggleExpand(entry.path);
              }
            }}
          >
            {icon}
            <span className="seroma-truncate">{entry.name}</span>
          </button>

          <div className="seroma-tree-actions">
            {hasClipboardFiles && onPasteIntoFolder ? (
              <button
                type="button"
                className="seroma-tree-action-btn"
                title="Colar sample(s) copiado(s) nesta pasta (ou clique no scroll)"
                onClick={(e) => {
                  e.stopPropagation();
                  onPasteIntoFolder(entry.path);
                }}
              >
                <ClipboardPaste size={11} />
              </button>
            ) : null}

            <button
              type="button"
              className="seroma-tree-action-btn"
              title="Abrir pasta no Windows Explorer"
              onClick={(e) => {
                e.stopPropagation();
                void ipcClient.revealInExplorer(entry.path);
              }}
            >
              <ExternalLink size={11} />
            </button>

            {onRecursiveIndex ? (
              <button
                type="button"
                className="seroma-tree-action-btn"
                title="Indexar subpastas para busca global"
                onClick={(e) => {
                  e.stopPropagation();
                  onRecursiveIndex(entry.path);
                }}
              >
                <Sparkles size={11} />
              </button>
            ) : null}

            {isPinned ? (
              <button
                type="button"
                className="seroma-tree-action-btn"
                title="Desafixar raiz"
                onClick={(e) => {
                  e.stopPropagation();
                  onUnpinRoot(entry.path);
                }}
              >
                <PinOff size={11} />
              </button>
            ) : (
              <button
                type="button"
                className="seroma-tree-action-btn"
                title="Fixar como raiz favorita"
                onClick={(e) => {
                  e.stopPropagation();
                  onPinRoot(entry.path);
                }}
              >
                <Pin size={11} />
              </button>
            )}
          </div>
        </div>

        {isOpen ? (
          isLoading ? (
            <div
              className="seroma-tree-loading"
              style={{ paddingLeft: `${(depth + 1) * 14 + 20}px` }}
            >
              Carregando...
            </div>
          ) : (
            kids.map((child) => renderNode(child, depth + 1, isPinnedSection))
          )
        ) : null}
      </div>
    );
  };

  const drives = systemRoots.filter((r) => r.kind === 'drive');
  const quickAccess = systemRoots.filter((r) => r.kind === 'quick_access');

  return (
    <div className="seroma-fs-tree" role="tree" aria-label="Árvore de diretórios e raízes">
      {pinnedRoots.length > 0 ? (
        <>
          <div className="seroma-section-label">{t.pinnedRoots}</div>
          {pinnedRoots.map((rootPath) =>
            renderNode(
              {
                path: rootPath,
                name: basename(rootPath),
                kind: 'pinned_root',
                has_children: true,
              },
              0,
              true,
            ),
          )}
        </>
      ) : null}

      {quickAccess.length > 0 ? (
        <>
          <div className="seroma-section-label">{t.quickAccess}</div>
          {quickAccess.map((entry) => renderNode(entry, 0, false))}
        </>
      ) : null}

      <div className="seroma-section-label">{t.computerRoots}</div>
      {drives.length === 0 ? (
        <div className="seroma-tree-loading">Unidades disponíveis no app desktop</div>
      ) : (
        drives.map((entry) => renderNode(entry, 0, false))
      )}
    </div>
  );
}
