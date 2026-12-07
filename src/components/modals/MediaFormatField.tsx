import { useEffect, useState } from "react";

import { ipc } from "../../lib/ipc";
import type { MediaFormat } from "../../types";

/** `best` keeps whatever yt-dlp picks; the others convert to that file. */
export type FormatChoice = MediaFormat | "best";

interface MediaFormatFieldProps {
  value: FormatChoice;
  onChange: (value: FormatChoice) => void;
}

/** MP4 / MP3 picker for a media capture. MP3 needs FFmpeg to convert the audio. */
export function MediaFormatField({ value, onChange }: MediaFormatFieldProps) {
  // null while unknown: MP3 stays available and the backend explains a missing FFmpeg.
  const [hasFfmpeg, setHasFfmpeg] = useState<boolean | null>(null);

  useEffect(() => {
    let cancelled = false;
    ipc
      .toolsStatus()
      .then((status) => {
        if (!cancelled) {
          setHasFfmpeg(status.ffmpeg !== null);
        }
      })
      .catch((failure: unknown) => {
        console.warn("could not check for FFmpeg", failure);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  const mp3Blocked = hasFfmpeg === false;

  useEffect(() => {
    if (mp3Blocked && value === "mp3") {
      onChange("mp4");
    }
  }, [mp3Blocked, value, onChange]);

  return (
    <div className="field">
      <label className="field__label" htmlFor="media-format">
        Formato
      </label>
      <select
        id="media-format"
        className="input"
        value={value}
        onChange={(event) => {
          const choice = event.target.value;
          onChange(choice === "mp3" || choice === "mp4" ? choice : "best");
        }}
      >
        <option value="mp4">Vídeo (MP4)</option>
        <option value="mp3" disabled={mp3Blocked}>
          Áudio (MP3)
        </option>
        <option value="best">Melhor qualidade (formato original)</option>
      </select>
      {mp3Blocked && <p className="field__hint">Instale o FFmpeg para baixar em MP3</p>}
    </div>
  );
}
