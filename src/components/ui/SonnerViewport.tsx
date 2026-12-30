import { useLayoutEffect, useRef } from "react";
import { Toaster, toast } from "sonner";

import { useToastsStore, type Toast as ToastData } from "../../stores/toasts";

const AUTO_DISMISS_MS = 5000;

function ToastCard({
  toast: data,
  onAction,
  onClose,
}: {
  toast: ToastData;
  onAction: () => void;
  onClose: () => void;
}) {
  return (
    <div
      className={`app-toast app-toast--${data.kind}`}
      data-testid="app-toast"
      role={data.kind === "error" ? "alert" : "status"}
    >
      <div className="app-toast__content">
        <p className="app-toast__title">{data.title}</p>
        {data.message && <p className="app-toast__message">{data.message}</p>}
      </div>
      {data.action && (
        <button type="button" className="app-toast__action" onClick={onAction}>
          {data.action.label}
        </button>
      )}
      <button
        type="button"
        className="app-toast__close"
        aria-label="Fechar aviso"
        onClick={onClose}
      >
        <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
          <path d="M2 2l6 6M8 2 2 8" stroke="currentColor" strokeWidth="1.2" />
        </svg>
      </button>
    </div>
  );
}

/**
 * Bridges the existing toast store to sonner so the app keeps one notification
 * API while the rendering (stacking, swipe, auto-dismiss) comes from sonner.
 */
export function SonnerViewport() {
  const toasts = useToastsStore((state) => state.toasts);
  const dismiss = useToastsStore((state) => state.dismiss);
  const live = useRef(new Map<string, ToastData>());

  // Layout effect: the toast is in the DOM before the caller's `act` returns.
  useLayoutEffect(() => {
    for (const item of toasts) {
      if (live.current.get(item.id) === item) {
        continue;
      }
      live.current.set(item.id, item);
      const forget = () => {
        if (live.current.get(item.id) === item) {
          live.current.delete(item.id);
          dismiss(item.id);
        }
      };
      toast.custom(
        (sonnerId) => (
          <ToastCard
            toast={item}
            onAction={() => {
              item.action?.run();
              dismiss(item.id);
              toast.dismiss(sonnerId);
            }}
            onClose={() => {
              dismiss(item.id);
              toast.dismiss(sonnerId);
            }}
          />
        ),
        {
          id: item.id,
          duration: AUTO_DISMISS_MS,
          unstyled: true,
          // The card has its own close button; swipe would need pointer capture
          // that some webviews (and jsdom) do not implement.
          dismissible: false,
          onDismiss: forget,
          onAutoClose: forget,
        },
      );
    }
    for (const id of live.current.keys()) {
      if (!toasts.some((item) => item.id === id)) {
        live.current.delete(id);
        toast.dismiss(id);
      }
    }
  }, [toasts, dismiss]);

  return (
    <Toaster
      theme="dark"
      position="bottom-right"
      offset={{ bottom: 44, right: 16 }}
      gap={8}
      toastOptions={{ unstyled: true }}
    />
  );
}





