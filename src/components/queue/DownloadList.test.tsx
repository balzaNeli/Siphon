import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, vi } from "vitest";

import { useDownloadsStore } from "../../stores/downloads";
import { downloadFixture, mockIpc } from "../../test/ipc-mock";
import type { DownloadView } from "../../types";
import { DownloadList } from "./DownloadList";

function seedDownloads(count: number): void {
  const items: Record<string, DownloadView> = {};
  for (let i = 0; i < count; i++) {
    const id = `d${i}`;
    items[id] = downloadFixture({
      id,
      filename: `file-${i}.zip`,
      createdAt: count - i,
    });
  }
  useDownloadsStore.setState({
    items,
    order: Object.keys(items),
    statusFilter: "all",
    categoryFilter: null,
    search: "",
    selectedId: null,
  });
}

afterEach(() => {
  vi.restoreAllMocks();
});

it("renders only the virtualized window for 100 downloads", () => {
  seedDownloads(100);
  render(<DownloadList />);
  const rows = screen.getAllByTestId("download-row");
  expect(rows.length).toBeGreaterThan(0);
  expect(rows.length).toBeLessThan(100);
});

it("pauses a running download from its row action", async () => {
  const mocks = mockIpc();
  seedDownloads(1);
  render(<DownloadList />);
  await userEvent.click(screen.getByRole("button", { name: "Pausar" }));
  expect(mocks.pause).toHaveBeenCalledWith("d0");
});
