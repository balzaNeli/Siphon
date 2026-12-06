import { useEffect } from "react";

import { formatBytes, formatEta, formatSpeed } from "../../lib/format";
import { ipc } from "../../lib/ipc";
import { useDownloadsStore } from "../../stores/downloads";
import { ChunkMap } from "../queue/ChunkMap";
import { Button } from "../ui/Button";
import type { ChunkView } from "../../types";

const EMPTY_CHUNKS: ChunkView[] = [];

export function InspectorDrawer() {
  const selectedId = useDownloadsStore((state) => state.selectedId);
  const download = useDownloadsStore((state) =>
    selectedId ? state.items[selectedId] : undefined,
  );
  const storedChunks = useDownloadsStore((state) =>
    selectedId ? state.chunksById[selectedId] : undefined,
  );
  const chunks = storedChunks ?? EMPTY_CHUNKS;
  const setChunks = useDownloadsStore((state) => state.setChunks);

  useEffect(() => {
    if (!selectedId) {
      return;
    }
    let cancelled = false;
    ipc
      .chunks(selectedId)
      .then((result) => {
        if (!cancelled) {
          setChunks(selectedId, result);
        }
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [selectedId, setChunks]);

  if (!selectedId || !download) {
    return null;
  }

  return (
    <aside className="inspector" data-testid="inspector-drawer" aria-label="Detalhes do download">
      <header className="inspector__header">
        <h2 className="inspector__title">{download.filename}</h2>
        <Button
          variant="ghost"
          aria-label="Fechar detalhes"
          onClick={() => useDownloadsStore.getState().select(null)}
        >
          <svg width="12" height="12" viewBox="0 0 16 16" aria-hidden="true">
            <path
              d="M3.7 2.3 8 6.6l4.3-4.3 1.4 1.4L9.4 8l4.3 4.3-1.4 1.4L8 9.4l-4.3 4.3-1.4-1.4L6.6 8 2.3 3.7z"
              fill="currentColor"
            />
          </svg>
        </Button>
      </header>

      <dl className="inspector__grid telemetry">
        <div>
          <dt>URL</dt>
          <dd className="inspector__url">{download.url}</dd>
        </div>
        <div>
          <dt>Host</dt>
          <dd>{download.host}</dd>
        </div>
        <div>
          <dt>Tamanho</dt>
          <dd>{download.totalBytes ? formatBytes(download.totalBytes) : "?"}</dd>
        </div>
        <div>
          <dt>Baixado</dt>
          <dd>{formatBytes(download.downloadedBytes)}</dd>
        </div>
        <div>
          <dt>Conexões</dt>
          <dd>{download.activeConnections}</dd>
        </div>
        <div>
          <dt>Velocidade</dt>
          <dd>{formatSpeed(download.speedBps)}</dd>
        </div>
        <div>
          <dt>ETA</dt>
          <dd>{download.etaSeconds != null ? formatEta(download.etaSeconds) : "—"}</dd>
        </div>
        <div>
          <dt>Hash</dt>
          <dd>{download.hashStatus}</dd>
        </div>
      </dl>

      <section className="inspector__section">
        <h3 className="inspector__section-title">Chunks</h3>
        <ChunkMap chunks={chunks} />
      </section>

      <div className="inspector__actions">
        <Button variant="secondary" onClick={() => void ipc.openFile(download.id)}>
          Abrir arquivo
        </Button>
        <Button variant="secondary" onClick={() => void ipc.reveal(download.id)}>
          Abrir pasta
        </Button>
      </div>
    </aside>
  );
}
