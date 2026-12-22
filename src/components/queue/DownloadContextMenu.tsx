import type { ReactNode } from "react";
import { ContextMenu } from "radix-ui";

import { copyWithToast, runAction } from "../../lib/actions";
import { PAUSABLE_STATES } from "../../lib/download-state";
import { ipc } from "../../lib/ipc";
import type { DownloadView } from "../../types";

interface DownloadContextMenuProps {
  download: DownloadView;
  onUpdateUrl?: (id: string) => void;
  onRemove: (id: string) => void;
  children: ReactNode;
}

/** Right-click menu of a queue row, on the DESIGN.md graphite overlay surface. */
export function DownloadContextMenu({
  download,
  onUpdateUrl,
  onRemove,
  children,
}: DownloadContextMenuProps) {
  const canPause = PAUSABLE_STATES.has(download.state);
  const canResume = download.state === "paused";
  const canUpdateUrl = download.state === "awaitingUrl";
  const hashLabel = (download.hashAlgo ?? "sha256").toUpperCase();

  return (
    <ContextMenu.Root>
      <ContextMenu.Trigger asChild>{children}</ContextMenu.Trigger>
      <ContextMenu.Portal>
        <ContextMenu.Content className="context-menu">
          {canPause && (
            <ContextMenu.Item
              className="context-menu__item"
              onSelect={() =>
                void runAction("Não foi possível pausar", () => ipc.pause(download.id))
              }
            >
              Pausar
            </ContextMenu.Item>
          )}
          {canResume && (
            <ContextMenu.Item
              className="context-menu__item"
              onSelect={() =>
                void runAction("Não foi possível retomar", () => ipc.resume(download.id))
              }
            >
              Retomar
            </ContextMenu.Item>
          )}
          {canUpdateUrl && (
            <ContextMenu.Item
              className="context-menu__item"
              onSelect={() => onUpdateUrl?.(download.id)}
            >
              Atualizar URL
            </ContextMenu.Item>
          )}
          <ContextMenu.Item
            className="context-menu__item"
            onSelect={() => void copyWithToast(download.url, "URL copiada")}
          >
            Copiar URL
          </ContextMenu.Item>
          <ContextMenu.Item
            className="context-menu__item"
            onSelect={() =>
              void runAction("Não foi possível abrir a pasta", () => ipc.reveal(download.id))
            }
          >
            Abrir pasta do arquivo
          </ContextMenu.Item>
          <ContextMenu.Item
            className="context-menu__item"
            disabled={!download.computedHash}
            onSelect={() => {
              if (download.computedHash) {
                void copyWithToast(download.computedHash, `Hash ${hashLabel} copiado`);
              }
            }}
          >
            Copiar hash {hashLabel}
          </ContextMenu.Item>
          <ContextMenu.Separator className="context-menu__separator" />
          <ContextMenu.Item
            className="context-menu__item context-menu__item--danger"
            onSelect={() => onRemove(download.id)}
          >
            Remover
          </ContextMenu.Item>
        </ContextMenu.Content>
      </ContextMenu.Portal>
    </ContextMenu.Root>
  );
}
