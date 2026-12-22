import type { MouseEvent } from "react";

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
import type { ChunkView, DownloadView } from "../../types";
import { ChunkMap } from "./ChunkMap";
import {
  categoryLabel,
  extensionBadge,
  formatAddedAt,
  STATE_LABELS,
  STATE_TONES,
} from "./download-display";
import { DownloadActions } from "./DownloadActions";
import { DownloadContextMenu } from "./DownloadContextMenu";

const EMPTY_CHUNKS: ChunkView[] = [];

interface DownloadRowProps {
  download: DownloadView;
  selected?: boolean;
  compact?: boolean;
  onUpdateUrl?: (id: string) => void;
  onRemove: (id: string) => void;
  onClick?: (event: MouseEvent<HTMLElement>) => void;
}

export function DownloadRow({
  download,
  selected = false,
  compact = false,
  onUpdateUrl,
  onRemove,
  onClick,
}: DownloadRowProps) {
  const select = useDownloadsStore((state) => state.select);
  const chunks =
    useDownloadsStore((state) => state.chunksById[download.id]) ?? EMPTY_CHUNKS;
  const isHttp = download.protocol === "http";
  // Dense rows do not show the map, so they do not need to poll chunks either.
  useChunks(download.id, download.state, isHttp && !compact);

  const tone = STATE_TONES[download.state];
  const percent = progressPercent(download.downloadedBytes, download.totalBytes);
  const isCompleted = download.state === "completed";
  const isDownloading = download.state === "downloading";
  const handleClick = onClick ?? (() => select(download.id));
  const statusText =
    download.state === "failed" && download.errorMessage
      ? download.errorMessage
      : STATE_LABELS[download.state];
  const progressText = isCompleted
    ? formatBytes(download.totalBytes ?? download.downloadedBytes)
    : `${formatBytes(download.downloadedBytes)} / ${
        download.totalBytes ? formatBytes(download.totalBytes) : "?"
      }`;

  const extClass = [
    "ext-badge",
    isDownloading ? "ext-badge--active" : "",
    download.state === "verifying" ? "ext-badge--verifying" : "",
  ]
    .filter(Boolean)
    .join(" ");

  const row = compact ? (
    <article
      className={`download-row download-row--compact${selected ? " download-row--selected" : ""}`}
      data-testid="download-row"
      aria-selected={selected}
      onClick={handleClick}
    >
      <span className={`state-dot state-dot--${tone}`} aria-hidden="true" />
      <span className="download-row__filename" title={download.filename}>
        {download.filename}
      </span>
      <span className={`protocol-badge protocol-badge--${download.protocol}`}>
        {PROTOCOL_BADGES[download.protocol]}
      </span>
      <span className="download-row__compact-percent telemetry">
        {formatPercent(download.downloadedBytes, download.totalBytes)}
      </span>
      <span className="download-row__compact-speed telemetry">
        {isDownloading ? formatSpeed(download.speedBps) : "—"}
      </span>
      <span className="download-row__compact-state">{STATE_LABELS[download.state]}</span>
      <DownloadActions download={download} onUpdateUrl={onUpdateUrl} />
    </article>
  ) : (
    <article
      className={`download-row${selected ? " download-row--selected" : ""}`}
      data-testid="download-row"
      aria-selected={selected}
      onClick={handleClick}
    >
      <div className="download-row__name-cell">
        <span className={extClass} aria-hidden="true">
          {extensionBadge(download)}
        </span>
        <div className="download-row__name-stack">
          <span className="download-row__filename" title={download.filename}>
            {download.filename}
          </span>
          <span className="download-row__sub">
            <span className="download-row__sub-text">
              {download.host} · {categoryLabel(download.category)}
            </span>
            <span className={`protocol-badge protocol-badge--${download.protocol}`}>
              {PROTOCOL_BADGES[download.protocol]}
            </span>
          </span>
        </div>
      </div>

      <span className="download-row__cell download-row__cell--right telemetry">
        {download.totalBytes ? formatBytes(download.totalBytes) : "—"}
      </span>

      <span
        className={`download-row__status download-row__status--${tone}`}
        title={download.errorMessage ?? STATE_LABELS[download.state]}
      >
        <span className={`state-dot state-dot--${tone}`} aria-hidden="true" />
        <span className="download-row__status-label">{statusText}</span>
      </span>

      <div className="download-row__progress">
        <div className="download-row__progress-meta telemetry">
          <span
            className={`download-row__pct${isCompleted ? " download-row__pct--done" : ""}`}
          >
            {formatPercent(download.downloadedBytes, download.totalBytes)}
          </span>
          <span className="download-row__bytes">{progressText}</span>
        </div>
        <div className="progress-track" aria-hidden="true">
          <div
            className={`progress-fill progress-fill--${tone}`}
            style={{ width: `${percent}%` }}
          />
        </div>
        {isHttp && <ChunkMap chunks={chunks} className="chunk-map--row" />}
      </div>

      <span
        className={`download-row__cell download-row__cell--right telemetry ${
          isDownloading ? "download-row__cell--speed-active" : "download-row__cell--muted"
        }`}
      >
        {isDownloading ? formatSpeed(download.speedBps) : "—"}
      </span>

      <span
        className={`download-row__cell download-row__cell--right telemetry col-eta${
          download.etaSeconds == null ? " download-row__cell--muted" : ""
        }`}
      >
        {download.etaSeconds != null ? formatEta(download.etaSeconds) : "—"}
      </span>

      <span className="download-row__cell download-row__cell--right download-row__cell--added telemetry col-added">
        {formatAddedAt(download.createdAt)}
      </span>

      <DownloadActions download={download} onUpdateUrl={onUpdateUrl} />
    </article>
  );

  return (
    <DownloadContextMenu
      download={download}
      onUpdateUrl={onUpdateUrl}
      onRemove={onRemove}
    >
      {row}
    </DownloadContextMenu>
  );
}
