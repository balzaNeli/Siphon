import { useDownloadsStore } from "../../stores/downloads";
import type { CategoryFilter, DownloadState, StatusFilter } from "../../types";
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

const ACTIVE_STATES: DownloadState[] = [
  "downloading",
  "probing",
  "retrying",
  "awaitingUrl",
  "verifying",
];

export function Sidebar() {
  const statusFilter = useDownloadsStore((state) => state.statusFilter);
  const categoryFilter = useDownloadsStore((state) => state.categoryFilter);
  const setStatusFilter = useDownloadsStore((state) => state.setStatusFilter);
  const setCategoryFilter = useDownloadsStore((state) => state.setCategoryFilter);
  const items = useDownloadsStore((state) => state.items);

  const downloads = Object.values(items);
  const counts: Record<StatusFilter, number> = {
    all: downloads.length,
    active: downloads.filter((download) => ACTIVE_STATES.includes(download.state)).length,
    queued: downloads.filter((download) => download.state === "queued").length,
    completed: downloads.filter((download) => download.state === "completed").length,
  };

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
              {counts[item.id]}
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
              {downloads.filter((download) => download.category === item.id).length}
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
