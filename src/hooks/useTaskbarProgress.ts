import { getCurrentWindow, ProgressBarStatus } from "@tauri-apps/api/window";
import { useEffect } from "react";

import { ACTIVE_STATES } from "../lib/download-state";
import { isTauri } from "../lib/env";
import { useDownloadsStore } from "../stores/downloads";
import type { DownloadView } from "../types";

function taskbarProgress(items: Record<string, DownloadView>): number | null {
  const active = Object.values(items).filter(
    (download) =>
      ACTIVE_STATES.has(download.state) &&
      download.totalBytes !== null &&
      download.totalBytes > 0,
  );
  if (active.length === 0) {
    return null;
  }
  const average =
    active.reduce(
      (sum, download) =>
        sum + Math.min(1, download.downloadedBytes / (download.totalBytes ?? 1)),
      0,
    ) / active.length;
  return Math.round(average * 100);
}

/**
 * Mirrors the average progress of the active downloads on the taskbar/dock
 * icon, clearing the indicator as soon as the queue goes idle.
 *
 * Subscribes through the zustand store instead of a React selector: telemetry
 * arrives several times per second and must not re-render the whole app.
 */
export function useTaskbarProgress(): void {
  useEffect(() => {
    if (!isTauri()) {
      return;
    }
    let last: number | null = null;
    const apply = (items: Record<string, DownloadView>) => {
      const progress = taskbarProgress(items);
      if (progress === last) {
        return;
      }
      last = progress;
      const window = getCurrentWindow();
      const request =
        progress === null
          ? window.setProgressBar({ status: ProgressBarStatus.None })
          : window.setProgressBar({
              status: ProgressBarStatus.Normal,
              progress,
            });
      // A missing capability must not become an unhandled rejection.
      void request.catch(() => {});
    };
    apply(useDownloadsStore.getState().items);
    return useDownloadsStore.subscribe((state) => apply(state.items));
  }, []);
}
