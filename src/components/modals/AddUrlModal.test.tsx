import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { afterEach, vi } from "vitest";

import { mockIpc } from "../../test/ipc-mock";
import { AddUrlModal } from "./AddUrlModal";

vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));

afterEach(() => {
  vi.restoreAllMocks();
});

it("rejects invalid urls and adds valid ones", async () => {
  const mocks = mockIpc();
  render(<AddUrlModal open onClose={() => {}} />);

  await userEvent.type(screen.getByLabelText("URL"), "ftp://example.com/x");
  await userEvent.click(screen.getByRole("button", { name: "Adicionar" }));

  expect(screen.getByRole("alert")).toHaveTextContent("magnet");
  expect(mocks.addDownload).not.toHaveBeenCalled();

  await userEvent.clear(screen.getByLabelText("URL"));
  await userEvent.type(screen.getByLabelText("URL"), "https://example.com/x.zip");
  await userEvent.click(screen.getByRole("button", { name: "Adicionar" }));

  expect(mocks.addDownload).toHaveBeenCalledWith("https://example.com/x.zip");
});

it("adds a download with optional destination and expected hash", async () => {
  const mocks = mockIpc();
  render(<AddUrlModal open onClose={() => {}} />);

  await userEvent.type(screen.getByLabelText("URL"), "https://example.com/x.zip");
  await userEvent.click(screen.getByText("Opções"));
  await userEvent.type(screen.getByLabelText("Pasta de destino"), "C:/dl");
  await userEvent.type(
    screen.getByLabelText("Hash esperado"),
    " 900150983CD24FB0D6963F7D28E17F72 ",
  );
  await userEvent.selectOptions(screen.getByLabelText("Algoritmo"), "md5");
  await userEvent.click(screen.getByRole("button", { name: "Adicionar" }));

  expect(mocks.addDownload).toHaveBeenCalledWith("https://example.com/x.zip", {
    destinationDir: "C:/dl",
    expectedHash: "900150983cd24fb0d6963f7d28e17f72",
    hashAlgo: "md5",
  });
});

it("rejects a checksum with the wrong length before calling the backend", async () => {
  const mocks = mockIpc();
  render(<AddUrlModal open onClose={() => {}} />);
  await userEvent.type(screen.getByLabelText("URL"), "  https://example.com/x.zip  ");
  await userEvent.click(screen.getByText("Opções"));
  await userEvent.type(screen.getByLabelText("Hash esperado"), "abc");
  await userEvent.click(screen.getByRole("button", { name: "Adicionar" }));
  expect(screen.getByRole("alert")).toHaveTextContent("64");
  expect(mocks.addDownload).not.toHaveBeenCalled();
});

it("adds magnet links as they are", async () => {
  const mocks = mockIpc();
  render(<AddUrlModal open onClose={() => {}} />);
  const magnet = "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567&dn=pack";
  await userEvent.type(screen.getByLabelText("URL"), magnet);
  await userEvent.click(screen.getByRole("button", { name: "Adicionar" }));
  expect(mocks.addDownload).toHaveBeenCalledWith(magnet);
});

it("opens a .torrent file from disk", async () => {
  const mocks = mockIpc();
  vi.mocked(openDialog).mockResolvedValue("/home/me/linux.torrent");
  render(<AddUrlModal open onClose={() => {}} />);
  await userEvent.click(screen.getByRole("button", { name: "Abrir .torrent…" }));
  expect(await screen.findByDisplayValue("/home/me/linux.torrent")).toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "Adicionar" }));
  expect(mocks.addDownload).toHaveBeenCalledWith("/home/me/linux.torrent");
});

it("captures the video of a page when asked", async () => {
  const mocks = mockIpc();
  render(<AddUrlModal open onClose={() => {}} />);
  await userEvent.type(screen.getByLabelText("URL"), "https://video.example/watch?v=1");
  await userEvent.click(screen.getByText("Opções"));
  await userEvent.selectOptions(screen.getByLabelText("Tipo"), "media");
  expect(screen.queryByLabelText("Hash esperado")).not.toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "Adicionar" }));
  expect(mocks.addDownload).toHaveBeenCalledWith("https://video.example/watch?v=1", {
    kind: "media",
  });
});
