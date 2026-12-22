import { act, render, screen, waitFor } from "@testing-library/react";
import { afterEach, vi } from "vitest";

import { App } from "../App";
import { useDownloadsStore } from "../stores/downloads";
import { mockIpc } from "../test/ipc-mock";

// Captures the handler Tauri would register for native OS drops.
const native = vi.hoisted(() => ({
  handler: undefined as
    | ((event: { payload: Record<string, unknown> }) => void)
    | undefined,
}));

vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({
    onDragDropEvent: async (
      callback: (event: { payload: Record<string, unknown> }) => void,
    ) => {
      native.handler = callback;
      return () => {
        native.handler = undefined;
      };
    },
  }),
}));

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({ setProgressBar: async () => {} }),
  ProgressBarStatus: { None: "none", Normal: "normal" },
}));

function setTauri(): void {
  Object.defineProperty(window, "__TAURI_INTERNALS__", {
    configurable: true,
    value: {},
  });
}

function drop(type: "enter" | "over" | "leave" | "drop", paths: string[] = []): void {
  act(() =>
    native.handler?.({
      payload: { type, paths, position: { x: 1, y: 1 } },
    }),
  );
}

afterEach(() => {
  delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
  native.handler = undefined;
  vi.restoreAllMocks();
});

it("opens the overlay and enqueues a .torrent dropped by the OS", async () => {
  setTauri();
  const mocks = mockIpc();
  useDownloadsStore.setState({
    items: {},
    order: [],
    chunksById: {},
    selectedId: null,
  });
  render(<App />);
  await waitFor(() => expect(native.handler).toBeDefined());

  drop("enter", ["/tmp/ubuntu.torrent"]);
  expect(screen.getByTestId("drop-overlay")).toBeInTheDocument();

  drop("drop", ["/tmp/ubuntu.torrent"]);
  await waitFor(() =>
    expect(mocks.addDownload).toHaveBeenCalledWith("/tmp/ubuntu.torrent"),
  );
  expect(screen.queryByTestId("drop-overlay")).not.toBeInTheDocument();
});

it("imports the URLs of a .txt list dropped by the OS", async () => {
  setTauri();
  const mocks = mockIpc();
  mocks.readTextFile.mockResolvedValue(
    "https://a.example/1.zip\n# comentário\nhttps://b.example/2.zip",
  );
  useDownloadsStore.setState({
    items: {},
    order: [],
    chunksById: {},
    selectedId: null,
  });
  render(<App />);
  await waitFor(() => expect(native.handler).toBeDefined());

  drop("drop", ["/tmp/lista.txt"]);
  await waitFor(() => expect(mocks.readTextFile).toHaveBeenCalledWith("/tmp/lista.txt"));
  await waitFor(() =>
    expect(mocks.addDownload).toHaveBeenCalledWith("https://a.example/1.zip"),
  );
  expect(mocks.addDownload).toHaveBeenCalledWith("https://b.example/2.zip");
});

it("hides the overlay when the drag leaves", async () => {
  setTauri();
  mockIpc();
  render(<App />);
  await waitFor(() => expect(native.handler).toBeDefined());

  drop("enter", ["/tmp/ubuntu.torrent"]);
  expect(screen.getByTestId("drop-overlay")).toBeInTheDocument();
  drop("leave");
  expect(screen.queryByTestId("drop-overlay")).not.toBeInTheDocument();
});
