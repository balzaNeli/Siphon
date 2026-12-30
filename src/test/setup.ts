import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { toast } from "sonner";
import { afterEach, beforeEach } from "vitest";

import { useDownloadsStore } from "../stores/downloads";
import { useSettingsStore } from "../stores/settings";
import { useToastsStore } from "../stores/toasts";

afterEach(() => {
  cleanup();
  useDownloadsStore.setState(useDownloadsStore.getInitialState(), true);
  useSettingsStore.setState(useSettingsStore.getInitialState(), true);
});

// Sonner keeps its toast state in a module-level store: reset it between tests
// so a toast from one test never renders inside the next one.
beforeEach(() => {
  useToastsStore.setState({ toasts: [] });
  toast.dismiss();
});

class ResizeObserverMock {
  private callback: ResizeObserverCallback;

  constructor(callback: ResizeObserverCallback) {
    this.callback = callback;
  }

  observe(target: Element): void {
    const rect = {
      width: 1000,
      height: 600,
      top: 0,
      left: 0,
      bottom: 600,
      right: 1000,
      x: 0,
      y: 0,
      toJSON: () => ({}),
    };
    const entry = {
      target,
      contentRect: rect,
      borderBoxSize: [{ inlineSize: 1000, blockSize: 600 }],
      contentBoxSize: [{ inlineSize: 1000, blockSize: 600 }],
      devicePixelContentBoxSize: [],
    } as unknown as ResizeObserverEntry;
    this.callback([entry], this as unknown as ResizeObserver);
  }

  unobserve(): void {}

  disconnect(): void {}
}

globalThis.ResizeObserver = ResizeObserverMock as unknown as typeof ResizeObserver;

// cmdk keeps the active item in view; jsdom has no layout engine.
Element.prototype.scrollIntoView = () => {};

class IntersectionObserverMock {
  root = null;
  rootMargin = "";
  thresholds: number[] = [];

  constructor(private callback: IntersectionObserverCallback) {}

  observe(target: Element): void {
    this.callback(
      [{ isIntersecting: true, target } as IntersectionObserverEntry],
      this as unknown as IntersectionObserver,
    );
  }

  unobserve(): void {}

  disconnect(): void {}

  takeRecords(): IntersectionObserverEntry[] {
    return [];
  }
}

globalThis.IntersectionObserver =
  IntersectionObserverMock as unknown as typeof IntersectionObserver;

// jsdom has no canvas backend; ShinyText already falls back when context is null.
HTMLCanvasElement.prototype.getContext = (() =>
  null) as unknown as typeof HTMLCanvasElement.prototype.getContext;

Object.defineProperty(HTMLElement.prototype, "clientHeight", {
  configurable: true,
  value: 600,
});
Object.defineProperty(HTMLElement.prototype, "clientWidth", {
  configurable: true,
  value: 1000,
});
Object.defineProperty(HTMLElement.prototype, "offsetHeight", {
  configurable: true,
  value: 600,
});
Object.defineProperty(HTMLElement.prototype, "offsetWidth", {
  configurable: true,
  value: 1000,
});
Element.prototype.getBoundingClientRect = function getBoundingClientRect() {
  return {
    width: 1000,
    height: 600,
    top: 0,
    left: 0,
    bottom: 600,
    right: 1000,
    x: 0,
    y: 0,
    toJSON: () => ({}),
  } as DOMRect;
};

