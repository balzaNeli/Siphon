import { create } from "zustand";

import { ipc } from "../lib/ipc";
import type {
  AddOptions,
  CategoryFilter,
  ChunkView,
  DownloadState,
  DownloadView,
  StateEvent,
  StatusFilter,
  TelemetryBatch,
  TelemetryTotals,
} from "../types";

export interface DownloadsState {
  items: Record<string, DownloadView>;
  chunksById: Record<string, ChunkView[]>;
  order: string[];
  totals: TelemetryTotals;
  statusFilter: StatusFilter;
  categoryFilter: CategoryFilter;
  search: string;
  selectedId: string | null;
  applyTelemetry: (batch: TelemetryBatch) => void;
  applyStateChange: (event: StateEvent) => void;
  replaceDownloads: (downloads: DownloadView[]) => void;
  addDownload: (url: string, options?: AddOptions) => Promise<DownloadView>;
  removeDownload: (id: string) => void;
  setChunks: (id: string, chunks: ChunkView[]) => void;
  setStatusFilter: (filter: StatusFilter) => void;
  setCategoryFilter: (filter: CategoryFilter) => void;
  setSearch: (search: string) => void;
  select: (id: string | null) => void;
  selectNext: () => void;
  selectPrevious: () => void;
}

const TERMINAL_STATES = new Set<DownloadState>([
  "completed",
  "failed",
  "cancelled",
]);

function matchesStatus(download: DownloadView, filter: StatusFilter): boolean {
  switch (filter) {
    case "active":
      return (
        download.state === "downloading" ||
        download.state === "probing" ||
        download.state === "retrying" ||
        download.state === "awaitingUrl" ||
        download.state === "verifying"
      );
    case "queued":
      return download.state === "queued";
    case "completed":
      return download.state === "completed";
    default:
      return true;
  }
}

export function visibleDownloads(state: DownloadsState): DownloadView[] {
  const query = state.search.trim().toLowerCase();
  return state.order
    .map((id) => state.items[id])
    .filter((download): download is DownloadView => Boolean(download))
    .filter((download) => matchesStatus(download, state.statusFilter))
    .filter((download) => !state.categoryFilter || download.category === state.categoryFilter)
    .filter(
      (download) =>
        !query ||
        download.filename.toLowerCase().includes(query) ||
        download.host.toLowerCase().includes(query) ||
        download.url.toLowerCase().includes(query),
    )
    .sort((a, b) => b.createdAt - a.createdAt);
}

export const useDownloadsStore = create<DownloadsState>((set) => ({
  items: {},
  chunksById: {},
  order: [],
  totals: { downBps: 0, upBps: 0, activeConnections: 0 },
  statusFilter: "all",
  categoryFilter: null,
  search: "",
  selectedId: null,

  applyTelemetry: (batch) =>
    set((state) => {
      const items = { ...state.items };
      for (const telemetry of batch.downloads) {
        const existing = items[telemetry.id];
        if (!existing) {
          continue;
        }
        const state =
          TERMINAL_STATES.has(existing.state) &&
          !TERMINAL_STATES.has(telemetry.state)
            ? existing.state
            : telemetry.state;
        items[telemetry.id] = {
          ...existing,
          state,
          downloadedBytes: telemetry.downloadedBytes,
          totalBytes: telemetry.totalBytes ?? existing.totalBytes,
          speedBps: telemetry.speedBps,
          etaSeconds: telemetry.etaSeconds,
          activeConnections: telemetry.activeConnections,
        };
      }
      return { items, totals: batch.totals };
    }),

  applyStateChange: (event) =>
    set((state) => {
      const existing = state.items[event.id];
      if (!existing) {
        return state;
      }
      return {
        items: { ...state.items, [event.id]: { ...existing, state: event.state } },
      };
    }),

  replaceDownloads: (downloads) =>
    set(() => ({
      items: Object.fromEntries(downloads.map((download) => [download.id, download])),
      order: downloads.map((download) => download.id),
    })),

  addDownload: async (url, options) => {
    const view = options
      ? await ipc.addDownload(url, options)
      : await ipc.addDownload(url);
    set((state) => ({
      items: { ...state.items, [view.id]: view },
      order: state.order.includes(view.id) ? state.order : [view.id, ...state.order],
    }));
    return view;
  },

  removeDownload: (id) =>
    set((state) => {
      const items = { ...state.items };
      delete items[id];
      return {
        items,
        order: state.order.filter((candidate) => candidate !== id),
        selectedId: state.selectedId === id ? null : state.selectedId,
      };
    }),

  setChunks: (id, chunks) =>
    set((state) => ({ chunksById: { ...state.chunksById, [id]: chunks } })),

  setStatusFilter: (statusFilter) => set({ statusFilter }),
  setCategoryFilter: (categoryFilter) => set({ categoryFilter }),
  setSearch: (search) => set({ search }),
  select: (selectedId) => set({ selectedId }),

  selectNext: () =>
    set((state) => {
      const visible = visibleDownloads(state);
      if (visible.length === 0) {
        return { selectedId: null };
      }
      const index = state.selectedId
        ? visible.findIndex((download) => download.id === state.selectedId)
        : -1;
      const next = visible[Math.min(index + 1, visible.length - 1)];
      return { selectedId: next?.id ?? null };
    }),

  selectPrevious: () =>
    set((state) => {
      const visible = visibleDownloads(state);
      if (visible.length === 0) {
        return { selectedId: null };
      }
      const index = state.selectedId
        ? visible.findIndex((download) => download.id === state.selectedId)
        : visible.length;
      const previous = visible[Math.max(0, index - 1)];
      return { selectedId: previous?.id ?? null };
    }),
}));
