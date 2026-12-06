import { useDownloadsStore } from "../../stores/downloads";
import type { CategoryFilter, StatusFilter } from "../../types";

const statuses: Array<{ id: StatusFilter; label: string }> = [
  { id: "all", label: "Todos" },
  { id: "active", label: "Ativos" },
  { id: "queued", label: "Na fila" },
  { id: "completed", label: "Concluídos" },
];

const categories: Array<{ id: Exclude<CategoryFilter, null>; label: string }> = [
  { id: "archives", label: "Arquivos compactados" },
  { id: "media", label: "Mídia" },
  { id: "software", label: "Software" },
  { id: "documents", label: "Documentos" },
  { id: "other", label: "Outros" },
];

export function Sidebar() {
  const statusFilter = useDownloadsStore((state) => state.statusFilter);
  const categoryFilter = useDownloadsStore((state) => state.categoryFilter);
  const setStatusFilter = useDownloadsStore((state) => state.setStatusFilter);
  const setCategoryFilter = useDownloadsStore((state) => state.setCategoryFilter);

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
            {item.label}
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
            {item.label}
          </button>
        ))}
      </nav>
    </aside>
  );
}
