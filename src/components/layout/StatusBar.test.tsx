import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, vi } from "vitest";

import { useDownloadsStore } from "../../stores/downloads";
import { useSettingsStore } from "../../stores/settings";
import { mockIpc } from "../../test/ipc-mock";
import { StatusBar } from "./StatusBar";

afterEach(() => {
  vi.restoreAllMocks();
  useSettingsStore.setState({ settings: null, lastSpeedLimit: null });
});

it("shows totals from telemetry and toggles the limiter", async () => {
  const mocks = mockIpc();
  useDownloadsStore.setState({
    totals: { downBps: 1_500_000, upBps: 0, activeConnections: 6 },
  });

  render(<StatusBar />);

  expect(screen.getByText("↓ 1.5 MB/s")).toBeInTheDocument();
  expect(screen.getByText("6 conexões")).toBeInTheDocument();

  await userEvent.click(screen.getByRole("button", { name: /limitador/i }));
  expect(mocks.saveSettings).toHaveBeenCalledWith({ globalSpeedLimit: 1_000_000 });
});
