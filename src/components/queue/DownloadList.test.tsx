import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, vi } from "vitest";

import { useDownloadsStore } from "../../stores/downloads";
import { chunkFixture, downloadFixture, mockIpc } from "../../test/ipc-mock";
import type { DownloadView } from "../../types";
import { DownloadList } from "./DownloadList";

function seedDownloads(
  count: number,
  overrides: Partial<DownloadView> = {},
): void {
  const items: Record<string, DownloadView> = {};
  for (let i = 0; i < count; i++) {
    const id = `d${i}`;
    items[id] = downloadFixture({
      id,
      filename: `file-${i}.zip`,
      createdAt: count - i,
      ...overrides,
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

it("renders dense rows in compact mode", () => {
  seedDownloads(3);
  useDownloadsStore.setState({ compact: true });
  render(<DownloadList />);
  expect(screen.getAllByTestId("download-row")[0]).toHaveClass("download-row--compact");
});

it("opens the row context menu with its quick actions", async () => {
  mockIpc();
  seedDownloads(1);
  await act(async () => { render(<DownloadList />); });
  fireEvent.contextMenu(screen.getByTestId("download-row"));
  expect(await screen.findByText("Copiar URL")).toBeInTheDocument();
  expect(screen.getByText("Abrir pasta do arquivo")).toBeInTheDocument();
  expect(screen.getByText("Remover")).toBeInTheDocument();
});

it("adds a row to the batch selection with ctrl+click", async () => {
  mockIpc();
  seedDownloads(2);
  await act(async () => { render(<DownloadList />); });
  const rows = screen.getAllByTestId("download-row");
  fireEvent.click(rows[0] as HTMLElement, { ctrlKey: true });
  expect(useDownloadsStore.getState().selectedIds).toEqual(["d0"]);
  expect(await screen.findByText("1 selecionado")).toBeInTheDocument();
});

it("renders only the virtualized window for 100 downloads", async () => {
  mockIpc();
  seedDownloads(100);
  await act(async () => { render(<DownloadList />); });
  const rows = screen.getAllByTestId("download-row");
  expect(rows.length).toBeGreaterThan(0);
  expect(rows.length).toBeLessThan(100);
});

it("renders the per-connection chunk map of a row", async () => {
  const mocks = mockIpc();
  mocks.chunks.mockResolvedValue([
    chunkFixture({
      index: 0,
      start: 0,
      end: 60,
      downloaded: 60,
      status: "done",
    }),
    chunkFixture({
      index: 1,
      start: 60,
      end: 100,
      downloaded: 10,
      status: "active",
    }),
  ]);
  seedDownloads(1);
  render(<DownloadList />);

  await waitFor(() => expect(mocks.chunks).toHaveBeenCalledWith("d0"));
  expect(await screen.findByTestId("chunk-map")).toBeInTheDocument();
  expect(screen.getAllByTestId("chunk-segment")).toHaveLength(2);
});

it("selects a row on click", async () => {
  mockIpc();
  seedDownloads(1);
  await act(async () => { render(<DownloadList />); });
  await userEvent.click(screen.getByTestId("download-row"));
  expect(useDownloadsStore.getState().selectedId).toBe("d0");
});

it("confirms before restarting a failed download", async () => {
  const mocks = mockIpc();
  seedDownloads(1, { state: "failed" });
  render(<DownloadList />);

  await userEvent.click(screen.getByRole("button", { name: "Reiniciar download" }));
  expect(screen.getByText("Reiniciar download?")).toBeInTheDocument();

  await userEvent.click(screen.getByRole("button", { name: "Reiniciar" }));
  expect(mocks.restart).toHaveBeenCalledWith("d0");
});

it("pauses a running download from its row action", async () => {
  const mocks = mockIpc();
  seedDownloads(1);
  render(<DownloadList />);
  await userEvent.click(screen.getByRole("button", { name: "Pausar" }));
  expect(mocks.pause).toHaveBeenCalledWith("d0");
});

it("labels each row with its protocol and never polls chunks of torrents", async () => {
  const mocks = mockIpc();
  useDownloadsStore.setState({
    items: {
      t: downloadFixture({
        id: "t",
        filename: "pack",
        protocol: "torrent",
        createdAt: 3,
      }),
      m: downloadFixture({
        id: "m",
        filename: "Clip.mp4",
        protocol: "media",
        createdAt: 2,
      }),
      h: downloadFixture({
        id: "h",
        filename: "a.zip",
        protocol: "http",
        createdAt: 1,
      }),
    },
    order: ["t", "m", "h"],
    statusFilter: "all",
    categoryFilter: null,
    search: "",
    selectedId: null,
  });
  render(<DownloadList />);
  expect(screen.getByText("BT")).toBeInTheDocument();
  expect(screen.getByText("MÍDIA")).toBeInTheDocument();
  expect(screen.getByText("HTTP")).toBeInTheDocument();
  await waitFor(() => expect(mocks.chunks).toHaveBeenCalledWith("h"));
  expect(mocks.chunks).not.toHaveBeenCalledWith("t");
  expect(mocks.chunks).not.toHaveBeenCalledWith("m");
});
