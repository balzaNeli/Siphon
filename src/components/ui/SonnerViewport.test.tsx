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

it("announces errors and reflects replacement content for an existing id", async () => {
  render(<SonnerViewport />);
  const item = { id: "replace", kind: "error" as const, title: "Falha" };
  act(() => useToastsStore.setState({ toasts: [item] }));
  expect(await screen.findByRole("alert")).toHaveTextContent("Falha");
  act(() => useToastsStore.setState({ toasts: [{ ...item, title: "Nova falha" }] }));
  expect(await screen.findByText("Nova falha")).toBeInTheDocument();
});

it("releases expired notifications from the store", async () => {
  vi.useFakeTimers();
  try {
    render(<SonnerViewport />);
    act(() => {
      useToastsStore.getState().push({ kind: "info", title: "Aviso temporário" });
    });
    await act(() => vi.advanceTimersByTimeAsync(100));
    expect(screen.getByText("Aviso temporário")).toBeInTheDocument();
    await act(() => vi.advanceTimersByTimeAsync(5100));
    expect(useToastsStore.getState().toasts).toEqual([]);
  } finally {
    vi.useRealTimers();
  }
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
