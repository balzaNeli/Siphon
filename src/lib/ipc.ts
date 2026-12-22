import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

import type {
  AddOptions,
  ChunkView,
  DownloadView,
  Settings,
  SettingsPatch,
  StateEvent,
  TelemetryBatch,
  ToolStatus,
} from "../types";

export const ipc = {
  listDownloads: () => invoke<DownloadView[]>("downloads_list"),
  addDownload: (url: string, options?: AddOptions) =>
    invoke<DownloadView>("download_add", { url, options: options ?? null }),
  pause: (id: string) => invoke<void>("download_pause", { id }),
  resume: (id: string) => invoke<void>("download_resume", { id }),
  cancel: (id: string) => invoke<void>("download_cancel", { id }),
  retry: (id: string) => invoke<void>("download_retry", { id }),
  restart: (id: string) => invoke<void>("download_restart", { id }),
  updateUrl: (id: string, url: string) =>
    invoke<void>("download_update_url", { id, url }),
  remove: (id: string, deleteFile: boolean) =>
    invoke<void>("download_remove", { id, deleteFile }),
  openFile: (id: string) => invoke<void>("download_open_file", { id }),
  reveal: (id: string) => invoke<void>("download_reveal", { id }),
  readTextFile: (path: string) => invoke<string>("read_text_file", { path }),
  chunks: (id: string) => invoke<ChunkView[]>("download_chunks", { id }),
  pauseAll: () => invoke<void>("download_pause_all"),
  resumeAll: () => invoke<void>("download_resume_all"),
  clearFinished: () => invoke<string[]>("download_clear_finished"),
  toolsStatus: () => invoke<ToolStatus>("tools_status"),
  getSettings: () => invoke<Settings>("settings_get"),
  saveSettings: (patch: SettingsPatch) =>
    invoke<Settings>("settings_set", { patch }),
  onTelemetry: (cb: (batch: TelemetryBatch) => void) =>
    listen<TelemetryBatch>("telemetry:batch", (event) => cb(event.payload)),
  onStateChange: (cb: (event: StateEvent) => void) =>
    listen<StateEvent>("download:state", (event) => cb(event.payload)),
  onClipboardUrl: (cb: (url: string) => void) =>
    listen<string>("clipboard:url", (event) => cb(event.payload)),
  onResync: (cb: () => void) => listen<null>("downloads:resync", () => cb()),
};
