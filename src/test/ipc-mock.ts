import { vi } from "vitest";

import { ipc } from "../lib/ipc";
import type {
  ChunkView,
  DownloadView,
  Settings,
  TelemetryBatch,
} from "../types";

export function downloadFixture(
  overrides: Partial<DownloadView> = {},
): DownloadView {
  return {
    id: "d1",
    filename: "file.zip",
    url: "https://example.com/file.zip",
    host: "example.com",
    category: "archives",
    state: "downloading",
    totalBytes: 1000,
    downloadedBytes: 0,
    speedBps: 0,
    etaSeconds: null,
    activeConnections: 0,
    hashStatus: "none",
    dir: "C:/Downloads",
    computedHash: null,
    hashAlgo: "sha256",
    errorKind: null,
    errorMessage: null,
    protocol: "http",
    mediaFormat: null,
    createdAt: 1,
    ...overrides,
  };
}

export function settingsFixture(overrides: Partial<Settings> = {}): Settings {
  return {
    downloadDir: "C:/Downloads",
    maxActiveDownloads: 3,
    connectionsPerDownload: 8,
    globalSpeedLimit: null,
    clipboardMonitoring: true,
    verifyHashByDefault: false,
    openFolderOnComplete: true,
    ytDlpPath: null,
    ffmpegPath: null,
    torrentPortForwarding: false,
    ...overrides,
  };
}

export function chunkFixture(overrides: Partial<ChunkView> = {}): ChunkView {
  return {
    index: 0,
    start: 0,
    end: 100,
    downloaded: 0,
    status: "pending",
    ...overrides,
  };
}

export function telemetryBatchFixture(
  overrides: Partial<TelemetryBatch> = {},
): TelemetryBatch {
  return {
    downloads: [],
    totals: { downBps: 0, upBps: 0, activeConnections: 0 },
    ...overrides,
  };
}

export function mockIpc() {
  return {
    listDownloads: vi.spyOn(ipc, "listDownloads").mockResolvedValue([]),
    addDownload: vi.spyOn(ipc, "addDownload").mockResolvedValue(downloadFixture()),
    pause: vi.spyOn(ipc, "pause").mockResolvedValue(undefined),
    resume: vi.spyOn(ipc, "resume").mockResolvedValue(undefined),
    cancel: vi.spyOn(ipc, "cancel").mockResolvedValue(undefined),
    retry: vi.spyOn(ipc, "retry").mockResolvedValue(undefined),
    restart: vi.spyOn(ipc, "restart").mockResolvedValue(undefined),
    updateUrl: vi.spyOn(ipc, "updateUrl").mockResolvedValue(undefined),
    remove: vi.spyOn(ipc, "remove").mockResolvedValue(undefined),
    openFile: vi.spyOn(ipc, "openFile").mockResolvedValue(undefined),
    reveal: vi.spyOn(ipc, "reveal").mockResolvedValue(undefined),
    readTextFile: vi.spyOn(ipc, "readTextFile").mockResolvedValue(""),
    chunks: vi.spyOn(ipc, "chunks").mockResolvedValue([]),
    pauseAll: vi.spyOn(ipc, "pauseAll").mockResolvedValue(undefined),
    resumeAll: vi.spyOn(ipc, "resumeAll").mockResolvedValue(undefined),
    clearFinished: vi.spyOn(ipc, "clearFinished").mockResolvedValue([]),
    getSettings: vi.spyOn(ipc, "getSettings").mockResolvedValue(settingsFixture()),
    saveSettings: vi
      .spyOn(ipc, "saveSettings")
      .mockImplementation(async (patch) => ({
        ...settingsFixture(),
        ...patch,
      }) as Settings),
    onTelemetry: vi.spyOn(ipc, "onTelemetry").mockResolvedValue(() => {}),
    onStateChange: vi.spyOn(ipc, "onStateChange").mockResolvedValue(() => {}),
    onClipboardUrl: vi.spyOn(ipc, "onClipboardUrl").mockResolvedValue(() => {}),
    onResync: vi.spyOn(ipc, "onResync").mockResolvedValue(() => {}),
    toolsStatus: vi.spyOn(ipc, "toolsStatus").mockResolvedValue({
      ytDlp: { path: "/usr/bin/yt-dlp", version: "2026.12.06" },
      ffmpeg: null,
    }),
  };
}
