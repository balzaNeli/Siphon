import { useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";

import { errorText, reportError } from "../../lib/actions";
import {
  INVALID_SOURCE,
  isTorrentSource,
  isValidSource,
  isYouTubeUrl,
} from "../../lib/sources";
import { useDownloadsStore } from "../../stores/downloads";
import type { AddOptions, SourceKind } from "../../types";
import { Button } from "../ui/Button";
import { Modal } from "../ui/Modal";
import { type FormatChoice, MediaFormatField } from "./MediaFormatField";

const HASH_LENGTH = { sha256: 64, md5: 32 } as const;

/** Returns the normalized hex digest, or an error message for the user. */
export function normalizeHash(
  value: string,
  algo: "sha256" | "md5",
): { hash: string } | { error: string } {
  const hash = value.trim().toLowerCase();
  const length = HASH_LENGTH[algo];
  if (!/^[0-9a-f]+$/.test(hash) || hash.length !== length) {
    return {
      error: `O hash ${algo.toUpperCase()} deve ter ${length} dígitos hexadecimais`,
    };
  }
  return { hash };
}

interface AddUrlModalProps {
  open: boolean;
  onClose: () => void;
  /** Prefills the URL, e.g. a YouTube link that still needs a format. */
  initialUrl?: string;
}

export function AddUrlModal({ open, onClose, initialUrl = "" }: AddUrlModalProps) {
  const [url, setUrl] = useState(initialUrl);
  const [error, setError] = useState<string | null>(null);
  const [showOptions, setShowOptions] = useState(false);
  const [destinationDir, setDestinationDir] = useState("");
  const [expectedHash, setExpectedHash] = useState("");
  const [hashAlgo, setHashAlgo] = useState<"sha256" | "md5">("sha256");
  const [kind, setKind] = useState<SourceKind>("auto");
  // null until the user picks one: YouTube defaults to MP4, other captures to "best".
  const [formatChoice, setFormatChoice] = useState<FormatChoice | null>(null);

  if (!open) {
    return null;
  }

  const youtube = isYouTubeUrl(url.trim());
  const isCapture = youtube || kind === "media";
  const format: FormatChoice = formatChoice ?? (youtube ? "mp4" : "best");
  // Torrents verify every piece and captures have no reference file: no checksum.
  const acceptsChecksum = !isCapture && !isTorrentSource(url.trim());

  const pickTorrent = async () => {
    try {
      const file = await openDialog({
        multiple: false,
        filters: [{ name: "Torrent", extensions: ["torrent"] }],
      });
      if (typeof file === "string") {
        setUrl(file);
        setError(null);
      }
    } catch (failure) {
      reportError("Não foi possível abrir o arquivo", failure);
    }
  };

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
    if (!isValidSource(trimmedUrl)) {
      setError(INVALID_SOURCE);
      return;
    }
    const options: AddOptions = {};
    if (isCapture) {
      options.kind = "media";
      if (format !== "best") {
        options.mediaFormat = format;
      }
    }
    if (destinationDir.trim()) {
      options.destinationDir = destinationDir.trim();
    }
    if (acceptsChecksum && expectedHash.trim()) {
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
      <div className="field">
        <label className="field__label" htmlFor="add-url">
          URL
        </label>
        <div className="field__row">
          <input
            id="add-url"
            className="input"
            placeholder="https://…, magnet:?… ou um arquivo .torrent"
            value={url}
            onChange={(event) => {
              setUrl(event.target.value);
              setError(null);
            }}
            data-initial-focus
          />
          <Button variant="secondary" onClick={() => void pickTorrent()}>
            Abrir .torrent…
          </Button>
        </div>
      </div>

      {isCapture && <MediaFormatField value={format} onChange={setFormatChoice} />}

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
            <span className="field__label">Tipo</span>
            <select
              className="input"
              value={kind}
              onChange={(event) => {
                setKind(event.target.value === "media" ? "media" : "auto");
                setError(null);
              }}
            >
              <option value="auto">Automático</option>
              <option value="media">Capturar vídeo (yt-dlp)</option>
            </select>
          </label>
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
          {acceptsChecksum && (
            <>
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
            </>
          )}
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
