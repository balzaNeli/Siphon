import { afterEach, vi } from "vitest";

import { useDownloadsStore, visibleDownloads } from "./downloads";
import { downloadFixture, mockIpc } from "../test/ipc-mock";
import type { TelemetryBatch } from "../types";

afterEach(() => {
  vi.restoreAllMocks();
});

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

it("keeps the state from state events when telemetry disagrees", () => {
  useDownloadsStore.setState({
    items: { d1: downloadFixture({ state: "awaitingUrl" }) },
    order: ["d1"],
  });
  useDownloadsStore.getState().applyTelemetry({
    downloads: [
      {
        id: "d1",
        state: "downloading",
        downloadedBytes: 400,
        totalBytes: 1000,
        speedBps: 900,
        etaSeconds: 1,
        activeConnections: 4,
      },
    ],
    totals: { downBps: 900, upBps: 0, activeConnections: 4 },
  });
  const item = useDownloadsStore.getState().items["d1"];
  expect(item?.state).toBe("awaitingUrl");
  expect(item?.downloadedBytes).toBe(400);
  expect(item?.speedBps).toBe(0);
});

it("records the error of a failed download and clears live numbers", () => {
  useDownloadsStore.setState({
    items: { d1: downloadFixture({ speedBps: 500, activeConnections: 3, etaSeconds: 9 }) },
    order: ["d1"],
  });
  useDownloadsStore
    .getState()
    .applyStateChange({ id: "d1", state: "failed", error: "disco cheio" });
  const item = useDownloadsStore.getState().items["d1"];
  expect(item?.state).toBe("failed");
  expect(item?.errorMessage).toBe("disco cheio");
  expect(item?.speedBps).toBe(0);
  expect(item?.activeConnections).toBe(0);

  useDownloadsStore.getState().applyStateChange({ id: "d1", state: "queued", error: null });
  expect(useDownloadsStore.getState().items["d1"]?.errorMessage).toBeNull();
});

it("toggles, ranges and clears a batch selection", () => {
  seedDownloads();
  useDownloadsStore.getState().toggleSelected("d1");
  useDownloadsStore.getState().toggleSelected("d3");
  expect(useDownloadsStore.getState().selectedIds).toEqual(["d1", "d3"]);

  // The anchor is d3, so the range goes backwards over the visible order.
  useDownloadsStore.getState().selectRange("d2");
  expect(useDownloadsStore.getState().selectedIds).toEqual(["d2", "d3"]);

  useDownloadsStore.getState().clearSelection();
  expect(useDownloadsStore.getState().selectedIds).toEqual([]);
  expect(useDownloadsStore.getState().selectionAnchor).toBeNull();
});

it("selects every visible row and drops the selection when a filter changes", () => {
  seedDownloads();
  useDownloadsStore.getState().selectAllVisible();
  expect(useDownloadsStore.getState().selectedIds).toHaveLength(3);
  useDownloadsStore.getState().setProtocolFilter("http");
  expect(useDownloadsStore.getState().selectedIds).toEqual([]);
});

it("filters by protocol and cycles through the options", () => {
  useDownloadsStore.setState({
    items: {
      h: downloadFixture({ id: "h", protocol: "http" }),
      t: downloadFixture({ id: "t", protocol: "torrent" }),
      m: downloadFixture({ id: "m", protocol: "media" }),
    },
    order: ["h", "t", "m"],
    protocolFilter: null,
  });
  useDownloadsStore.getState().setProtocolFilter("torrent");
  expect(visibleDownloads(useDownloadsStore.getState()).map((d) => d.id)).toEqual(["t"]);

  useDownloadsStore.getState().cycleProtocolFilter(); // torrent -> media
  expect(useDownloadsStore.getState().protocolFilter).toBe("media");
  useDownloadsStore.getState().cycleProtocolFilter(); // media -> null
  expect(useDownloadsStore.getState().protocolFilter).toBeNull();
});

it("reloads the list while keeping cached chunks", async () => {
  const mocks = mockIpc();
  mocks.listDownloads.mockResolvedValue([downloadFixture({ id: "d1", state: "paused" })]);
  useDownloadsStore.setState({
    items: { d1: downloadFixture({ state: "downloading" }) },
    order: ["d1"],
    chunksById: { d1: [] },
  });
  await useDownloadsStore.getState().reload();
  expect(useDownloadsStore.getState().items["d1"]?.state).toBe("paused");
  expect(useDownloadsStore.getState().chunksById["d1"]).toEqual([]);
});
