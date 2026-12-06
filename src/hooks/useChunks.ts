import { useEffect } from "react";

import { ipc } from "../lib/ipc";
import { useDownloadsStore } from "../stores/downloads";
import type { DownloadState } from "../types";

const ACTIVE_STATES = new Set<DownloadState>([
  "downloading",
  "probing",
  "retrying",
  "awaitingUrl",
  "verifying",
]);
const REFRESH_MS = 2000;

/// Loads a download's chunk map into the shared cache and refreshes it while active.
/// Only HTTP downloads have chunks: pass `enabled = false` for torrents and captures.
export function useChunks(id: string | null, state: DownloadState, enabled = true): void {
  const setChunks = useDownloadsStore((store) => store.setChunks);

  useEffect(() => {
    if (!id || !enabled) {
      return;
    }
    let cancelled = false;
    const load = () => {
      ipc
        .chunks(id)
        .then((chunks) => {
          if (!cancelled) {
            setChunks(id, chunks);
          }
        })
        .catch((error: unknown) => {
          // Polling retries on the next tick; log instead of dropping the error.
          console.warn(`failed to load chunks for ${id}`, error);
        });
    };
    load();
    const timer = ACTIVE_STATES.has(state) ? setInterval(load, REFRESH_MS) : undefined;
    return () => {
      cancelled = true;
      if (timer) {
        clearInterval(timer);
      }
    };
  }, [id, state, enabled, setChunks]);
}
