import { useState } from "react";

import { reportError } from "../../lib/actions";
import { PAUSABLE_STATES } from "../../lib/download-state";
import { ipc } from "../../lib/ipc";
import { useDownloadsStore } from "../../stores/downloads";
import { useToastsStore } from "../../stores/toasts";
import type { DownloadView } from "../../types";
import { ConfirmDialog } from "../modals/ConfirmDialog";
import { Button } from "../ui/Button";

/** Floating actions for the rows selected with Ctrl/Shift+Click. */
export function BatchBar() {
  const items = useDownloadsStore((state) => state.items);
  const selectedIds = useDownloadsStore((state) => state.selectedIds);
  const clearSelection = useDownloadsStore((state) => state.clearSelection);
  const removeDownload = useDownloadsStore((state) => state.removeDownload);
  const [confirmOpen, setConfirmOpen] = useState(false);

  const downloads = selectedIds
    .map((id) => items[id])
    .filter((download): download is DownloadView => Boolean(download));
  if (downloads.length === 0) {
    return null;
  }

  const pausable = downloads.filter((download) => PAUSABLE_STATES.has(download.state));
  const resumable = downloads.filter((download) => download.state === "paused");

  const runBatch = async (
    label: string,
    targets: DownloadView[],
    task: (download: DownloadView) => Promise<void>,
    onSuccess?: (download: DownloadView) => void,
  ) => {
    const results = await Promise.allSettled(
      targets.map(async (download) => {
        await task(download);
        return download;
      }),
    );
    let failed = 0;
    let firstError: unknown;
    for (const result of results) {
      if (result.status === "fulfilled") {
        onSuccess?.(result.value);
      } else {
        failed += 1;
        firstError ??= result.reason;
      }
    }
    if (failed > 0) {
      reportError(`${label} (${failed} de ${targets.length} falharam)`, firstError);
    }
  };

  const pause = () => void runBatch("Não foi possível pausar", pausable, (d) => ipc.pause(d.id));

  const resume = () =>
    void runBatch("Não foi possível retomar", resumable, (d) => ipc.resume(d.id));

  const remove = () =>
    void runBatch(
      "Não foi possível remover",
      downloads,
      (d) => ipc.remove(d.id, false),
      (d) => removeDownload(d.id),
    ).then(() => {
      const remaining = useDownloadsStore.getState().items;
      const stillPresent = selectedIds.filter((id) => Boolean(remaining[id]));
      if (stillPresent.length === 0) {
        clearSelection();
      } else {
        useDownloadsStore.setState({ selectedIds: stillPresent });
        useToastsStore.getState().push({
          kind: "info",
          title: "Remoção parcial",
          message: `${stillPresent.length} item(ns) permaneceram na fila.`,
        });
      }
    });

  return (
    <>
      <div className="batch-bar" role="toolbar" aria-label="Ações em lote">
        <span className="batch-bar__count telemetry" aria-live="polite">
          {downloads.length} selecionado{downloads.length > 1 ? "s" : ""}
        </span>
        <Button
          variant="secondary"
          disabled={pausable.length === 0}
          onClick={pause}
        >
          Pausar
        </Button>
        <Button
          variant="secondary"
          disabled={resumable.length === 0}
          onClick={resume}
        >
          Retomar
        </Button>
        <Button variant="secondary" className="btn--danger-ghost" onClick={() => setConfirmOpen(true)}>
          Remover
        </Button>
        <Button variant="ghost" onClick={clearSelection}>
          Limpar
        </Button>
      </div>
      {confirmOpen && (
        <ConfirmDialog
          title={`Remover ${downloads.length} download${downloads.length > 1 ? "s" : ""}?`}
          message="A seleção sai da fila. Os arquivos baixados continuam no disco."
          confirmLabel="Remover"
          destructive
          onCancel={() => setConfirmOpen(false)}
          onConfirm={() => {
            setConfirmOpen(false);
            remove();
          }}
        />
      )}
    </>
  );
}
