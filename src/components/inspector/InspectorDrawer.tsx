import { X } from "lucide-react";
import { useState } from "react";

import { useChunks } from "../../hooks/useChunks";
import { formatBytes, formatEta, formatSpeed } from "../../lib/format";
import { runAction } from "../../lib/actions";
import { ipc } from "../../lib/ipc";
import { PROTOCOL_NAMES } from "../../lib/sources";
import { useDownloadsStore } from "../../stores/downloads";
import type { ChunkView } from "../../types";
import { UpdateUrlModal } from "../modals/UpdateUrlModal";
import { ChunkMap } from "../queue/ChunkMap";
import { AttentionBadge } from "../ui/AttentionBadge";
import { Button } from "../ui/Button";
import { CopyButton } from "../ui/CopyButton";

const EMPTY_CHUNKS: ChunkView[] = [];
const CHUNK_LABELS: Record<ChunkView["status"], string> = {
  pending: "Pendente",
  active: "Ativo",
  done: "Concluído",
};
const HASH_LABELS = new Map([
  ["verified", "Verificado"],
  ["mismatch", "Divergente"],
]);

export function InspectorDrawer() {
  const selectedId = useDownloadsStore((state) => state.selectedId);
  const download = useDownloadsStore((state) =>
    selectedId ? state.items[selectedId] : undefined,
  );
  const storedChunks = useDownloadsStore((state) =>
    selectedId ? state.chunksById[selectedId] : undefined,
  );
  const chunks = storedChunks ?? EMPTY_CHUNKS;
  const [updateUrlOpen, setUpdateUrlOpen] = useState(false);

  // Chunks, checksums and URL refreshes only exist for HTTP transfers.
  const isHttp = download?.protocol === "http";
  const chunksFailed = useChunks(selectedId, download?.state ?? "queued", isHttp);

  if (!selectedId || !download) {
    return null;
  }
  const isCompleted = download.state === "completed";
  const algorithm = download.hashAlgo === "md5" ? "MD5" : "SHA-256";
  const canUpdateUrl = isHttp && !isCompleted && download.state !== "cancelled";

  return (
    <aside
      className="inspector"
      data-testid="inspector-drawer"
      aria-label="Detalhes do download"
    >
      <header className="inspector__header">
        <h2 className="inspector__title">{download.filename}</h2>
        <AttentionBadge state={download.state} algorithm={algorithm} />
        <Button
          variant="icon"
          aria-label="Fechar detalhes"
          onClick={() => useDownloadsStore.getState().select(null)}
        >
          <X size={14} strokeWidth={1.7} aria-hidden="true" />
        </Button>
      </header>

      <dl className="inspector__grid telemetry">
        <div>
          <dt>URL</dt>
          <dd className="inspector__url">
            <span className="inspector__value">{download.url}</span>
            <CopyButton value={download.url} label="Copiar URL" />
          </dd>
        </div>
        <div>
          <dt>Protocolo</dt>
          <dd>{PROTOCOL_NAMES[download.protocol]}</dd>
        </div>
        <div>
          <dt>Destino</dt>
          <dd className="inspector__path">
            <span className="inspector__value">{download.dir}</span>
            <CopyButton value={download.dir} label="Copiar caminho" />
          </dd>
        </div>
        <div>
          <dt>Tamanho</dt>
          <dd>{download.totalBytes !== null ? formatBytes(download.totalBytes) : "?"}</dd>
        </div>
        <div>
          <dt>Conexões ativas</dt>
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
        {isHttp && (
          <div>
            <dt>Checksum</dt>
            <dd className="inspector__hash">
              <span className="inspector__value">
                {algorithm} · {download.computedHash ?? HASH_LABELS.get(download.hashStatus) ?? "—"}
              </span>
              {download.computedHash && (
                <CopyButton value={download.computedHash} label="Copiar checksum" />
              )}
            </dd>
          </div>
        )}
      </dl>

      {download.errorMessage && (
        <p className="inspector__error" role="status">
          {download.errorMessage}
        </p>
      )}

      {canUpdateUrl && (
        <div className="inspector__actions">
          <Button variant="secondary" onClick={() => setUpdateUrlOpen(true)}>
            Atualizar URL
          </Button>
        </div>
      )}

      {isHttp && (
        <section className="inspector__section">
          <h3 className="inspector__section-title">Blocos</h3>
          {chunksFailed && (
            <p className="inspector__error" role="status">Não foi possível carregar os blocos.</p>
          )}
          <ChunkMap chunks={chunks} />
          <ul className="inspector__chunks">
            {chunks.map((chunk) => (
              <li
                key={chunk.index}
                className="inspector__chunk telemetry"
                data-testid="chunk-detail"
              >
                <span>#{chunk.index}</span>
                <span>
                  {formatBytes(chunk.start)}–{formatBytes(chunk.end)}
                </span>
                <span>{formatBytes(chunk.downloaded)}</span>
                <span className={`chunk-status chunk-status--${chunk.status}`}>
                  {CHUNK_LABELS[chunk.status]}
                </span>
              </li>
            ))}
          </ul>
        </section>
      )}

      {isCompleted && (
        <div className="inspector__actions">
          <Button
            variant="secondary"
            onClick={() =>
              void runAction("Não foi possível abrir o arquivo", () => ipc.openFile(download.id))
            }
          >
            Abrir arquivo
          </Button>
          <Button
            variant="secondary"
            onClick={() =>
              void runAction("Não foi possível abrir a pasta", () => ipc.reveal(download.id))
            }
          >
            Abrir pasta
          </Button>
        </div>
      )}

      {updateUrlOpen && (
        <UpdateUrlModal downloadId={download.id} onClose={() => setUpdateUrlOpen(false)} />
      )}
    </aside>
  );
}
