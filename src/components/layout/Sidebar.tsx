import { useMemo } from "react";

import { ACTIVE_STATES } from "../../lib/download-state";
import { useDownloadsStore } from "../../stores/downloads";
import type { CategoryFilter, StatusFilter } from "../../types";
import { Icon, type IconName } from "../ui/Icon";
import { BandwidthSparkline } from "./BandwidthSparkline";

const statuses: Array<{ id: StatusFilter; label: string; icon: IconName }> = [
  { id: "all", label: "Todos", icon: "all" },
  { id: "active", label: "Ativos", icon: "active" },
  { id: "queued", label: "Na fila", icon: "queued" },
  { id: "completed", label: "Concluídos", icon: "completed" },
];

const categories: Array<{
  id: Exclude<CategoryFilter, null>;
  label: string;
  icon: IconName;
}> = [
  { id: "archives", label: "Arquivos compactados", icon: "archives" },
  { id: "media", label: "Mídia", icon: "media" },
  { id: "software", label: "Software", icon: "software" },
  { id: "documents", label: "Documentos", icon: "documents" },
  { id: "torrents", label: "Torrents", icon: "torrents" },
  { id: "streams", label: "Streams", icon: "streams" },
  { id: "other", label: "Outros", icon: "other" },
];

interface SidebarCounts {
  status: Record<StatusFilter, number>;
  category: Record<Exclude<CategoryFilter, null>, number>;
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
  const catPart = categories.map((item) => cat[item.id] ?? 0).join(",");
  return `${values.length}|${active}|${queued}|${completed}|${catPart}`;
}

export function Sidebar() {
  const statusFilter = useDownloadsStore((state) => state.statusFilter);
  const categoryFilter = useDownloadsStore((state) => state.categoryFilter);
  const setStatusFilter = useDownloadsStore((state) => state.setStatusFilter);
  const setCategoryFilter = useDownloadsStore((state) => state.setCategoryFilter);
  const signature = useDownloadsStore((state) => countsSignature(state.items));

  const counts = useMemo<SidebarCounts>(() => {
    const [allStr, activeStr, queuedStr, completedStr, catStr = ""] = signature.split("|");
    const catValues = catStr.split(",").map((part) => Number(part) || 0);
    const category = {} as Record<Exclude<CategoryFilter, null>, number>;
    categories.forEach((item, index) => {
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
      <nav aria-label="Status">
        <p className="sidebar__section-title">Status</p>
        {statuses.map((item) => (
          <button
            key={item.id}
            type="button"
            className="sidebar__item"
            aria-current={statusFilter === item.id ? "page" : undefined}
            onClick={() => setStatusFilter(item.id)}
          >
            <Icon name={item.icon} />
            <span className="sidebar__label">{item.label}</span>
            <span className="sidebar__count telemetry" data-testid={`count-${item.id}`}>
              {counts.status[item.id]}
            </span>
          </button>
        ))}
      </nav>
      <nav aria-label="Categorias">
        <p className="sidebar__section-title">Categorias</p>
        {categories.map((item) => (
          <button
            key={item.id}
            type="button"
            className="sidebar__item"
            aria-current={categoryFilter === item.id ? "page" : undefined}
            onClick={() =>
              setCategoryFilter(categoryFilter === item.id ? null : item.id)
            }
          >
            <Icon name={item.icon} />
            <span className="sidebar__label">{item.label}</span>
            <span className="sidebar__count telemetry">
              {counts.category[item.id]}
            </span>
          </button>
        ))}
      </nav>
      <div className="sidebar__footer">
        <BandwidthSparkline />
      </div>
    </aside>
  );
}
