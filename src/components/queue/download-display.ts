import type { DownloadState, DownloadView } from "../../types";

export type StateTone =
  | "muted"
  | "info"
  | "success"
  | "verifying"
  | "warning"
  | "danger";

export const STATE_LABELS: Record<DownloadState, string> = {
  queued: "Na fila",
  probing: "Sondando",
  downloading: "Baixando",
  paused: "Pausado",
  retrying: "Tentando",
  awaitingUrl: "Aguardando URL",
  verifying: "Verificando",
  completed: "Concluído",
  failed: "Falhou",
  cancelled: "Cancelado",
};

export const STATE_TONES: Record<DownloadState, StateTone> = {
  queued: "muted",
  probing: "info",
  downloading: "info",
  paused: "warning",
  retrying: "warning",
  awaitingUrl: "warning",
  verifying: "verifying",
  completed: "success",
  failed: "danger",
  cancelled: "muted",
};

const CATEGORY_LABELS: Record<string, string> = {
  archives: "Compactados",
  media: "Mídia",
  software: "Software",
  documents: "Documentos",
  torrents: "Torrents",
  streams: "Streams",
  other: "Outros",
};

export function categoryLabel(category: string): string {
  return CATEGORY_LABELS[category] ?? category;
}

export function extensionBadge(download: DownloadView): string {
  if (download.protocol === "torrent") {
    return "P2P";
  }
  const dot = download.filename.lastIndexOf(".");
  if (dot > 0 && dot < download.filename.length - 1) {
    const ext = download.filename.slice(dot + 1).replace(/[^a-z0-9]/gi, "");
    if (ext.length > 0 && ext.length <= 4) {
      return ext.toUpperCase();
    }
    if (ext.length > 4) {
      return ext.slice(0, 4).toUpperCase();
    }
  }
  return download.protocol === "media" ? "VID" : "BIN";
}

function pad(n: number): string {
  return String(n).padStart(2, "0");
}

const MONTHS = [
  "jan",
  "fev",
  "mar",
  "abr",
  "mai",
  "jun",
  "jul",
  "ago",
  "set",
  "out",
  "nov",
  "dez",
] as const;

export function formatAddedAt(timestamp: number): string {
  if (!Number.isFinite(timestamp) || timestamp <= 0) {
    return "—";
  }
  // Backend stores Unix seconds; normalize defensively if ms are passed.
  const ms = timestamp < 1e12 ? timestamp * 1000 : timestamp;
  const date = new Date(ms);
  const now = new Date();
  const time = `${pad(date.getHours())}:${pad(date.getMinutes())}`;

  const startOfToday = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
  const startOfDate = new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();
  const diffDays = Math.round((startOfToday - startOfDate) / 86_400_000);

  if (diffDays === 0) {
    return `Hoje ${time}`;
  }
  if (diffDays === 1) {
    return `Ontem ${time}`;
  }
  return `${pad(date.getDate())} ${MONTHS[date.getMonth()] ?? ""}`.trim();
}
