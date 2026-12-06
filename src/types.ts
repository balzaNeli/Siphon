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
}

export interface SettingsPatch {
  downloadDir?: string;
  maxActiveDownloads?: number;
  connectionsPerDownload?: number;
  globalSpeedLimit?: number | null;
  clipboardMonitoring?: boolean;
  verifyHashByDefault?: boolean;
  openFolderOnComplete?: boolean;
}

export interface AddOptions {
  destinationDir?: string;
  expectedHash?: string;
  hashAlgo?: "sha256" | "md5";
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
  | null;
