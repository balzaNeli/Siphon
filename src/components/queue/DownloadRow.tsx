import { useChunks } from "../../hooks/useChunks";
import {
  formatBytes,
  formatEta,
  formatPercent,
  formatSpeed,
  progressPercent,
} from "../../lib/format";
import { PROTOCOL_BADGES } from "../../lib/sources";
import { useDownloadsStore } from "../../stores/downloads";
import type { ChunkView, DownloadState, DownloadView } from "../../types";
import { ChunkMap } from "./ChunkMap";
import { DownloadActions } from "./DownloadActions";

const STATE_LABELS: Record<DownloadState, string> = {
  queued: "Na fila",
  probing: "Sondando",
  downloading: "Baixando",
  paused: "Pausado",
  retrying: "Tentando",
  awaitingUrl: "Aguardando URL",
  verifying: "Verificando",
  completed: "Concluído",
  failed: "Falhou",
  cancelled: "Cancelado",
};

const STATE_TONES: Record<
  DownloadState,
  "muted" | "info" | "success" | "warning" | "danger"
> = {
  queued: "muted",
  probing: "info",
  downloading: "info",
  paused: "warning",
  retrying: "warning",
  awaitingUrl: "warning",
  verifying: "info",
  completed: "success",
  failed: "danger",
  cancelled: "muted",
};

const EMPTY_CHUNKS: ChunkView[] = [];

interface DownloadRowProps {
  download: DownloadView;
  selected?: boolean;
  onUpdateUrl?: (id: string) => void;
}

export function DownloadRow({ download, selected = false, onUpdateUrl }: DownloadRowProps) {
  const select = useDownloadsStore((state) => state.select);
  const chunks =
    useDownloadsStore((state) => state.chunksById[download.id]) ?? EMPTY_CHUNKS;
  const isHttp = download.protocol === "http";
  useChunks(download.id, download.state, isHttp);

  const percent = progressPercent(download.downloadedBytes, download.totalBytes);

  return (
    <article
      className={`download-row${selected ? " download-row--selected" : ""}`}
      data-testid="download-row"
      aria-selected={selected}
      onClick={() => select(download.id)}
    >
      <div className="download-row__main">
        <div className="download-row__title">
          <span className="download-row__filename" title={download.filename}>
            {download.filename}
          </span>
          <span className={`protocol-badge protocol-badge--${download.protocol}`}>
            {PROTOCOL_BADGES[download.protocol]}
          </span>
          <span className={`state-badge state-badge--${STATE_TONES[download.state]}`}>
            {STATE_LABELS[download.state]}
          </span>
        </div>
        <div className="download-row__meta telemetry">
          <span>{download.host}</span>
          <span>
            {formatBytes(download.downloadedBytes)} /{" "}
            {download.totalBytes ? formatBytes(download.totalBytes) : "?"}
          </span>
          <span>{formatPercent(download.downloadedBytes, download.totalBytes)}</span>
        </div>
        {download.errorMessage && (
          <p className="download-row__error" title={download.errorMessage}>
            {download.errorMessage}
          </p>
        )}
        <div className="download-row__bars">
          <div className="progress-track" aria-hidden="true">
            <div className="progress-fill" style={{ width: `${percent}%` }} />
          </div>
          {isHttp && <ChunkMap chunks={chunks} className="chunk-map--row" />}
        </div>
      </div>
      <div className="download-row__stats telemetry">
        <span className="download-row__speed">{formatSpeed(download.speedBps)}</span>
        <span className="download-row__eta">
          {download.etaSeconds != null ? formatEta(download.etaSeconds) : "—"}
        </span>
        <span className="download-row__connections">
          {download.activeConnections} conn
        </span>
      </div>
      <DownloadActions download={download} onUpdateUrl={onUpdateUrl} />
    </article>
  );
}
