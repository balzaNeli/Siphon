import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, vi } from "vitest";

import { App } from "../App";
import { useDownloadsStore } from "../stores/downloads";
import { downloadFixture, mockIpc } from "../test/ipc-mock";

async function renderQueue() {
  const mocks = mockIpc();
  const items = {
    d1: downloadFixture({ id: "d1", createdAt: 3 }),
    d2: downloadFixture({ id: "d2", createdAt: 2 }),
    d3: downloadFixture({ id: "d3", createdAt: 1 }),
  };
  mocks.listDownloads.mockResolvedValue(Object.values(items));
  useDownloadsStore.setState({
    items,
    order: ["d1", "d2", "d3"],
    selectedId: "d1",
    statusFilter: "all",
    categoryFilter: null,
    search: "",
  });
  await act(async () => { render(<App />); });
  return mocks;
}

afterEach(() => {
  vi.restoreAllMocks();
});

it("suspends queue shortcuts in the inspector URL dialog", async () => {
  await renderQueue();
  fireEvent.click(screen.getByRole("button", { name: "Atualizar URL" }));
  fireEvent.keyDown(window, { key: "Delete" });
  expect(screen.queryByText("Remover download?")).not.toBeInTheDocument();
  fireEvent.keyDown(window, { key: "Escape" });
  expect(useDownloadsStore.getState().selectedId).toBe("d1");
});

it("pauses, navigates and asks before deleting", async () => {
  const mocks = await renderQueue();

  fireEvent.keyDown(window, { key: " " });
  expect(mocks.pause).toHaveBeenCalledWith("d1");

  fireEvent.keyDown(window, { key: "ArrowDown" });
  expect(useDownloadsStore.getState().selectedId).toBe("d2");

  fireEvent.keyDown(window, { key: "Delete" });
  expect(screen.getByText("Remover download?")).toBeInTheDocument();
});

it("opens add url with ctrl+v and suspends shortcuts while the modal is open", async () => {
  const mocks = await renderQueue();

  fireEvent.keyDown(window, { key: "v", ctrlKey: true });
  expect(screen.getByLabelText("URL")).toBeInTheDocument();

  fireEvent.keyDown(window, { key: " " });
  expect(mocks.pause).not.toHaveBeenCalled();
});
