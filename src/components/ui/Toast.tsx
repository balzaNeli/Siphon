import { useEffect } from "react";

import { useToastsStore, type Toast as ToastData } from "../../stores/toasts";
import { Button } from "./Button";

const AUTO_DISMISS_MS = 5000;

export function Toast({ toast }: { toast: ToastData }) {
  const dismiss = useToastsStore((state) => state.dismiss);

  useEffect(() => {
    const timer = setTimeout(() => dismiss(toast.id), AUTO_DISMISS_MS);
    return () => clearTimeout(timer);
  }, [toast.id, dismiss]);

  return (
    <div className={`toast toast--${toast.kind}`} data-testid="toast" role="status">
      <div className="toast__content">
        <p className="toast__title">{toast.title}</p>
        {toast.message && <p className="toast__message">{toast.message}</p>}
      </div>
      {toast.action && (
        <Button
          variant="ghost"
          onClick={() => {
            toast.action?.run();
            dismiss(toast.id);
          }}
        >
          {toast.action.label}
        </Button>
      )}
      <button
        type="button"
        className="toast__close"
        aria-label="Fechar aviso"
        onClick={() => dismiss(toast.id)}
      >
        <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
          <path d="M2 2l6 6M8 2 2 8" stroke="currentColor" strokeWidth="1.2" />
        </svg>
      </button>
    </div>
  );
}

export function ToastViewport() {
  const toasts = useToastsStore((state) => state.toasts);
  return (
    <div className="toast-viewport">
      {toasts.map((toast) => (
        <Toast key={toast.id} toast={toast} />
      ))}
    </div>
  );
}
