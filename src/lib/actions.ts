import { useToastsStore } from "../stores/toasts";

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
