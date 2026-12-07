import { afterEach, expect, it, vi } from "vitest";

import { copyText } from "./clipboard";

afterEach(() => {
  vi.restoreAllMocks();
  // The clipboard is stubbed per test; drop it so later tests start clean.
  Object.defineProperty(navigator, "clipboard", {
    configurable: true,
    value: undefined,
  });
});

it("writes through the async clipboard api", async () => {
  const writeText = vi.fn().mockResolvedValue(undefined);
  Object.defineProperty(navigator, "clipboard", {
    configurable: true,
    value: { writeText },
  });

  await copyText("abc");

  expect(writeText).toHaveBeenCalledWith("abc");
});

it("falls back to a temporary textarea when the api is missing", async () => {
  const execCommand = vi.fn().mockReturnValue(true);
  Object.defineProperty(document, "execCommand", {
    configurable: true,
    value: execCommand,
  });

  await copyText("fallback");

  expect(execCommand).toHaveBeenCalledWith("copy");
});

it("rejects instead of pretending a failed fallback copied", async () => {
  Object.defineProperty(document, "execCommand", {
    configurable: true,
    value: vi.fn().mockReturnValue(false),
  });

  await expect(copyText("nope")).rejects.toThrow("Clipboard unavailable");
});
