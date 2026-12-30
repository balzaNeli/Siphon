import { act, renderHook } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";

import { useDocumentVisible } from "./useDocumentVisible";

const setHidden = (hidden: boolean) => {
  Object.defineProperty(document, "hidden", {
    configurable: true,
    value: hidden,
  });
  document.dispatchEvent(new Event("visibilitychange"));
};

afterEach(() => {
  Reflect.deleteProperty(document, "hidden");
});

it("tracks whether the document is visible", () => {
  const { result } = renderHook(() => useDocumentVisible());
  expect(result.current).toBe(true);

  act(() => setHidden(true));
  expect(result.current).toBe(false);

  act(() => setHidden(false));
  expect(result.current).toBe(true);
});
