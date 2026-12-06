import { useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";

import { errorText, reportError } from "../../lib/actions";
import { useDownloadsStore } from "../../stores/downloads";
import type { AddOptions } from "../../types";
import { Button } from "../ui/Button";
import { Modal } from "../ui/Modal";

const HASH_LENGTH = { sha256: 64, md5: 32 } as const;

/** Returns the normalized hex digest, or an error message for the user. */
export function normalizeHash(
  value: string,
  algo: "sha256" | "md5",
): { hash: string } | { error: string } {
  const hash = value.trim().toLowerCase();
  const length = HASH_LENGTH[algo];
  if (!/^[0-9a-f]+$/.test(hash) || hash.length !== length) {
    return { error: `O hash ${algo.toUpperCase()} deve ter ${length} dígitos hexadecimais` };
  }
  return { hash };
}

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
    try {
      const folder = await openDialog({ directory: true });
      if (typeof folder === "string") {
        setDestinationDir(folder);
      }
    } catch (failure) {
      reportError("Não foi possível escolher a pasta", failure);
    }
  };

  const submit = async () => {
    const trimmedUrl = url.trim();
    if (!/^https?:\/\/\S+$/i.test(trimmedUrl)) {
      setError("Use uma URL http ou https");
      return;
    }
    const options: AddOptions = {};
    if (destinationDir.trim()) {
      options.destinationDir = destinationDir.trim();
    }
    if (expectedHash.trim()) {
      const checked = normalizeHash(expectedHash, hashAlgo);
      if ("error" in checked) {
        setError(checked.error);
        return;
      }
      options.expectedHash = checked.hash;
      options.hashAlgo = hashAlgo;
    }
    try {
      if (Object.keys(options).length > 0) {
        await useDownloadsStore.getState().addDownload(trimmedUrl, options);
      } else {
        await useDownloadsStore.getState().addDownload(trimmedUrl);
      }
    } catch (failure) {
      setError(errorText(failure));
      return;
    }
    onClose();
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
              onChange={(event) => {
                setExpectedHash(event.target.value);
                setError(null);
              }}
            />
          </label>
          <label className="field">
            <span className="field__label">Algoritmo</span>
            <select
              className="input"
              value={hashAlgo}
              onChange={(event) => {
                setHashAlgo(event.target.value === "md5" ? "md5" : "sha256");
                setError(null);
              }}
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
