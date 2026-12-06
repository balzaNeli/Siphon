import {
  formatBytes,
  formatEta,
  formatPercent,
  formatSpeed,
  progressPercent,
} from "../../lib/format";
import { useDownloadsStore } from "../../stores/downloads";
import type { DownloadState, DownloadView } from "../../types";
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

interface DownloadRowProps {
  download: DownloadView;
  selected?: boolean;
  onUpdateUrl?: (id: string) => void;
}

export function DownloadRow({ download, selected = false, onUpdateUrl }: DownloadRowProps) {
  const percent = progressPercent(download.downloadedBytes, download.totalBytes);
  const select = useDownloadsStore((state) => state.select);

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
          <span className="badge">HTTP</span>
          <span className={`state-label state-label--${download.state}`}>
            {STATE_LABELS[download.state]}
          </span>
        </div>
        <div className="download-row__meta">
          <span>{download.host}</span>
          <span className="telemetry">
            {formatBytes(download.downloadedBytes)} /{" "}
            {download.totalBytes ? formatBytes(download.totalBytes) : "?"}
          </span>
          <span className="telemetry">{formatPercent(download.downloadedBytes, download.totalBytes)}</span>
        </div>
        <div className="progress-track" aria-hidden="true">
          <div className="progress-fill" style={{ width: `${percent}%` }} />
        </div>
      </div>
      <div className="download-row__stats telemetry">
        <span className="download-row__speed">{formatSpeed(download.speedBps)}</span>
        <span className="download-row__eta">
          {download.etaSeconds != null ? formatEta(download.etaSeconds) : "—"}
        </span>
        <span className="download-row__connections">{download.activeConnections} conn</span>
      </div>
      <DownloadActions download={download} onUpdateUrl={onUpdateUrl} />
    </article>
  );
}
