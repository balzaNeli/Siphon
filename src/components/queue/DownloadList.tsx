import { useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { useShallow } from "zustand/react/shallow";

import { useDownloadsStore, visibleDownloads } from "../../stores/downloads";
import { UpdateUrlModal } from "../modals/UpdateUrlModal";
import { DownloadRow } from "./DownloadRow";
import { EmptyState } from "./EmptyState";

const ROW_HEIGHT = 84;

interface DownloadListProps {
  onAddUrl?: () => void;
}

export function DownloadList({ onAddUrl }: DownloadListProps) {
  const parentRef = useRef<HTMLDivElement>(null);
  const downloads = useDownloadsStore(useShallow(visibleDownloads));
  const selectedId = useDownloadsStore((state) => state.selectedId);
  const [updateUrlId, setUpdateUrlId] = useState<string | null>(null);

  const virtualizer = useVirtualizer({
    count: downloads.length,
    getScrollElement: () => parentRef.current,
    estimateSize: () => ROW_HEIGHT,
    overscan: 8,
  });

  if (downloads.length === 0) {
    return <EmptyState onAddUrl={onAddUrl} />;
  }

  return (
    <>
      <div ref={parentRef} className="download-list" data-testid="download-list">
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
                  selected={selectedId === download.id}
                  onUpdateUrl={setUpdateUrlId}
                />
              </div>
            );
          })}
        </div>
      </div>
      {updateUrlId && (
        <UpdateUrlModal downloadId={updateUrlId} onClose={() => setUpdateUrlId(null)} />
      )}
    </>
  );
}
