import { render, screen, waitFor } from "@testing-library/react";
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

const YOUTUBE = "https://www.youtube.com/watch?v=dQw4w9WgXcQ";

function withFfmpeg(mocks: ReturnType<typeof mockIpc>) {
  mocks.toolsStatus.mockResolvedValue({
    ytDlp: { path: "/usr/bin/yt-dlp", version: "2026.12.06" },
    ffmpeg: { path: "/usr/bin/ffmpeg", version: "7.1" },
  });
}

it("offers MP4 or MP3 for a YouTube link, MP4 first", async () => {
  const mocks = mockIpc();
  withFfmpeg(mocks);
  render(<AddUrlModal open onClose={() => {}} />);

  expect(screen.queryByLabelText("Formato")).not.toBeInTheDocument();
  await userEvent.type(screen.getByLabelText("URL"), YOUTUBE);

  const format = screen.getByLabelText("Formato");
  expect(format).toHaveValue("mp4");
  await waitFor(() =>
    expect(screen.getByRole("option", { name: "Áudio (MP3)" })).toBeEnabled(),
  );
  await userEvent.selectOptions(format, "mp3");
  await userEvent.click(screen.getByRole("button", { name: "Adicionar" }));

  expect(mocks.addDownload).toHaveBeenCalledWith(YOUTUBE, {
    kind: "media",
    mediaFormat: "mp3",
  });
});

it("sends MP4 by default for a YouTube link", async () => {
  const mocks = mockIpc();
  withFfmpeg(mocks);
  render(<AddUrlModal open onClose={() => {}} initialUrl={YOUTUBE} />);

  expect(screen.getByLabelText("URL")).toHaveValue(YOUTUBE);
  await userEvent.click(screen.getByRole("button", { name: "Adicionar" }));

  expect(mocks.addDownload).toHaveBeenCalledWith(YOUTUBE, {
    kind: "media",
    mediaFormat: "mp4",
  });
});

it("disables MP3 until FFmpeg is installed", async () => {
  mockIpc(); // the default mock has yt-dlp but no FFmpeg
  render(<AddUrlModal open onClose={() => {}} initialUrl={YOUTUBE} />);

  expect(await screen.findByText("Instale o FFmpeg para baixar em MP3")).toBeInTheDocument();
  expect(screen.getByRole("option", { name: "Áudio (MP3)" })).toBeDisabled();
});

it("keeps plain file links free of format choices", async () => {
  const mocks = mockIpc();
  render(<AddUrlModal open onClose={() => {}} initialUrl="https://example.com/x.zip" />);

  expect(screen.queryByLabelText("Formato")).not.toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "Adicionar" }));
  expect(mocks.addDownload).toHaveBeenCalledWith("https://example.com/x.zip");
});

it("lets a forced capture pick a format, keeping the best quality by default", async () => {
  const mocks = mockIpc();
  withFfmpeg(mocks);
  render(<AddUrlModal open onClose={() => {}} initialUrl="https://video.example/w/1" />);

  await userEvent.click(screen.getByText("Opções"));
  await userEvent.selectOptions(screen.getByLabelText("Tipo"), "media");
  expect(screen.getByLabelText("Formato")).toHaveValue("best");
  await userEvent.selectOptions(screen.getByLabelText("Formato"), "mp4");
  await userEvent.click(screen.getByRole("button", { name: "Adicionar" }));

  expect(mocks.addDownload).toHaveBeenCalledWith("https://video.example/w/1", {
    kind: "media",
    mediaFormat: "mp4",
  });
});
