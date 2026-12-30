import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";

import { EmptyState } from "./EmptyState";

it("welcomes with the three interactive cards", () => {
  render(<EmptyState onAddUrl={vi.fn()} />);

  expect(screen.getAllByText(/pronto para puxar da web/i).length).toBeGreaterThan(0);
  expect(screen.getByRole("button", { name: /colar url/i })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /importar em lote/i })).toBeInTheDocument();
  expect(
    screen.getByLabelText(/capacidade do motor: 32 conexões/i),
  ).toBeInTheDocument();
});

it("opens the add dialog from the paste card", async () => {
  const onAddUrl = vi.fn();
  render(<EmptyState onAddUrl={onAddUrl} />);

  await userEvent.click(screen.getByRole("button", { name: /colar url/i }));

  expect(onAddUrl).toHaveBeenCalledTimes(1);
});

it("forwards every valid link of an imported .txt file to the batch queue", async () => {
  const onSources = vi.fn();
  render(<EmptyState onAddUrl={vi.fn()} onSources={onSources} />);
  const file = new File(
    ["https://a.com/1.zip\nhttps://a.com/2.zip\nnot a url\n"],
    "links.txt",
    { type: "text/plain" },
  );

  fireEvent.change(screen.getByTestId("batch-import-input"), {
    target: { files: [file] },
  });

  await waitFor(() => expect(onSources).toHaveBeenCalledWith([
    "https://a.com/1.zip", "https://a.com/2.zip",
  ]));
});
