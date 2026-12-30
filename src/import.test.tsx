import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, vi } from "vitest";

import { App } from "./App";
import { useToastsStore } from "./stores/toasts";
import { downloadFixture, mockIpc } from "./test/ipc-mock";

let mocks: ReturnType<typeof mockIpc>;
beforeEach(() => {
  mocks = mockIpc();
});
afterEach(() => {
  vi.restoreAllMocks();
});

function dropLinks(text: string) {
  fireEvent.drop(window, {
    dataTransfer: { types: ["text/plain"], getData: () => text, files: [] },
  });
}

it("asks for each video format in order, resetting the form between videos", async () => {
  render(<App />);
  dropLinks("https://youtu.be/one\nhttps://youtu.be/two");
  expect(await screen.findByLabelText("URL")).toHaveValue("https://youtu.be/one");
  fireEvent.change(screen.getByLabelText("Formato"), { target: { value: "mp3" } });
  await act(async () => { fireEvent.click(screen.getByRole("button", { name: "Cancelar" })); });
  expect(screen.getByLabelText("URL")).toHaveValue("https://youtu.be/two");
  expect(screen.getByLabelText("Formato")).toHaveValue("mp4");
});

it("limits simultaneous probes across drops and summarizes failures per batch", async () => {
  let release!: () => void;
  const gate = new Promise<void>((resolve) => { release = resolve; });
  mocks.addDownload.mockImplementation(async () => {
    await gate;
    throw new Error("Falha de rede");
  });
  render(<App />);
  const links = Array.from({ length: 10 }, (_, i) => "https://a.com/" + i);
  await act(async () => {
    dropLinks(links.join("\n"));
    dropLinks("https://b.com/file");
  });
  const running = mocks.addDownload.mock.calls.length;
  await act(async () => release());
  expect(running).toBeGreaterThan(0);
  expect(running).toBeLessThanOrEqual(4);
  await waitFor(() => expect(mocks.addDownload).toHaveBeenCalledTimes(11));
  expect(useToastsStore.getState().toasts.filter((t) => t.kind === "error")).toHaveLength(2);
});

it("does not close the next video when a dismissed request completes", async () => {
  let finish!: () => void;
  const pending = new Promise<void>((resolve) => { finish = resolve; });
  mocks.addDownload.mockImplementation(async () => {
    await pending;
    return downloadFixture();
  });
  render(<App />);
  dropLinks("https://youtu.be/one\nhttps://youtu.be/two");
  fireEvent.click(await screen.findByRole("button", { name: "Adicionar" }));
  fireEvent.click(screen.getByRole("button", { name: "Cancelar" }));
  await act(async () => finish());
  expect(screen.queryByLabelText("URL")).toHaveValue("https://youtu.be/two");
});

it("reports command palette file errors by filename", async () => {
  const { container } = render(<App />);
  const file = new File([""], "quebrado.txt");
  vi.spyOn(file, "text").mockRejectedValue(new Error("Falha na leitura"));
  fireEvent.change(container.querySelector('input[type="file"][hidden]')!, { target: { files: [file] } });
  expect(await screen.findByText(/quebrado\.txt/)).toBeInTheDocument();
});

it("keeps the rest of an empty-state import after a probe fails and prompts for videos", async () => {
  mocks.addDownload.mockRejectedValueOnce(new Error("Falha de rede"));
  render(<App />);
  const file = new File(["https://a.com/f\nhttps://youtu.be/one\nhttps://b.com/f"], "links.txt");
  fireEvent.change(screen.getByTestId("batch-import-input"), { target: { files: [file] } });
  expect(await screen.findByLabelText("URL")).toHaveValue("https://youtu.be/one");
  expect(mocks.addDownload).toHaveBeenCalledWith("https://b.com/f");
  expect(mocks.addDownload).toHaveBeenCalledTimes(2);
});
