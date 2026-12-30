import { useDownloadsStore } from "../stores/downloads";
import { useToastsStore } from "../stores/toasts";
import { reportError } from "./actions";
import { isTorrentSource } from "./sources";

const MAX_PROBES = 4;

export async function importBatch(sources: string[]): Promise<void> {
  const pending = sources.values();
  let failed = 0;
  let firstError: unknown;
  let torrents = 0;

  async function worker() {
    for (const source of pending) {
      try {
        await useDownloadsStore.getState().addDownload(source);
        if (isTorrentSource(source)) torrents++;
      } catch (error) {
        failed++;
        firstError ??= error;
      }
    }
  }

  await Promise.all(Array.from({ length: Math.min(sources.length, MAX_PROBES) }, worker));
  if (failed) {
    reportError(`Falha ao adicionar ${failed} de ${sources.length} downloads`, firstError);
  }
  if (torrents) {
    useToastsStore.getState().push({
      kind: "success",
      title: torrents === 1 ? "Torrent adicionado" : `${torrents} torrents adicionados`,
      message: sources.length === 1 ? sources[0] : undefined,
    });
  }
}
