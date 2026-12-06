import { afterEach, vi } from "vitest";

import { useDownloadsStore, visibleDownloads } from "./downloads";
import { mockIpc } from "../test/ipc-mock";
import type { DownloadView, TelemetryBatch } from "../types";

afterEach(() => {
  vi.restoreAllMocks();
});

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

function seedDownloads(): void {
  const items = {
    d1: downloadFixture({ id: "d1", state: "downloading", filename: "alpha.zip", createdAt: 3 }),
    d2: downloadFixture({ id: "d2", state: "downloading", filename: "beta.zip", createdAt: 2 }),
    d3: downloadFixture({ id: "d3", state: "paused", filename: "gamma.zip", createdAt: 1 }),
  };
  useDownloadsStore.setState({
    items,
    order: ["d1", "d2", "d3"],
    statusFilter: "all",
    categoryFilter: null,
    search: "",
    selectedId: null,
  });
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

it("upserts added downloads and removes them", async () => {
  const mocks = mockIpc();
  await useDownloadsStore.getState().addDownload("https://example.com/x.zip");
  expect(useDownloadsStore.getState().items["d1"]).toBeDefined();
  useDownloadsStore.getState().removeDownload("d1");
  expect(useDownloadsStore.getState().items["d1"]).toBeUndefined();
  expect(mocks.addDownload).toHaveBeenCalledWith("https://example.com/x.zip");
});

it("replaces the queue from the backend list", () => {
  useDownloadsStore.getState().replaceDownloads([
    downloadFixture({ id: "x" }),
    downloadFixture({ id: "y" }),
  ]);
  expect(useDownloadsStore.getState().order).toEqual(["x", "y"]);
});

it("does not resurrect a terminal download from stale telemetry", () => {
  useDownloadsStore.setState({
    items: { d1: downloadFixture({ state: "completed" }) },
    order: ["d1"],
  });
  useDownloadsStore.getState().applyTelemetry({
    downloads: [
      {
        id: "d1",
        state: "downloading",
        downloadedBytes: 1000,
        totalBytes: 1000,
        speedBps: 0,
        etaSeconds: null,
        activeConnections: 0,
      },
    ],
    totals: { downBps: 0, upBps: 0, activeConnections: 0 },
  });
  expect(useDownloadsStore.getState().items["d1"]?.state).toBe("completed");
});

it("filters by status and search", () => {
  seedDownloads();
  useDownloadsStore.getState().setStatusFilter("active");
  expect(visibleDownloads(useDownloadsStore.getState())).toHaveLength(2);
  useDownloadsStore.getState().setSearch("beta");
  expect(visibleDownloads(useDownloadsStore.getState())).toHaveLength(1);
});

it("navigates selection with next and previous", () => {
  seedDownloads();
  useDownloadsStore.getState().selectNext();
  expect(useDownloadsStore.getState().selectedId).toBe("d1");
  useDownloadsStore.getState().selectNext();
  expect(useDownloadsStore.getState().selectedId).toBe("d2");
  useDownloadsStore.getState().selectPrevious();
  expect(useDownloadsStore.getState().selectedId).toBe("d1");
});
