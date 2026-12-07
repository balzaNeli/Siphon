import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";

import { CopyButton } from "./CopyButton";

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
  Object.defineProperty(navigator, "clipboard", {
    configurable: true,
    value: undefined,
  });
});

it("copies the value and confirms it, then resets after 1.5s", async () => {
  vi.useFakeTimers();
  const writeText = vi.fn().mockResolvedValue(undefined);
  Object.defineProperty(navigator, "clipboard", {
    configurable: true,
    value: { writeText },
  });

  render(<CopyButton value="abc" label="Copiar URL" />);
  const button = screen.getByRole("button", { name: "Copiar URL" });

  await act(async () => {
    fireEvent.click(button);
    await Promise.resolve();
  });

  expect(writeText).toHaveBeenCalledWith("abc");
  expect(screen.getByText("Copiado")).toBeInTheDocument();

  act(() => vi.advanceTimersByTime(1500));
  expect(screen.queryByText("Copiado")).not.toBeInTheDocument();
});
