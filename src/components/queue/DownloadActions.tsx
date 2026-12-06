import { useState } from "react";

import { runAction } from "../../lib/actions";
import { ipc } from "../../lib/ipc";
import type { DownloadState, DownloadView } from "../../types";
import { ConfirmDialog } from "../modals/ConfirmDialog";
import { Button } from "../ui/Button";

const pausableStates = new Set<DownloadState>([
  "queued",
  "probing",
  "downloading",
  "retrying",
  "awaitingUrl",
]);

function Icon({ path }: { path: string }) {
  return (
    <svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true">
      <path d={path} fill="currentColor" />
    </svg>
  );
}

const ICONS = {
  pause: "M4 3h3v10H4zM9 3h3v10H9z",
  play: "M4 2l9 6-9 6z",
  cancel: "M3.7 2.3 8 6.6l4.3-4.3 1.4 1.4L9.4 8l4.3 4.3-1.4 1.4L8 9.4l-4.3 4.3-1.4-1.4L6.6 8 2.3 3.7z",
  refresh: "M8 2a6 6 0 1 0 5.7 8h-2.1A4 4 0 1 1 8 4c1.1 0 2.1.5 2.8 1.2L8 8h6V2l-2.2 2.2A5.9 5.9 0 0 0 8 2z",
  folder: "M1 3h5l1 2h8v8H1z",
  file: "M3 1h7l3 3v11H3zm6 1v3h3",
  restart: "M8 1a7 7 0 1 0 7 7h-2A5 5 0 1 1 8 3c1.4 0 2.7.6 3.6 1.6L8 8h7V1l-2.6 2.6A6.9 6.9 0 0 0 8 1z",
} as const;

interface DownloadActionsProps {
  download: DownloadView;
  onUpdateUrl?: (id: string) => void;
}

export function DownloadActions({ download, onUpdateUrl }: DownloadActionsProps) {
  const [confirmRestart, setConfirmRestart] = useState(false);
  const canPause = pausableStates.has(download.state);
  const canResume = download.state === "paused";
  const act = (title: string, action: (id: string) => Promise<void>) => () =>
    void runAction(title, () => action(download.id));
  const canUpdateUrl = download.state === "awaitingUrl";
  const canCancel =
    download.state !== "completed" &&
    download.state !== "failed" &&
    download.state !== "cancelled";
  const isDone = download.state === "completed";
  const isFailed = download.state === "failed";

  return (
    <div className="download-actions" onClick={(event) => event.stopPropagation()}>
      {canPause && (
        <Button variant="icon" aria-label="Pausar" onClick={act("Não foi possível pausar", ipc.pause)}>
          <Icon path={ICONS.pause} />
        </Button>
      )}
      {canResume && (
        <Button variant="icon" aria-label="Retomar" onClick={act("Não foi possível retomar", ipc.resume)}>
          <Icon path={ICONS.play} />
        </Button>
      )}
      {canUpdateUrl && (
        <Button
          variant="secondary"
          aria-label="Atualizar URL"
          onClick={() => onUpdateUrl?.(download.id)}
        >
          <Icon path={ICONS.refresh} />
          Atualizar URL
        </Button>
      )}
      {isFailed && (
        <>
          <Button variant="icon" aria-label="Tentar novamente" onClick={act("Não foi possível tentar novamente", ipc.retry)}>
            <Icon path={ICONS.refresh} />
          </Button>
          <Button variant="icon" aria-label="Reiniciar download" onClick={() => setConfirmRestart(true)}>
            <Icon path={ICONS.restart} />
          </Button>
        </>
      )}
      {isDone && (
        <>
          <Button variant="icon" aria-label="Abrir arquivo" onClick={act("Não foi possível abrir o arquivo", ipc.openFile)}>
            <Icon path={ICONS.file} />
          </Button>
          <Button variant="icon" aria-label="Abrir pasta" onClick={act("Não foi possível abrir a pasta", ipc.reveal)}>
            <Icon path={ICONS.folder} />
          </Button>
        </>
      )}
      {canCancel && (
        <Button variant="icon" aria-label="Cancelar" onClick={act("Não foi possível cancelar", ipc.cancel)}>
          <Icon path={ICONS.cancel} />
        </Button>
      )}
      {confirmRestart && (
        <ConfirmDialog
          title="Reiniciar download?"
          message="O progresso atual será descartado."
          confirmLabel="Reiniciar"
          destructive
          onCancel={() => setConfirmRestart(false)}
          onConfirm={() => {
            act("Não foi possível reiniciar", ipc.restart)();
            setConfirmRestart(false);
          }}
        />
      )}
    </div>
  );
}
