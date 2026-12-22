import {
  File as FileIcon,
  FolderOpen,
  Pause,
  Play,
  RefreshCw,
  RotateCcw,
  X,
} from "lucide-react";
import { useState } from "react";

import { runAction } from "../../lib/actions";
import { PAUSABLE_STATES } from "../../lib/download-state";
import { ipc } from "../../lib/ipc";
import type { DownloadView } from "../../types";
import { ConfirmDialog } from "../modals/ConfirmDialog";
import { Button } from "../ui/Button";

interface DownloadActionsProps {
  download: DownloadView;
  onUpdateUrl?: (id: string) => void;
}

export function DownloadActions({ download, onUpdateUrl }: DownloadActionsProps) {
  const [confirmRestart, setConfirmRestart] = useState(false);
  const canPause = PAUSABLE_STATES.has(download.state);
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
        <Button
          variant="icon"
          aria-label="Pausar"
          title="Pausar"
          onClick={act("Não foi possível pausar", ipc.pause)}
        >
          <Pause size={13} strokeWidth={1.8} aria-hidden="true" />
        </Button>
      )}
      {canResume && (
        <Button
          variant="icon"
          aria-label="Retomar"
          title="Retomar"
          onClick={act("Não foi possível retomar", ipc.resume)}
        >
          <Play size={13} strokeWidth={1.8} aria-hidden="true" />
        </Button>
      )}
      {canUpdateUrl && (
        <Button
          variant="secondary"
          className="download-actions__url"
          aria-label="Atualizar URL"
          onClick={() => onUpdateUrl?.(download.id)}
        >
          <RefreshCw size={12} strokeWidth={1.8} aria-hidden="true" />
          Atualizar URL
        </Button>
      )}
      {isFailed && (
        <>
          <Button
            variant="icon"
            aria-label="Tentar novamente"
            title="Tentar novamente"
            onClick={act("Não foi possível tentar novamente", ipc.retry)}
          >
            <RefreshCw size={13} strokeWidth={1.8} aria-hidden="true" />
          </Button>
          <Button
            variant="icon"
            aria-label="Reiniciar download"
            title="Reiniciar download"
            onClick={() => setConfirmRestart(true)}
          >
            <RotateCcw size={13} strokeWidth={1.8} aria-hidden="true" />
          </Button>
        </>
      )}
      {isDone && (
        <>
          <Button
            variant="icon"
            aria-label="Abrir arquivo"
            title="Abrir arquivo"
            onClick={act("Não foi possível abrir o arquivo", ipc.openFile)}
          >
            <FileIcon size={13} strokeWidth={1.7} aria-hidden="true" />
          </Button>
          <Button
            variant="icon"
            aria-label="Abrir pasta"
            title="Abrir pasta"
            onClick={act("Não foi possível abrir a pasta", ipc.reveal)}
          >
            <FolderOpen size={13} strokeWidth={1.7} aria-hidden="true" />
          </Button>
        </>
      )}
      {canCancel && (
        <Button
          variant="icon"
          aria-label="Cancelar"
          title="Cancelar"
          onClick={act("Não foi possível cancelar", ipc.cancel)}
        >
          <X size={13} strokeWidth={1.8} aria-hidden="true" />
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
