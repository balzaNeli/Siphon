import { create } from "zustand";

import type {
  CategoryFilter,
  DownloadView,
  StateEvent,
  StatusFilter,
  TelemetryBatch,
  TelemetryTotals,
} from "../types";

interface DownloadsState {
  items: Record<string, DownloadView>;
  order: string[];
  totals: TelemetryTotals;
  statusFilter: StatusFilter;
  categoryFilter: CategoryFilter;
  search: string;
  selectedId: string | null;
  applyTelemetry: (batch: TelemetryBatch) => void;
  applyStateChange: (event: StateEvent) => void;
  setStatusFilter: (filter: StatusFilter) => void;
  setCategoryFilter: (filter: CategoryFilter) => void;
  setSearch: (search: string) => void;
  select: (id: string | null) => void;
}

export const useDownloadsStore = create<DownloadsState>((set) => ({
  items: {},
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
        items[telemetry.id] = {
          ...existing,
          state: telemetry.state,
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

  setStatusFilter: (statusFilter) => set({ statusFilter }),
  setCategoryFilter: (categoryFilter) => set({ categoryFilter }),
  setSearch: (search) => set({ search }),
  select: (selectedId) => set({ selectedId }),
}));
