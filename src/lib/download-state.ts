import type { DownloadState } from "../types";

/** States a running transfer can be paused from. */
export const PAUSABLE_STATES: ReadonlySet<DownloadState> = new Set([
  "queued",
  "probing",
  "downloading",
  "retrying",
  "awaitingUrl",
]);

/** States that still hold a live connection or a pending request. */
export const ACTIVE_STATES: ReadonlySet<DownloadState> = new Set([
  "downloading",
  "probing",
  "retrying",
  "awaitingUrl",
  "verifying",
]);
