/** Outside the Tauri webview (tests, plain browser) the native APIs do not exist. */
export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}
