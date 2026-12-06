import { useEffect, useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";

import { useSettingsStore } from "../../stores/settings";
import type { Settings } from "../../types";
import { Button } from "../ui/Button";
import { Modal } from "../ui/Modal";

interface SettingsModalProps {
  open: boolean;
  onClose: () => void;
}

export function SettingsModal({ open, onClose }: SettingsModalProps) {
  const settings = useSettingsStore((state) => state.settings);
  const load = useSettingsStore((state) => state.load);
  const save = useSettingsStore((state) => state.save);
  const [draft, setDraft] = useState<Settings | null>(null);

  useEffect(() => {
    if (open) {
      void load();
    }
  }, [open, load]);

  useEffect(() => {
    if (settings) {
      setDraft(settings);
    }
  }, [settings]);

  if (!open || !draft) {
    return null;
  }

  const patch = (values: Partial<Settings>) => setDraft({ ...draft, ...values });

  const pickFolder = async () => {
    const folder = await openDialog({ directory: true });
    if (typeof folder === "string") {
      patch({ downloadDir: folder });
    }
  };

  const submit = async () => {
    await save({
      downloadDir: draft.downloadDir,
      maxActiveDownloads: draft.maxActiveDownloads,
      connectionsPerDownload: draft.connectionsPerDownload,
      globalSpeedLimit: draft.globalSpeedLimit,
      clipboardMonitoring: draft.clipboardMonitoring,
      verifyHashByDefault: draft.verifyHashByDefault,
      openFolderOnComplete: draft.openFolderOnComplete,
    });
    onClose();
  };

  return (
    <Modal title="Configurações" onClose={onClose}>
      <label className="field">
        <span className="field__label">Pasta de downloads</span>
        <div className="field__row">
          <input
            className="input"
            value={draft.downloadDir}
            onChange={(event) => patch({ downloadDir: event.target.value })}
          />
          <Button variant="secondary" onClick={() => void pickFolder()}>
            Escolher
          </Button>
        </div>
      </label>

      <div className="field__row">
        <label className="field">
          <span className="field__label">Downloads simultâneos</span>
          <input
            className="input"
            type="number"
            min={1}
            max={10}
            value={draft.maxActiveDownloads}
            onChange={(event) =>
              patch({ maxActiveDownloads: Number(event.target.value) })
            }
          />
        </label>
        <label className="field">
          <span className="field__label">Conexões por download</span>
          <input
            className="input"
            type="number"
            min={1}
            max={32}
            value={draft.connectionsPerDownload}
            onChange={(event) =>
              patch({ connectionsPerDownload: Number(event.target.value) })
            }
          />
        </label>
      </div>

      <label className="field">
        <span className="field__label">Limite de velocidade (B/s)</span>
        <input
          className="input"
          type="number"
          min={0}
          placeholder="Ilimitado"
          value={draft.globalSpeedLimit ?? ""}
          onChange={(event) =>
            patch({
              globalSpeedLimit: event.target.value
                ? Number(event.target.value)
                : null,
            })
          }
        />
      </label>

      <label className="checkbox">
        <input
          type="checkbox"
          checked={draft.clipboardMonitoring}
          onChange={(event) => patch({ clipboardMonitoring: event.target.checked })}
        />
        Monitorar clipboard
      </label>
      <label className="checkbox">
        <input
          type="checkbox"
          checked={draft.verifyHashByDefault}
          onChange={(event) => patch({ verifyHashByDefault: event.target.checked })}
        />
        Verificar hash ao concluir
      </label>
      <label className="checkbox">
        <input
          type="checkbox"
          checked={draft.openFolderOnComplete}
          onChange={(event) => patch({ openFolderOnComplete: event.target.checked })}
        />
        Abrir pasta ao concluir
      </label>

      <div className="modal-card__actions">
        <Button variant="ghost" onClick={onClose}>
          Cancelar
        </Button>
        <Button variant="primary" onClick={() => void submit()}>
          Salvar
        </Button>
      </div>
    </Modal>
  );
}
