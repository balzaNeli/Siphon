import { useVirtualizer } from "@tanstack/react-virtual";
import type { MouseEvent } from "react";
import { useEffect, useRef, useState } from "react";
import { useShallow } from "zustand/react/shallow";

import { useDownloadsStore, visibleDownloads } from "../../stores/downloads";
import { UpdateUrlModal } from "../modals/UpdateUrlModal";
import { BatchBar } from "./BatchBar";
import { DownloadRow } from "./DownloadRow";
import { EmptyState } from "./EmptyState";

const TABLE_ROW_HEIGHT = 56;
const COMPACT_ROW_HEIGHT = 36;

interface DownloadListProps {
  onSources?: (sources: string[]) => void;
  onAddUrl?: () => void;
  onRemoveRequest?: (id: string) => void;
}

export function DownloadList({ onAddUrl, onRemoveRequest, onSources }: DownloadListProps) {
  const parentRef = useRef<HTMLDivElement>(null);
  const downloads = useDownloadsStore(useShallow(visibleDownloads));
  const selectedId = useDownloadsStore((state) => state.selectedId);
  const selectedIds = useDownloadsStore((state) => state.selectedIds);
  const compact = useDownloadsStore((state) => state.compact);
  const [updateUrlId, setUpdateUrlId] = useState<string | null>(null);
  const rowHeight = compact ? COMPACT_ROW_HEIGHT : TABLE_ROW_HEIGHT;

  const virtualizer = useVirtualizer({
    count: downloads.length,
    getScrollElement: () => parentRef.current,
    estimateSize: () => rowHeight,
    overscan: compact ? 16 : 8,
  });

  // Row height is not measured from the DOM: reset the cache when density flips.
  useEffect(() => {
    virtualizer.measure();
  }, [compact, virtualizer]);

  const handleRowClick = (id: string, event: MouseEvent<HTMLElement>) => {
    const state = useDownloadsStore.getState();
    if (event.shiftKey) {
      state.selectRange(id);
    } else if (event.ctrlKey || event.metaKey) {
      state.toggleSelected(id);
    } else {
      state.select(id);
    }
  };

  const removeRequest = onRemoveRequest ?? (() => {});

  if (downloads.length === 0) {
    return <EmptyState onAddUrl={onAddUrl} onSources={onSources} />;
  }

  return (
    <>
      {!compact && (
        <div className="table-header" role="row" aria-hidden="true">
          <span>Nome</span>
          <span className="table-header__right">Tamanho</span>
          <span>Status</span>
          <span>Progresso</span>
          <span className="table-header__right">Velocidade</span>
          <span className="table-header__right col-eta">Restante</span>
          <span className="table-header__right col-added">Adicionado</span>
          <span />
        </div>
      )}
      <div
        ref={parentRef}
        className={`download-list${compact ? " download-list--compact" : ""}`}
        data-testid="download-list"
      >
        <div
          className="download-list__inner"
          style={{ height: `${virtualizer.getTotalSize()}px` }}
        >
          {virtualizer.getVirtualItems().map((virtualRow) => {
            const download = downloads[virtualRow.index];
            if (!download) {
              return null;
            }
            return (
              <div
                key={download.id}
                className="download-list__slot"
                style={{
                  height: `${virtualRow.size}px`,
                  transform: `translateY(${virtualRow.start}px)`,
                }}
              >
                <DownloadRow
                  download={download}
                  compact={compact}
                  selected={
                    selectedId === download.id || selectedIds.includes(download.id)
                  }
                  onUpdateUrl={setUpdateUrlId}
                  onRemove={removeRequest}
                  onClick={(event) => handleRowClick(download.id, event)}
                />
              </div>
            );
          })}
        </div>
      </div>
      <BatchBar />
      {updateUrlId && (
        <UpdateUrlModal downloadId={updateUrlId} onClose={() => setUpdateUrlId(null)} />
      )}
    </>
  );
}
