import { useEffect, useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";

import { errorText, reportError } from "../../lib/actions";
import { useSettingsStore } from "../../stores/settings";
import type { Settings } from "../../types";
import { Button } from "../ui/Button";
import { Modal } from "../ui/Modal";
import { MediaToolsSection } from "./MediaToolsSection";

/** A blank path means "look the tool up on the system PATH". */
function optionalPath(raw: string | null): string | null {
  const trimmed = raw?.trim() ?? "";
  return trimmed ? trimmed : null;
}

/** Parses a number input, clamping it to the backend's accepted range. */
export function clampInput(raw: string, min: number, max: number, fallback: number): number {
  const value = Number.parseInt(raw, 10);
  if (Number.isNaN(value)) {
    return fallback;
  }
  return Math.min(max, Math.max(min, value));
}

interface SettingsModalProps {
  open: boolean;
  onClose: () => void;
}

export function SettingsModal({ open, onClose }: SettingsModalProps) {
  const settings = useSettingsStore((state) => state.settings);
  const load = useSettingsStore((state) => state.load);
  const save = useSettingsStore((state) => state.save);
  const [draft, setDraft] = useState<Settings | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [dirty, setDirty] = useState(false);

  useEffect(() => {
    if (!open) {
      setDraft(null);
      setDirty(false);
      return;
    }
    setError(null);
    load().catch((failure: unknown) => {
      reportError("Não foi possível carregar as configurações", failure);
    });
  }, [open, load]);

  useEffect(() => {
    if (open && settings && !dirty) {
      setDraft(settings);
    }
  }, [open, settings, dirty]);

  if (!open || !draft) {
    return null;
  }

  const patch = (values: Partial<Settings>) => {
    setDirty(true);
    setDraft({ ...draft, ...values });
    setError(null);
  };

  const pickFolder = async () => {
    try {
      const folder = await openDialog({ directory: true });
      if (typeof folder === "string") {
        patch({ downloadDir: folder });
      }
    } catch (failure) {
      reportError("Não foi possível escolher a pasta", failure);
    }
  };

  const submit = async () => {
    if (!draft.downloadDir.trim()) {
      setError("Escolha uma pasta de downloads");
      return;
    }
    try {
      await save({
        downloadDir: draft.downloadDir.trim(),
        maxActiveDownloads: draft.maxActiveDownloads,
        connectionsPerDownload: draft.connectionsPerDownload,
        globalSpeedLimit: draft.globalSpeedLimit,
        clipboardMonitoring: draft.clipboardMonitoring,
        verifyHashByDefault: draft.verifyHashByDefault,
        openFolderOnComplete: draft.openFolderOnComplete,
        ytDlpPath: optionalPath(draft.ytDlpPath),
        ffmpegPath: optionalPath(draft.ffmpegPath),
        torrentPortForwarding: draft.torrentPortForwarding,
      });
    } catch (failure) {
      setError(errorText(failure));
      return;
    }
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
              patch({
                maxActiveDownloads: clampInput(
                  event.target.value,
                  1,
                  10,
                  draft.maxActiveDownloads,
                ),
              })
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
              patch({
                connectionsPerDownload: clampInput(
                  event.target.value,
                  1,
                  32,
                  draft.connectionsPerDownload,
                ),
              })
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
              globalSpeedLimit:
                clampInput(event.target.value, 0, Number.MAX_SAFE_INTEGER, 0) || null,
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
      <label className="checkbox">
        <input
          type="checkbox"
          checked={draft.torrentPortForwarding}
          onChange={(event) => patch({ torrentPortForwarding: event.target.checked })}
        />
        Redirecionar porta UPnP para torrents (requer reinício)
      </label>

      <MediaToolsSection
        ytDlpPath={draft.ytDlpPath ?? ""}
        ffmpegPath={draft.ffmpegPath ?? ""}
        onChange={patch}
      />

      {error && (
        <p className="field__error" role="alert">
          {error}
        </p>
      )}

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
