import { getCurrentWindow } from "@tauri-apps/api/window";

const edges = [
  { direction: "North", className: "resize-edge resize-edge--n" },
  { direction: "South", className: "resize-edge resize-edge--s" },
  { direction: "East", className: "resize-edge resize-edge--e" },
  { direction: "West", className: "resize-edge resize-edge--w" },
  { direction: "NorthEast", className: "resize-edge resize-edge--ne" },
  { direction: "NorthWest", className: "resize-edge resize-edge--nw" },
  { direction: "SouthEast", className: "resize-edge resize-edge--se" },
  { direction: "SouthWest", className: "resize-edge resize-edge--sw" },
] as const;

function currentWindow() {
  return getCurrentWindow();
}

export function TitleBar() {
  return (
    <header className="title-bar" data-testid="title-bar" data-tauri-drag-region>
      {edges.map((edge) => (
        <div
          key={edge.className}
          className={edge.className}
          aria-hidden="true"
          onMouseDown={() => void currentWindow().startResizeDragging(edge.direction)}
        />
      ))}
      <span className="title-bar__brand" data-tauri-drag-region>
        Siphon
      </span>
      <div className="title-bar__controls">
        <button
          type="button"
          className="title-bar__button"
          aria-label="Minimizar"
          onClick={() => void currentWindow().minimize()}
        >
          <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
            <path d="M2 5h6" stroke="currentColor" strokeWidth="1.2" />
          </svg>
        </button>
        <button
          type="button"
          className="title-bar__button"
          aria-label="Maximizar"
          onClick={() => void currentWindow().toggleMaximize()}
        >
          <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
            <rect x="2.5" y="2.5" width="5" height="5" fill="none" stroke="currentColor" strokeWidth="1.2" />
          </svg>
        </button>
        <button
          type="button"
          className="title-bar__button title-bar__button--close"
          aria-label="Fechar"
          onClick={() => void currentWindow().hide()}
        >
          <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
            <path d="M2.5 2.5l5 5m0-5l-5 5" stroke="currentColor" strokeWidth="1.2" />
          </svg>
        </button>
      </div>
    </header>
  );
}
