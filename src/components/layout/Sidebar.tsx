import { Settings } from "lucide-react";
import { useMemo } from "react";

import siphonSymbol from "../../../icons/siphon_symbol.png";
import { ACTIVE_STATES } from "../../lib/download-state";
import { useDownloadsStore } from "../../stores/downloads";
import type { CategoryFilter, StatusFilter } from "../../types";
import { Button } from "../ui/Button";
import { BandwidthSparkline } from "./BandwidthSparkline";

const STATUSES: Array<{ id: StatusFilter; label: string }> = [
  { id: "all", label: "Todos" },
  { id: "active", label: "Ativos" },
  { id: "queued", label: "Na fila" },
  { id: "completed", label: "Concluídos" },
];

const CATEGORIES: Array<{ id: Exclude<CategoryFilter, null>; label: string }> = [
  { id: "archives", label: "Arquivos compactados" },
  { id: "media", label: "Mídia" },
  { id: "software", label: "Software" },
  { id: "documents", label: "Documentos" },
  { id: "torrents", label: "Torrents" },
  { id: "streams", label: "Streams" },
  { id: "other", label: "Outros" },
];

interface SidebarCounts {
  status: Record<StatusFilter, number>;
  category: Record<Exclude<CategoryFilter, null>, number>;
}

interface SidebarProps {
  onOpenSettings?: () => void;
}

/** Serialized summary so telemetry ticks that only touch bytes/speed do not re-render Sidebar. */
function countsSignature(items: ReturnType<typeof useDownloadsStore.getState>["items"]): string {
  const values = Object.values(items);
  let active = 0;
  let queued = 0;
  let completed = 0;
  const cat: Record<string, number> = {};
  for (const download of values) {
    if (ACTIVE_STATES.has(download.state)) active += 1;
    if (download.state === "queued") queued += 1;
    if (download.state === "completed") completed += 1;
    cat[download.category] = (cat[download.category] ?? 0) + 1;
  }
  const catPart = CATEGORIES.map((item) => cat[item.id] ?? 0).join(",");
  return `${values.length}|${active}|${queued}|${completed}|${catPart}`;
}

export function Sidebar({ onOpenSettings }: SidebarProps) {
  const statusFilter = useDownloadsStore((state) => state.statusFilter);
  const categoryFilter = useDownloadsStore((state) => state.categoryFilter);
  const setStatusFilter = useDownloadsStore((state) => state.setStatusFilter);
  const setCategoryFilter = useDownloadsStore((state) => state.setCategoryFilter);
  const signature = useDownloadsStore((state) => countsSignature(state.items));

  const counts = useMemo<SidebarCounts>(() => {
    const [allStr, activeStr, queuedStr, completedStr, catStr = ""] = signature.split("|");
    const catValues = catStr.split(",").map((part) => Number(part) || 0);
    const category = {} as Record<Exclude<CategoryFilter, null>, number>;
    CATEGORIES.forEach((item, index) => {
      category[item.id] = catValues[index] ?? 0;
    });
    return {
      status: {
        all: Number(allStr) || 0,
        active: Number(activeStr) || 0,
        queued: Number(queuedStr) || 0,
        completed: Number(completedStr) || 0,
      },
      category,
    };
  }, [signature]);

  return (
    <aside className="sidebar" data-testid="sidebar">
      <div className="sidebar__brand-row" data-tauri-drag-region>
        <div className="sidebar__brand" data-tauri-drag-region>
          <img
            src={siphonSymbol}
            alt=""
            className="sidebar__logo"
            width={26}
            height={26}
            data-tauri-drag-region
          />
          <span className="sidebar__wordmark" data-tauri-drag-region>
            Siphon
          </span>
        </div>
        <span className="sidebar__version telemetry" data-tauri-drag-region>
          v{__APP_VERSION__}
        </span>
      </div>

      <nav className="sidebar__group" aria-label="Status">
        {STATUSES.map((item) => (
          <button
            key={item.id}
            type="button"
            className="sidebar__item"
            aria-current={statusFilter === item.id ? "page" : undefined}
            onClick={() => setStatusFilter(item.id)}
          >
            <span className="sidebar__item-main">
              <span className="sidebar__dot" aria-hidden="true" />
              <span className="sidebar__label">{item.label}</span>
            </span>
            <span className="sidebar__count telemetry" data-testid={`count-${item.id}`}>
              {counts.status[item.id]}
            </span>
          </button>
        ))}
      </nav>

      <nav className="sidebar__group" aria-label="Categorias">
        <p className="sidebar__section-title">Categorias</p>
        {CATEGORIES.map((item) => (
          <button
            key={item.id}
            type="button"
            className="sidebar__item"
            aria-current={categoryFilter === item.id ? "page" : undefined}
            onClick={() =>
              setCategoryFilter(categoryFilter === item.id ? null : item.id)
            }
          >
            <span className="sidebar__item-main">
              <span className="sidebar__dot" aria-hidden="true" />
              <span className="sidebar__label">{item.label}</span>
            </span>
            <span className="sidebar__count telemetry">
              {counts.category[item.id]}
            </span>
          </button>
        ))}
      </nav>

      <div className="sidebar__spacer" />

      <BandwidthSparkline />

      <div className="sidebar__engine">
        <span className="sidebar__engine-state">
          <span className="sidebar__engine-dot" aria-hidden="true" />
          Motor conectado
        </span>
        {onOpenSettings && (
          <Button
            variant="icon"
            aria-label="Abrir configurações"
            title="Configurações"
            onClick={onOpenSettings}
          >
            <Settings size={14} strokeWidth={1.7} aria-hidden="true" />
          </Button>
        )}
      </div>
    </aside>
  );
}
