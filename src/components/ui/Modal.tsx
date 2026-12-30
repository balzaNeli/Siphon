import { X } from "lucide-react";
import { useEffectEvent, useLayoutEffect, useRef, type ReactNode } from "react";
import { createPortal } from "react-dom";

interface ModalProps {
  title: string;
  onClose: () => void;
  children: ReactNode;
}

const FOCUSABLE =
  'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

const dialogs = new Set<HTMLElement>();

function syncLayers() {
  const top = Array.from(dialogs).at(-1);
  document.querySelector(".app-shell")?.toggleAttribute("inert", !!top);
  dialogs.forEach((card) => card.parentElement?.toggleAttribute("inert", card !== top));
}

export function Modal({ title, onClose, children }: ModalProps) {
  const cardRef = useRef<HTMLDivElement>(null);

  const close = useEffectEvent(onClose);
  useLayoutEffect(() => {
    const card = cardRef.current;
    if (!card) return;
    const previouslyFocused =
      document.activeElement instanceof HTMLElement ? document.activeElement : null;
    dialogs.add(card);
    syncLayers();
    const first = card.querySelector<HTMLElement>("[data-initial-focus]") ??
      card.querySelector<HTMLElement>(FOCUSABLE);
    first?.focus();

    const onKey = (event: KeyboardEvent) => {
      if (card.closest("[inert]")) return;
      if (event.key === "Escape") {
        event.stopPropagation();
        close();
        return;
      }
      if (event.key === "Tab") {
        const focusable = Array.from(card.querySelectorAll<HTMLElement>(FOCUSABLE));
        if (focusable.length === 0) {
          event.preventDefault();
          return;
        }
        const first = focusable[0]!;
        const last = focusable[focusable.length - 1]!;
        const outside = !card.contains(document.activeElement);
        if (event.shiftKey && (outside || document.activeElement === first)) {
          event.preventDefault();
          last.focus();
        } else if (!event.shiftKey && (outside || document.activeElement === last)) {
          event.preventDefault();
          first.focus();
        }
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
      dialogs.delete(card);
      syncLayers();
      if (!card.closest("[inert]")) previouslyFocused?.focus();
    };
  }, []);

  return createPortal(
    <div
      className="modal-overlay"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) {
          onClose();
        }
      }}
    >
      <div className="modal-card" ref={cardRef} role="dialog" aria-modal="true" aria-label={title}>
        <div className="modal-card__header">
          <h2 className="modal-card__title">{title}</h2>
          <button
            type="button"
            className="modal-card__close"
            aria-label="Fechar diálogo"
            onClick={onClose}
          >
            <X size={14} strokeWidth={1.7} aria-hidden="true" />
          </button>
        </div>
        {children}
      </div>
    </div>,
    document.body,
  );
}
