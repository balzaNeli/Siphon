import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { vi } from "vitest";

import { useToastsStore } from "../../stores/toasts";
import { ToastViewport } from "./Toast";

it("shows a toast with an action and dismisses it after the action", async () => {
  const run = vi.fn();
  render(<ToastViewport />);

  act(() => {
    useToastsStore.getState().push({
      kind: "info",
      title: "URL copiada",
      action: { label: "Adicionar", run },
    });
  });

  await userEvent.click(screen.getByRole("button", { name: "Adicionar" }));

  expect(run).toHaveBeenCalledTimes(1);
  expect(screen.queryByTestId("toast")).not.toBeInTheDocument();
});
