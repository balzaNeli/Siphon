import { useDownloadsStore } from "../stores/downloads";
import { useToastsStore } from "../stores/toasts";
import { copyText } from "./clipboard";
import { ipc } from "./ipc";

export function errorText(error: unknown): string {
  if (error instanceof Error) {
    return error.message;
  }
  return String(error);
}

export function reportError(title: string, error: unknown): void {
  useToastsStore.getState().push({ kind: "error", title, message: errorText(error) });
}

/**
 * Runs an IPC action and surfaces a failure as an error toast instead of
 * leaving a rejected promise unhandled.
 */
export async function runAction(
  title: string,
  action: () => Promise<unknown>,
): Promise<boolean> {
  try {
    await action();
    return true;
  } catch (error) {
    reportError(title, error);
    return false;
  }
}

/** Copies a value and confirms it with a toast (menus close before feedback shows). */
export async function copyWithToast(value: string, title: string): Promise<void> {
  try {
    await copyText(value);
    useToastsStore.getState().push({ kind: "success", title });
  } catch (error) {
    reportError("Não foi possível copiar", error);
  }
}

/** Removes completed and cancelled downloads from the list, keeping the files. */
export async function clearFinishedDownloads(): Promise<void> {
  const cleared = await ipc.clearFinished();
  const { removeDownload } = useDownloadsStore.getState();
  for (const id of cleared) {
    removeDownload(id);
  }
}
