import { useEffect } from "react";

import { runAction } from "../lib/actions";
import { PAUSABLE_STATES } from "../lib/download-state";
import { ipc } from "../lib/ipc";
import { useDownloadsStore } from "../stores/downloads";

interface ShortcutOptions {
  onAddUrl: () => void;
  onDelete: (id: string) => void;
  onCommandPalette?: () => void;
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
  onCommandPalette,
  enabled = true,
}: ShortcutOptions): void {
  useEffect(() => {
    if (!enabled) {
      return;
    }
    const handler = (event: KeyboardEvent) => {
      if (document.querySelector('[aria-modal="true"]')) return;
      const mod = event.ctrlKey || event.metaKey;
      const key = event.key.toLowerCase();
      const state = useDownloadsStore.getState();

      // Palette and density are global: they work even from an input.
      if (mod && key === "k") {
        event.preventDefault();
        onCommandPalette?.();
        return;
      }
      if (mod && event.shiftKey && key === "d") {
        event.preventDefault();
        state.toggleCompact();
        return;
      }

      if (isEditableTarget(event.target)) {
        return;
      }
      if (mod && key === "a") {
        event.preventDefault();
        state.selectAllVisible();
        return;
      }
      if (mod && key === "v") {
        event.preventDefault();
        onAddUrl();
        return;
      }
      if (event.key === "Escape") {
        state.clearSelection();
        state.select(null);
        return;
      }
      if (event.key === " ") {
        const ids =
          state.selectedIds.length > 0
            ? state.selectedIds
            : state.selectedId
              ? [state.selectedId]
              : [];
        const targets = ids
          .map((id) => state.items[id])
          .filter((download) => download !== undefined);
        if (targets.length === 0) {
          return;
        }
        event.preventDefault();
        for (const download of targets) {
          if (download.state === "paused") {
            void runAction("Não foi possível retomar", () => ipc.resume(download.id));
          } else if (PAUSABLE_STATES.has(download.state)) {
            void runAction("Não foi possível pausar", () => ipc.pause(download.id));
          }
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
  }, [enabled, onAddUrl, onDelete, onCommandPalette]);
}
