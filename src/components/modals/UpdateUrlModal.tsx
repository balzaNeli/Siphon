import { useState } from "react";

import { errorText } from "../../lib/actions";
import { ipc } from "../../lib/ipc";
import { Button } from "../ui/Button";

interface UpdateUrlModalProps {
  downloadId: string;
  onClose: () => void;
}

export function UpdateUrlModal({ downloadId, onClose }: UpdateUrlModalProps) {
  const [url, setUrl] = useState("");
  const [error, setError] = useState<string | null>(null);

  const submit = async () => {
    const trimmed = url.trim();
    if (!/^https?:\/\/\S+$/i.test(trimmed)) {
      setError("Use uma URL http ou https");
      return;
    }
    try {
      await ipc.updateUrl(downloadId, trimmed);
    } catch (failure) {
      setError(errorText(failure));
      return;
    }
    onClose();
  };

  return (
    <div className="modal-overlay" role="dialog" aria-modal="true" aria-label="Atualizar URL">
      <div className="modal-card">
        <h2 className="modal-card__title">Atualizar URL</h2>
        <p className="modal-card__hint">O progresso já baixado será mantido.</p>
        <label className="field">
          <span className="field__label">Nova URL</span>
          <input
            className="input"
            value={url}
            onChange={(event) => {
              setUrl(event.target.value);
              setError(null);
            }}
            autoFocus
          />
        </label>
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
            Atualizar
          </Button>
        </div>
      </div>
    </div>
  );
}
