import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { vi } from "vitest";

import { useToastsStore } from "../../stores/toasts";
import { SonnerViewport } from "./SonnerViewport";

it("first toast runs its action", async () => {
  const run = vi.fn();
  render(<SonnerViewport />);
  act(() => {
    useToastsStore.getState().push({
      kind: "info",
      title: "URL copiada",
      action: { label: "Adicionar", run },
    });
  });
  await userEvent.click(await screen.findByRole("button", { name: "Adicionar" }));
  expect(run).toHaveBeenCalledTimes(1);
});

it("second toast still renders after the first was dismissed", async () => {
  const run = vi.fn();
  render(<SonnerViewport />);
  act(() => {
    useToastsStore.getState().push({
      kind: "error",
      title: "Falhou",
      action: { label: "Tentar novamente", run },
    });
  });
  await userEvent.click(
    await screen.findByRole("button", { name: "Tentar novamente" }),
  );
  expect(run).toHaveBeenCalledTimes(1);
});
