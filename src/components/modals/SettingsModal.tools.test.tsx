import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, vi } from "vitest";

import { useSettingsStore } from "../../stores/settings";
import { mockIpc } from "../../test/ipc-mock";
import { SettingsModal } from "./SettingsModal";

afterEach(() => {
  vi.restoreAllMocks();
  useSettingsStore.setState({ settings: null, lastSpeedLimit: null });
});

it("shows which media tools were found", async () => {
  mockIpc();
  render(<SettingsModal open onClose={() => {}} />);
  expect(await screen.findByText("yt-dlp 2026.12.06")).toBeInTheDocument();
  expect(screen.getByText("FFmpeg não encontrado")).toBeInTheDocument();
});

it("saves tool paths, blank meaning the system PATH", async () => {
  const mocks = mockIpc();
  render(<SettingsModal open onClose={() => {}} />);
  await userEvent.type(await screen.findByLabelText("Caminho do yt-dlp"), "/opt/yt-dlp");
  await userEvent.click(screen.getByRole("button", { name: "Salvar" }));
  expect(mocks.saveSettings).toHaveBeenCalledWith(
    expect.objectContaining({ ytDlpPath: "/opt/yt-dlp", ffmpegPath: null }),
  );
});
