import { useDownloadsStore } from "./downloads";
import type { DownloadView, TelemetryBatch } from "../types";

function downloadFixture(overrides: Partial<DownloadView> = {}): DownloadView {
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
    createdAt: 1,
    ...overrides,
  };
}

it("merges telemetry into the downloads store", () => {
  useDownloadsStore.setState({ items: { d1: downloadFixture() }, order: ["d1"] });
  const batch: TelemetryBatch = {
    downloads: [
      {
        id: "d1",
        state: "downloading",
        downloadedBytes: 500,
        totalBytes: 1000,
        speedBps: 250,
        etaSeconds: 2,
        activeConnections: 2,
      },
    ],
    totals: { downBps: 250, upBps: 0, activeConnections: 2 },
  };

  useDownloadsStore.getState().applyTelemetry(batch);

  expect(useDownloadsStore.getState().items["d1"]?.downloadedBytes).toBe(500);
  expect(useDownloadsStore.getState().totals.downBps).toBe(250);
});
