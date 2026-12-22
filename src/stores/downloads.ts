import { create } from "zustand";

import { ipc } from "../lib/ipc";
import type {
  AddOptions,
  CategoryFilter,
  ChunkView,
  DownloadState,
  DownloadView,
  Protocol,
  StateEvent,
  StatusFilter,
  TelemetryBatch,
  TelemetryTotals,
} from "../types";

export type ProtocolFilter = Protocol | null;

const PROTOCOL_CYCLE: ProtocolFilter[] = [null, "http", "torrent", "media"];

export interface DownloadsState {
  items: Record<string, DownloadView>;
  chunksById: Record<string, ChunkView[]>;
  order: string[];
  totals: TelemetryTotals;
  statusFilter: StatusFilter;
  categoryFilter: CategoryFilter;
  protocolFilter: ProtocolFilter;
  search: string;
  selectedId: string | null;
  /** Rows selected for batch actions (`Ctrl/Cmd+Click`, `Shift+Click`, `Ctrl/Cmd+A`). */
  selectedIds: string[];
  /** Where a `Shift+Click` range starts. */
  selectionAnchor: string | null;
  /** Dense 36px rows instead of the default card. */
  compact: boolean;
  applyTelemetry: (batch: TelemetryBatch) => void;
  applyStateChange: (event: StateEvent) => void;
  replaceDownloads: (downloads: DownloadView[]) => void;
  reload: () => Promise<void>;
  addDownload: (url: string, options?: AddOptions) => Promise<DownloadView>;
  removeDownload: (id: string) => void;
  setChunks: (id: string, chunks: ChunkView[]) => void;
  setStatusFilter: (filter: StatusFilter) => void;
  setCategoryFilter: (filter: CategoryFilter) => void;
  setProtocolFilter: (filter: ProtocolFilter) => void;
  cycleProtocolFilter: () => void;
  setSearch: (search: string) => void;
  select: (id: string | null) => void;
  selectNext: () => void;
  selectPrevious: () => void;
  toggleSelected: (id: string) => void;
  selectRange: (id: string) => void;
  selectAllVisible: () => void;
  clearSelection: () => void;
  toggleCompact: () => void;
}

const ERROR_STATES = new Set<DownloadState>(["failed", "awaitingUrl"]);

/** Live numbers only make sense while bytes are flowing. */
function liveNumbers(
  state: DownloadState,
  speedBps: number,
  etaSeconds: number | null,
  activeConnections: number,
): Pick<DownloadView, "speedBps" | "etaSeconds" | "activeConnections"> {
  if (state !== "downloading") {
    return { speedBps: 0, etaSeconds: null, activeConnections: 0 };
  }
  return { speedBps, etaSeconds, activeConnections };
}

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
    .filter((download) => !state.protocolFilter || download.protocol === state.protocolFilter)
    .filter(
      (download) =>
        !query ||
        download.filename.toLowerCase().includes(query) ||
        download.host.toLowerCase().includes(query) ||
        download.url.toLowerCase().includes(query),
    )
    .sort((a, b) => b.createdAt - a.createdAt);
}

export const useDownloadsStore = create<DownloadsState>((set, get) => ({
  items: {},
  chunksById: {},
  order: [],
  totals: { downBps: 0, upBps: 0, activeConnections: 0 },
  statusFilter: "all",
  categoryFilter: null,
  protocolFilter: null,
  search: "",
  selectedId: null,
  selectedIds: [],
  selectionAnchor: null,
  compact: false,

  applyTelemetry: (batch) =>
    set((state) => {
      const items = { ...state.items };
      for (const telemetry of batch.downloads) {
        const existing = items[telemetry.id];
        if (!existing) {
          continue;
        }
        // State is owned by `download:state` events; telemetry samples can
        // arrive out of order relative to them, so they only carry numbers.
        items[telemetry.id] = {
          ...existing,
          downloadedBytes: telemetry.downloadedBytes,
          totalBytes: telemetry.totalBytes ?? existing.totalBytes,
          ...liveNumbers(
            existing.state,
            telemetry.speedBps,
            telemetry.etaSeconds,
            telemetry.activeConnections,
          ),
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
      const errorMessage = ERROR_STATES.has(event.state)
        ? (event.error ?? existing.errorMessage)
        : null;
      return {
        items: {
          ...state.items,
          [event.id]: {
            ...existing,
            state: event.state,
            errorMessage,
            ...liveNumbers(
              event.state,
              existing.speedBps,
              existing.etaSeconds,
              existing.activeConnections,
            ),
          },
        },
      };
    }),

  replaceDownloads: (downloads) =>
    set((state) => {
      const items = Object.fromEntries(
        downloads.map((download) => [download.id, download]),
      );
      const chunksById: Record<string, ChunkView[]> = {};
      for (const [id, chunks] of Object.entries(state.chunksById)) {
        if (items[id]) {
          chunksById[id] = chunks;
        }
      }
      return {
        items,
        chunksById,
        order: downloads.map((download) => download.id),
        // A reload can drop rows: never keep selection pointing at ghosts.
        selectedIds: state.selectedIds.filter((id) => items[id]),
        selectedId:
          state.selectedId && items[state.selectedId] ? state.selectedId : null,
      };
    }),

  reload: async () => {
    const downloads = await ipc.listDownloads();
    get().replaceDownloads(downloads);
  },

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
      const chunksById = { ...state.chunksById };
      delete chunksById[id];
      const selectedIds = state.selectedIds.filter((candidate) => candidate !== id);
      return {
        items,
        chunksById,
        order: state.order.filter((candidate) => candidate !== id),
        selectedId: state.selectedId === id ? null : state.selectedId,
        selectedIds,
        selectionAnchor:
          state.selectionAnchor === id
            ? (selectedIds.at(-1) ?? null)
            : state.selectionAnchor,
      };
    }),

  setChunks: (id, chunks) =>
    set((state) => ({ chunksById: { ...state.chunksById, [id]: chunks } })),

  // Filters hide rows: drop a batch selection that would point at invisible items.
  setStatusFilter: (statusFilter) =>
    set({ statusFilter, selectedIds: [], selectionAnchor: null }),
  setCategoryFilter: (categoryFilter) =>
    set({ categoryFilter, selectedIds: [], selectionAnchor: null }),
  setProtocolFilter: (protocolFilter) =>
    set({ protocolFilter, selectedIds: [], selectionAnchor: null }),
  cycleProtocolFilter: () =>
    set((state) => ({
      protocolFilter:
        PROTOCOL_CYCLE[
          (PROTOCOL_CYCLE.indexOf(state.protocolFilter) + 1) % PROTOCOL_CYCLE.length
        ] ?? null,
      selectedIds: [],
      selectionAnchor: null,
    })),
  setSearch: (search) => set({ search, selectedIds: [], selectionAnchor: null }),
  // A plain click selects one row and resets the batch selection.
  select: (selectedId) =>
    set({ selectedId, selectedIds: [], selectionAnchor: selectedId }),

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

  toggleSelected: (id) =>
    set((state) => {
      const exists = state.selectedIds.includes(id);
      return {
        selectedIds: exists
          ? state.selectedIds.filter((candidate) => candidate !== id)
          : [...state.selectedIds, id],
        selectedId: id,
        selectionAnchor: id,
      };
    }),

  selectRange: (id) =>
    set((state) => {
      const visible = visibleDownloads(state).map((download) => download.id);
      const anchor = state.selectionAnchor ?? state.selectedId ?? id;
      const from = visible.indexOf(anchor);
      const to = visible.indexOf(id);
      if (from === -1 || to === -1) {
        return { selectedIds: [id], selectedId: id, selectionAnchor: id };
      }
      const [start, end] = from <= to ? [from, to] : [to, from];
      return {
        selectedIds: visible.slice(start, end + 1),
        selectedId: id,
        selectionAnchor: anchor,
      };
    }),

  selectAllVisible: () =>
    set((state) => ({
      selectedIds: visibleDownloads(state).map((download) => download.id),
    })),

  clearSelection: () => set({ selectedIds: [], selectionAnchor: null }),

  toggleCompact: () => set((state) => ({ compact: !state.compact })),
}));
