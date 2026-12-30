export type DownloadState =
  | "queued"
  | "probing"
  | "downloading"
  | "paused"
  | "retrying"
  | "awaitingUrl"
  | "verifying"
  | "completed"
  | "failed"
  | "cancelled";

export type Protocol = "http" | "torrent" | "media";

/** `auto` lets the backend decide; `media` captures a page's video with yt-dlp. */
export type SourceKind = "auto" | "media";

/** What a media capture produces: video in MP4 or audio in MP3. */
export type MediaFormat = "mp4" | "mp3";

export interface DownloadView {
  id: string;
  filename: string;
  url: string;
  host: string;
  category: string;
  state: DownloadState;
  totalBytes: number | null;
  downloadedBytes: number;
  speedBps: number;
  etaSeconds: number | null;
  activeConnections: number;
  hashStatus: string;
  dir: string;
  computedHash: string | null;
  hashAlgo: string | null;
  errorKind: string | null;
  errorMessage: string | null;
  protocol: Protocol;
  mediaFormat: MediaFormat | null;
  createdAt: number;
}

export interface ChunkView {
  index: number;
  start: number;
  end: number;
  downloaded: number;
  status: "pending" | "active" | "done";
}

export interface DownloadTelemetry {
  id: string;
  state: DownloadState;
  downloadedBytes: number;
  totalBytes: number | null;
  speedBps: number;
  etaSeconds: number | null;
  activeConnections: number;
}

export interface TelemetryTotals {
  downBps: number;
  upBps: number;
  activeConnections: number;
}

export interface TelemetryBatch {
  downloads: DownloadTelemetry[];
  totals: TelemetryTotals;
}

export interface Settings {
  downloadDir: string;
  maxActiveDownloads: number;
  connectionsPerDownload: number;
  globalSpeedLimit: number | null;
  clipboardMonitoring: boolean;
  verifyHashByDefault: boolean;
  openFolderOnComplete: boolean;
  ytDlpPath: string | null;
  ffmpegPath: string | null;
  /** Persisted preference. The torrent engine reads it only at startup. */
  torrentPortForwarding: boolean;
}

export interface SettingsPatch {
  downloadDir?: string;
  maxActiveDownloads?: number;
  connectionsPerDownload?: number;
  globalSpeedLimit?: number | null;
  clipboardMonitoring?: boolean;
  verifyHashByDefault?: boolean;
  openFolderOnComplete?: boolean;
  ytDlpPath?: string | null;
  ffmpegPath?: string | null;
  /** Takes effect after restarting the app. */
  torrentPortForwarding?: boolean;
}

export interface AddOptions {
  destinationDir?: string;
  expectedHash?: string;
  hashAlgo?: "sha256" | "md5";
  kind?: SourceKind;
  mediaFormat?: MediaFormat;
}

export interface ToolInfo {
  path: string;
  version: string | null;
}

export interface ToolStatus {
  ytDlp: ToolInfo | null;
  ffmpeg: ToolInfo | null;
}

export interface StateEvent {
  id: string;
  state: DownloadState;
  error: string | null;
}

export type StatusFilter = "all" | "active" | "queued" | "completed";
export type CategoryFilter =
  | "archives"
  | "media"
  | "software"
  | "documents"
  | "other"
  | "torrents"
  | "streams"
  | null;
