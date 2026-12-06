import { useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";

import { useDownloadsStore } from "../../stores/downloads";
import type { AddOptions } from "../../types";
import { Button } from "../ui/Button";
import { Modal } from "../ui/Modal";

interface AddUrlModalProps {
  open: boolean;
  onClose: () => void;
}

export function AddUrlModal({ open, onClose }: AddUrlModalProps) {
  const [url, setUrl] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [showOptions, setShowOptions] = useState(false);
  const [destinationDir, setDestinationDir] = useState("");
  const [expectedHash, setExpectedHash] = useState("");
  const [hashAlgo, setHashAlgo] = useState<"sha256" | "md5">("sha256");

  if (!open) {
    return null;
  }

  const pickFolder = async () => {
    const folder = await openDialog({ directory: true });
    if (typeof folder === "string") {
      setDestinationDir(folder);
    }
  };

  const submit = async () => {
    if (!/^https?:\/\/\S+$/i.test(url)) {
      setError("Use uma URL http ou https");
      return;
    }
    const options: AddOptions = {};
    if (destinationDir) {
      options.destinationDir = destinationDir;
    }
    if (expectedHash) {
      options.expectedHash = expectedHash;
      options.hashAlgo = hashAlgo;
    }
    try {
      if (Object.keys(options).length > 0) {
        await useDownloadsStore.getState().addDownload(url, options);
      } else {
        await useDownloadsStore.getState().addDownload(url);
      }
      onClose();
    } catch (failure) {
      setError(String(failure));
    }
  };

  return (
    <Modal title="Adicionar download" onClose={onClose}>
      <label className="field">
        <span className="field__label">URL</span>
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

      <button
        type="button"
        className="btn btn--ghost options-toggle"
        onClick={() => setShowOptions((value) => !value)}
      >
        Opções
      </button>

      {showOptions && (
        <div className="options-panel">
          <label className="field">
            <span className="field__label">Pasta de destino</span>
            <div className="field__row">
              <input
                className="input"
                value={destinationDir}
                onChange={(event) => setDestinationDir(event.target.value)}
              />
              <Button variant="secondary" onClick={() => void pickFolder()}>
                Escolher
              </Button>
            </div>
          </label>
          <label className="field">
            <span className="field__label">Hash esperado</span>
            <input
              className="input"
              value={expectedHash}
              onChange={(event) => setExpectedHash(event.target.value)}
            />
          </label>
          <label className="field">
            <span className="field__label">Algoritmo</span>
            <select
              className="input"
              value={hashAlgo}
              onChange={(event) => setHashAlgo(event.target.value as "sha256" | "md5")}
            >
              <option value="sha256">SHA-256</option>
              <option value="md5">MD5</option>
            </select>
          </label>
        </div>
      )}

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
          Adicionar
        </Button>
      </div>
    </Modal>
  );
}
