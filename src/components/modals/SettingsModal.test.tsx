import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, vi } from "vitest";

import { useSettingsStore } from "../../stores/settings";
import { mockIpc } from "../../test/ipc-mock";
import { SettingsModal, clampInput } from "./SettingsModal";

afterEach(() => {
  vi.restoreAllMocks();
  useSettingsStore.setState({ settings: null, lastSpeedLimit: null });
});

it("clamps numeric inputs and keeps the previous value when empty", () => {
  expect(clampInput("50", 1, 10, 3)).toBe(10);
  expect(clampInput("0", 1, 10, 3)).toBe(1);
  expect(clampInput("", 1, 10, 3)).toBe(3);
  expect(clampInput("7", 1, 10, 3)).toBe(7);
});

it("shows why saving failed and stays open", async () => {
  const mocks = mockIpc();
  mocks.saveSettings.mockRejectedValue("connections must be between 1 and 32");
  const onClose = vi.fn();
  render(<SettingsModal open onClose={onClose} />);
  await userEvent.click(await screen.findByRole("button", { name: "Salvar" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("connections must be");
  expect(onClose).not.toHaveBeenCalled();
});
