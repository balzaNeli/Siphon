import { useEffect, useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";

import { reportError } from "../../lib/actions";
import { ipc } from "../../lib/ipc";
import type { ToolInfo, ToolStatus } from "../../types";
import { Button } from "../ui/Button";

interface MediaToolsSectionProps {
  ytDlpPath: string;
  ffmpegPath: string;
  onChange: (values: { ytDlpPath?: string; ffmpegPath?: string }) => void;
}

function describe(name: string, tool: ToolInfo | null): string {
  if (!tool) {
    return `${name} não encontrado`;
  }
  return tool.version ? `${name} ${tool.version}` : `${name} (versão desconhecida)`;
}

/** Paths to the optional capture tools, plus what Siphon currently finds. */
export function MediaToolsSection({ ytDlpPath, ffmpegPath, onChange }: MediaToolsSectionProps) {
  const [status, setStatus] = useState<ToolStatus | null>(null);

  useEffect(() => {
    let cancelled = false;
    ipc
      .toolsStatus()
      .then((found) => {
        if (!cancelled) {
          setStatus(found);
        }
      })
      .catch((failure: unknown) => {
        reportError("Não foi possível verificar o yt-dlp e o FFmpeg", failure);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  const pick = async (field: "ytDlpPath" | "ffmpegPath") => {
    try {
      const file = await openDialog({ multiple: false });
      if (typeof file === "string") {
        onChange({ [field]: file });
      }
    } catch (failure) {
      reportError("Não foi possível escolher o arquivo", failure);
    }
  };

  return (
    <fieldset className="options-panel">
      <legend className="field__label">Captura de mídia</legend>
      {status && (
        <ul className="tool-status">
          <li>{describe("yt-dlp", status.ytDlp)}</li>
          <li>{describe("FFmpeg", status.ffmpeg)}</li>
        </ul>
      )}
      <div className="field">
        <label className="field__label" htmlFor="yt-dlp-path">
          Caminho do yt-dlp
        </label>
        <div className="field__row">
          <input
            id="yt-dlp-path"
            className="input"
            placeholder="Usar o PATH do sistema"
            value={ytDlpPath}
            onChange={(event) => onChange({ ytDlpPath: event.target.value })}
          />
          <Button variant="secondary" onClick={() => void pick("ytDlpPath")}>
            Escolher
          </Button>
        </div>
      </div>
      <div className="field">
        <label className="field__label" htmlFor="ffmpeg-path">
          Caminho do FFmpeg
        </label>
        <div className="field__row">
          <input
            id="ffmpeg-path"
            className="input"
            placeholder="Usar o PATH do sistema"
            value={ffmpegPath}
            onChange={(event) => onChange({ ffmpegPath: event.target.value })}
          />
          <Button variant="secondary" onClick={() => void pick("ffmpegPath")}>
            Escolher
          </Button>
        </div>
      </div>
    </fieldset>
  );
}
