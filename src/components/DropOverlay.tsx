import { getCurrentWebview, type DragDropEvent } from "@tauri-apps/api/webview";
import { useEffect, useRef, useState } from "react";

import { reportError } from "../lib/actions";
import { collectDropSources, parseSources } from "../lib/drop";
import { isTauri } from "../lib/env";
import { ipc } from "../lib/ipc";

interface DropOverlayProps {
  onSources: (sources: string[]) => void;
}

function carriesSources(event: DragEvent): boolean {
  const types = Array.from(event.dataTransfer?.types ?? []);
  return (
    types.includes("Files") ||
    types.includes("text/plain") ||
    types.includes("text/uri-list")
  );
}

const TORRENT = /\.torrent$/i;
const TEXT_LIST = /\.txt$/i;

/**
 * Turns native drop paths into queue sources. `.torrent` files go to the
 * BitTorrent engine through the normal add command; `.txt` lists are read by the
 * backend (the webview only receives the path, never the file handle).
 */
async function sourcesFromPaths(paths: string[]): Promise<string[]> {
  const sources: string[] = [];
  for (const path of paths) {
    if (TORRENT.test(path)) {
      sources.push(path);
    } else if (TEXT_LIST.test(path)) {
      const text = await ipc.readTextFile(path);
      sources.push(...parseSources(text));
    }
  }
  return sources;
}

/**
 * Window-wide drop target. OS file drops come from Tauri's native drag-drop
 * event (real filesystem paths); links and text keep using the DOM events.
 */
export function DropOverlay({ onSources }: DropOverlayProps) {
  const [active, setActive] = useState(false);
  const depth = useRef(0);
  const nativeHandledAt = useRef(0);
  const onSourcesRef = useRef(onSources);
  onSourcesRef.current = onSources;

  // HTML5 fallback: text/URL drops, and webviews without native drag-drop.
  useEffect(() => {
    const enter = (event: DragEvent) => {
      if (!carriesSources(event)) {
        return;
      }
      event.preventDefault();
      depth.current += 1;
      setActive(true);
    };
    const over = (event: DragEvent) => {
      if (!carriesSources(event)) {
        return;
      }
      event.preventDefault();
      if (event.dataTransfer) {
        event.dataTransfer.dropEffect = "copy";
      }
    };
    const leave = (event: DragEvent) => {
      if (!carriesSources(event)) {
        return;
      }
      depth.current = Math.max(0, depth.current - 1);
      if (depth.current === 0) {
        setActive(false);
      }
    };
    const drop = (event: DragEvent) => {
      if (!carriesSources(event)) {
        return;
      }
      event.preventDefault();
      depth.current = 0;
      setActive(false);
      // The native handler already enqueued this gesture's files.
      if (Date.now() - nativeHandledAt.current < 500) {
        return;
      }
      if (!event.dataTransfer) {
        return;
      }
      void collectDropSources(event.dataTransfer)
        .then((sources) => {
          if (sources.length > 0) {
            onSourcesRef.current(sources);
          }
        })
        .catch((error: unknown) => {
          reportError("Não foi possível importar o arquivo", error);
        });
    };

    window.addEventListener("dragenter", enter);
    window.addEventListener("dragover", over);
    window.addEventListener("dragleave", leave);
    window.addEventListener("drop", drop);
    return () => {
      window.removeEventListener("dragenter", enter);
      window.removeEventListener("dragover", over);
      window.removeEventListener("dragleave", leave);
      window.removeEventListener("drop", drop);
    };
  }, []);

  // Tauri v2 intercepts OS file drags and exposes their real paths here.
  useEffect(() => {
    if (!isTauri()) {
      return;
    }
    let disposed = false;
    let unlisten: (() => void) | undefined;

    const handle = (payload: DragDropEvent) => {
      switch (payload.type) {
        case "enter":
        case "over":
          setActive(true);
          break;
        case "leave":
          setActive(false);
          break;
        case "drop": {
          setActive(false);
          if (payload.paths.length === 0) {
            // Text/URL dragged from a browser: the DOM handler owns it.
            break;
          }
          nativeHandledAt.current = Date.now();
          void sourcesFromPaths(payload.paths)
            .then((sources) => {
              if (sources.length > 0) {
                onSourcesRef.current(sources);
              }
            })
            .catch((error: unknown) => {
              reportError("Não foi possível importar o arquivo", error);
            });
          break;
        }
      }
    };

    void getCurrentWebview()
      .onDragDropEvent((event) => handle(event.payload))
      .then((stop) => {
        if (disposed) {
          stop();
        } else {
          unlisten = stop;
        }
      })
      .catch(() => {
        // No native drag-drop (older webview): the DOM listeners still work.
      });

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  if (!active) {
    return null;
  }

  return (
    <div className="drop-overlay" data-testid="drop-overlay" role="presentation">
      <div className="drop-overlay__zone">
        <span className="drop-overlay__title">Solte para adicionar à fila</span>
        <span className="drop-overlay__hint">
          Links, listas .txt ou arquivos .torrent
        </span>
      </div>
    </div>
  );
}
