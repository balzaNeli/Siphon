import { useMemo } from "react";

import { ACTIVE_STATES } from "../../lib/download-state";
import { formatBytes } from "../../lib/format";
import { useDownloadsStore } from "../../stores/downloads";
import type { CategoryFilter, StatusFilter } from "../../types";

const STATUS_HEADINGS: Record<StatusFilter, string> = {
  all: "Todos os downloads",
  active: "Ativos",
  queued: "Na fila",
  completed: "Concluídos",
};

const CATEGORY_HEADINGS: Record<Exclude<CategoryFilter, null>, string> = {
  archives: "Arquivos compactados",
  media: "Mídia",
  software: "Software",
  documents: "Documentos",
  torrents: "Torrents",
  streams: "Streams",
  other: "Outros",
};

const FILTER_CHIPS: Array<{ id: StatusFilter; label: string }> = [
  { id: "all", label: "Todos" },
  { id: "active", label: "Ativos" },
  { id: "queued", label: "Na fila" },
  { id: "completed", label: "Concluídos" },
];

export function ContentHeader() {
  const items = useDownloadsStore((state) => state.items);
  const statusFilter = useDownloadsStore((state) => state.statusFilter);
  const categoryFilter = useDownloadsStore((state) => state.categoryFilter);
  const setStatusFilter = useDownloadsStore((state) => state.setStatusFilter);

  const summary = useMemo(() => {
    const list = Object.values(items);
    let active = 0;
    let downloading = 0;
    let queued = 0;
    let completed = 0;
    let totalBytes = 0;
    for (const item of list) {
      if (ACTIVE_STATES.has(item.state)) active += 1;
      if (item.state === "downloading") downloading += 1;
      if (item.state === "queued") queued += 1;
      if (item.state === "completed") completed += 1;
      totalBytes += item.totalBytes ?? item.downloadedBytes;
    }
    return {
      all: list.length,
      active,
      downloading,
      queued,
      completed,
      totalBytes,
    };
  }, [items]);

  const title = categoryFilter
    ? CATEGORY_HEADINGS[categoryFilter]
    : STATUS_HEADINGS[statusFilter];

  const countById: Record<StatusFilter, number> = {
    all: summary.all,
    active: summary.active,
    queued: summary.queued,
    completed: summary.completed,
  };

  return (
    <section className="content-header" aria-label="Resumo da fila">
      <div className="content-header__titles">
        <h1 className="content-header__title">{title}</h1>
        <p className="content-header__meta telemetry">
          {summary.all} {summary.all === 1 ? "item" : "itens"} · {summary.downloading} baixando ·{" "}
          {formatBytes(summary.totalBytes)} total
        </p>
      </div>
      <div className="content-header__chips" role="group" aria-label="Filtrar por status">
        {FILTER_CHIPS.map((chip) => {
          const active = statusFilter === chip.id;
          return (
            <button
              key={chip.id}
              type="button"
              className="filter-chip"
              aria-pressed={active}
              onClick={() => setStatusFilter(chip.id)}
            >
              <span>{chip.label}</span>
              <span className="filter-chip__count telemetry">{countById[chip.id]}</span>
            </button>
          );
        })}
      </div>
    </section>
  );
}
