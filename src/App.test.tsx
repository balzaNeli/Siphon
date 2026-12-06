import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, vi } from "vitest";

import { App } from "./App";
import { mockIpc } from "./test/ipc-mock";

let mocks: ReturnType<typeof mockIpc>;

beforeEach(() => {
  mocks = mockIpc();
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

  await userEvent.click(screen.getByRole("button", { name: "Adicionar" }));
  expect(mocks.addDownload).toHaveBeenCalledWith("https://example.com/a.zip");
});
