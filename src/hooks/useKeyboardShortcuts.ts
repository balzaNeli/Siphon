import { useEffect } from "react";

import { ipc } from "../lib/ipc";
import { useDownloadsStore } from "../stores/downloads";

interface ShortcutOptions {
  onAddUrl: () => void;
  onDelete: (id: string) => void;
  enabled?: boolean;
}

function isEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) {
    return false;
  }
  const tag = target.tagName.toLowerCase();
  return (
    tag === "input" ||
    tag === "textarea" ||
    tag === "select" ||
    target.isContentEditable
  );
}

export function useKeyboardShortcuts({
  onAddUrl,
  onDelete,
  enabled = true,
}: ShortcutOptions): void {
  useEffect(() => {
    if (!enabled) {
      return;
    }
    const handler = (event: KeyboardEvent) => {
      if (isEditableTarget(event.target)) {
        return;
      }
      const state = useDownloadsStore.getState();
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "v") {
        event.preventDefault();
        onAddUrl();
        return;
      }
      if (event.key === " ") {
        const download = state.selectedId
          ? state.items[state.selectedId]
          : undefined;
        if (!download) {
          return;
        }
        event.preventDefault();
        if (download.state === "paused" || download.state === "queued") {
          void ipc.resume(download.id);
        } else {
          void ipc.pause(download.id);
        }
        return;
      }
      if (event.key === "Delete" && state.selectedId) {
        onDelete(state.selectedId);
        return;
      }
      if (event.key === "ArrowDown") {
        event.preventDefault();
        state.selectNext();
        return;
      }
      if (event.key === "ArrowUp") {
        event.preventDefault();
        state.selectPrevious();
      }
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, [enabled, onAddUrl, onDelete]);
}
