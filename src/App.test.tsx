import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, vi } from "vitest";

import { App } from "./App";
import { useDownloadsStore } from "./stores/downloads";
import { downloadFixture, mockIpc } from "./test/ipc-mock";

let mocks: ReturnType<typeof mockIpc>;

beforeEach(() => {
  mocks = mockIpc();
  useDownloadsStore.setState({ items: {}, order: [], chunksById: {}, selectedId: null });
});

afterEach(() => {
  vi.restoreAllMocks();
});

it("renders the Siphon brand", async () => {
  render(<App />);
  expect(screen.getByText("Siphon")).toBeInTheDocument();
  await waitFor(() => expect(mocks.listDownloads).toHaveBeenCalled());
});

it("renders the four shell regions", async () => {
  render(<App />);
  for (const id of ["title-bar", "toolbar", "sidebar", "queue-canvas", "status-bar"]) {
    expect(screen.getByTestId(id)).toBeInTheDocument();
  }
  await waitFor(() => expect(mocks.listDownloads).toHaveBeenCalled());
});

it("suppresses the webview context menu", () => {
  render(<App />);
  const notCancelled = fireEvent.contextMenu(window);
  expect(notCancelled).toBe(false);
});

it("offers to open the folder when a download completes", async () => {
  render(<App />);
  await waitFor(() => expect(mocks.onStateChange).toHaveBeenCalled());
  useDownloadsStore.setState({
    items: { d1: downloadFixture({ id: "d1", filename: "movie.mp4" }) },
    order: ["d1"],
  });
  const callback = mocks.onStateChange.mock.calls[0]?.[0];
  act(() => callback?.({ id: "d1", state: "completed", error: null }));

  await userEvent.click(await screen.findByRole("button", { name: "Abrir pasta" }));
  expect(mocks.reveal).toHaveBeenCalledWith("d1");
});

it("opens the command palette with ctrl+k", async () => {
  render(<App />);
  fireEvent.keyDown(window, { key: "k", ctrlKey: true });
  expect(await screen.findByRole("dialog")).toBeInTheDocument();
  expect(screen.getByPlaceholderText("Digite um comando…")).toBeInTheDocument();
});

it("opens settings from the toolbar", async () => {
  render(<App />);
  await userEvent.click(screen.getByRole("button", { name: "Configurações" }));
  expect(
    await screen.findByRole("dialog", { name: "Configurações" }),
  ).toBeInTheDocument();
});

it("offers to add a clipboard url", async () => {
  render(<App />);
  await waitFor(() => expect(mocks.onClipboardUrl).toHaveBeenCalled());

  const callback = mocks.onClipboardUrl.mock.calls[0]?.[0];
  act(() => callback?.("https://example.com/a.zip"));

  await userEvent.click(await screen.findByRole("button", { name: "Adicionar" }));
  expect(mocks.addDownload).toHaveBeenCalledWith("https://example.com/a.zip");
  await waitFor(() =>
    expect(useDownloadsStore.getState().items["d1"]).toBeDefined(),
  );
});

it("reports a failed clipboard add instead of swallowing it", async () => {
  mocks.addDownload.mockRejectedValue("probe failed with HTTP 404");
  render(<App />);
  await waitFor(() => expect(mocks.onClipboardUrl).toHaveBeenCalled());
  const callback = mocks.onClipboardUrl.mock.calls[0]?.[0];
  act(() => callback?.("https://example.com/missing.zip"));

  await userEvent.click(await screen.findByRole("button", { name: "Adicionar" }));
  expect(await screen.findByText("probe failed with HTTP 404")).toBeInTheDocument();
});

it("reports failed actions with a toast", async () => {
  mocks.listDownloads.mockResolvedValue([downloadFixture({ state: "downloading" })]);
  mocks.pause.mockRejectedValue("download not found");
  render(<App />);
  await userEvent.click(await screen.findByRole("button", { name: "Pausar" }));
  expect(await screen.findByText("download not found")).toBeInTheDocument();
});

it("reloads the list when the backend asks for a resync", async () => {
  render(<App />);
  await waitFor(() => expect(mocks.onResync).toHaveBeenCalled());
  mocks.listDownloads.mockClear();
  const callback = mocks.onResync.mock.calls[0]?.[0];
  act(() => callback?.());
  await waitFor(() => expect(mocks.listDownloads).toHaveBeenCalled());
});

it("opens the add dialog to choose a format for a copied YouTube link", async () => {
  const youtube = "https://youtu.be/dQw4w9WgXcQ";
  render(<App />);
  await waitFor(() => expect(mocks.onClipboardUrl).toHaveBeenCalled());

  const callback = mocks.onClipboardUrl.mock.calls[0]?.[0];
  act(() => callback?.(youtube));

  await userEvent.click(await screen.findByRole("button", { name: "Escolher formato" }));
  expect(mocks.addDownload).not.toHaveBeenCalled();
  expect(await screen.findByRole("dialog", { name: "Adicionar download" })).toBeInTheDocument();
  expect(screen.getByLabelText("URL")).toHaveValue(youtube);
  expect(screen.getByLabelText("Formato")).toHaveValue("mp4");
});
