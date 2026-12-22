import { getCurrentWindow } from "@tauri-apps/api/window";

import { runAction } from "../../lib/actions";

const EDGES = [
  { direction: "North", className: "resize-edge resize-edge--n" },
  { direction: "South", className: "resize-edge resize-edge--s" },
  { direction: "East", className: "resize-edge resize-edge--e" },
  { direction: "West", className: "resize-edge resize-edge--w" },
  { direction: "NorthEast", className: "resize-edge resize-edge--ne" },
  { direction: "NorthWest", className: "resize-edge resize-edge--nw" },
  { direction: "SouthEast", className: "resize-edge resize-edge--se" },
  { direction: "SouthWest", className: "resize-edge resize-edge--sw" },
] as const;

function windowAction(action: (win: ReturnType<typeof getCurrentWindow>) => Promise<void>) {
  return () => void runAction("Falha na janela", () => action(getCurrentWindow()));
}

export function TitleBar() {
  return (
    <header className="title-bar" data-testid="title-bar" data-tauri-drag-region>
      {EDGES.map((edge) => (
        <div
          key={edge.className}
          className={edge.className}
          aria-hidden="true"
          onMouseDown={windowAction((win) => win.startResizeDragging(edge.direction))}
        />
      ))}
      <div className="title-bar__controls">
        <button
          type="button"
          className="title-bar__button"
          aria-label="Minimizar"
          onClick={windowAction((win) => win.minimize())}
        >
          <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
            <path d="M2 5h6" stroke="currentColor" strokeWidth="1.2" />
          </svg>
        </button>
        <button
          type="button"
          className="title-bar__button"
          aria-label="Maximizar"
          onClick={windowAction((win) => win.toggleMaximize())}
        >
          <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
            <rect
              x="2.5"
              y="2.5"
              width="5"
              height="5"
              fill="none"
              stroke="currentColor"
              strokeWidth="1.2"
            />
          </svg>
        </button>
        <button
          type="button"
          className="title-bar__button title-bar__button--close"
          aria-label="Fechar"
          onClick={windowAction((win) => win.hide())}
        >
          <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
            <path d="M2.5 2.5l5 5m0-5l-5 5" stroke="currentColor" strokeWidth="1.2" />
          </svg>
        </button>
      </div>
    </header>
  );
}
