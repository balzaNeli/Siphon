import { useEffect, useRef, useState } from "react";

import { collectDropSources } from "../lib/drop";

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

/**
 * Window-wide drop target: links, `.txt` bundles and `.torrent` files are
 * enqueued as soon as they are dropped anywhere on the app.
 */
export function DropOverlay({ onSources }: DropOverlayProps) {
  const [active, setActive] = useState(false);
  const depth = useRef(0);
  const onSourcesRef = useRef(onSources);
  onSourcesRef.current = onSources;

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
      if (!event.dataTransfer) {
        return;
      }
      void collectDropSources(event.dataTransfer).then((sources) => {
        if (sources.length > 0) {
          onSourcesRef.current(sources);
        }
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
