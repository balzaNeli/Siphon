import { useEffect, useState } from "react";

import { ACTIVE_STATES } from "../lib/download-state";
import { ipc } from "../lib/ipc";
import { useDownloadsStore } from "../stores/downloads";
import type { DownloadState } from "../types";

const REFRESH_MS = 2000;
const requests = new Map<string, ReturnType<typeof ipc.chunks>>();

// A visible row and its inspector read the same snapshot. State transitions need a fresh one.
function loadSnapshot(id: string, state: DownloadState) {
  const key = `${id}:${state}`;
  const pending = requests.get(key);
  if (pending) return pending;
  const request = ipc.chunks(id).finally(() => requests.delete(key));
  requests.set(key, request);
  return request;
}

/// Loads a download's chunk map into the shared cache and refreshes it while active.
/// Only HTTP downloads have chunks: pass `enabled = false` for torrents and captures.
export function useChunks(id: string | null, state: DownloadState, enabled = true): boolean {
  const setChunks = useDownloadsStore((store) => store.setChunks);
  const [failedId, setFailedId] = useState<string | null>(null);

  useEffect(() => {
    if (!id || !enabled) {
      return;
    }
    let cancelled = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const load = async () => {
      try {
        const chunks = await loadSnapshot(id, state);
        if (cancelled) return;
        setChunks(id, chunks);
        setFailedId(null);
      } catch {
        if (cancelled) return;
        setFailedId(id);
      }
      if (ACTIVE_STATES.has(state)) timer = setTimeout(load, REFRESH_MS);
    };
    void load();
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [id, state, enabled, setChunks]);
  return enabled && id !== null && failedId === id;
}
