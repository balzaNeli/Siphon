import { create } from "zustand";

export interface ToastAction {
  label: string;
  run: () => void;
}

export interface Toast {
  id: string;
  kind: "info" | "success" | "error";
  title: string;
  message?: string;
  action?: ToastAction;
}

interface ToastsState {
  toasts: Toast[];
  push: (toast: Omit<Toast, "id">) => string;
  dismiss: (id: string) => void;
}

let nextId = 0;

export const useToastsStore = create<ToastsState>((set) => ({
  toasts: [],
  push: (toast) => {
    const id = String(++nextId);
    set((state) => ({ toasts: [...state.toasts, { ...toast, id }] }));
    return id;
  },
  dismiss: (id) =>
    set((state) => ({ toasts: state.toasts.filter((toast) => toast.id !== id) })),
}));
