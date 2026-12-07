import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, vi } from "vitest";

import { useDownloadsStore } from "../../stores/downloads";
import { downloadFixture, mockIpc } from "../../test/ipc-mock";
import { Toolbar } from "./Toolbar";

afterEach(() => {
  vi.restoreAllMocks();
});

function renderToolbar() {
  render(<Toolbar onAddUrl={() => {}} onOpenSettings={() => {}} />);
}

it("clears completed and cancelled downloads from the list without touching the rest", async () => {
  const mocks = mockIpc();
  mocks.clearFinished.mockResolvedValue(["done", "dropped"]);
  useDownloadsStore.setState({
    items: {
      done: downloadFixture({ id: "done", state: "completed" }),
      dropped: downloadFixture({ id: "dropped", state: "cancelled" }),
      live: downloadFixture({ id: "live", state: "downloading" }),
    },
    order: ["done", "dropped", "live"],
    selectedId: "done",
  });
  renderToolbar();

  await userEvent.click(screen.getByRole("button", { name: "Limpar finalizados" }));

  expect(mocks.clearFinished).toHaveBeenCalledTimes(1);
  await waitFor(() => expect(useDownloadsStore.getState().order).toEqual(["live"]));
  expect(useDownloadsStore.getState().items.done).toBeUndefined();
  expect(useDownloadsStore.getState().items.dropped).toBeUndefined();
  expect(useDownloadsStore.getState().selectedId).toBeNull();
});

it("enables clearing when only cancelled downloads are left", () => {
  mockIpc();
  useDownloadsStore.setState({
    items: { dropped: downloadFixture({ id: "dropped", state: "cancelled" }) },
    order: ["dropped"],
  });
  renderToolbar();
  expect(screen.getByRole("button", { name: "Limpar finalizados" })).toBeEnabled();
});

it("disables clearing when nothing has finished", () => {
  mockIpc();
  useDownloadsStore.setState({
    items: {
      live: downloadFixture({ id: "live", state: "downloading" }),
      broken: downloadFixture({ id: "broken", state: "failed" }),
    },
    order: ["live", "broken"],
  });
  renderToolbar();
  expect(screen.getByRole("button", { name: "Limpar finalizados" })).toBeDisabled();
});

it("opens the add dialog for a YouTube link typed in the quick field", async () => {
  const mocks = mockIpc();
  const onAddUrl = vi.fn();
  useDownloadsStore.setState({ items: {}, order: [] });
  render(<Toolbar onAddUrl={onAddUrl} onOpenSettings={() => {}} />);

  const quick = screen.getByLabelText("URL rápida");
  await userEvent.type(quick, "https://www.youtube.com/watch?v=abc{Enter}");

  expect(onAddUrl).toHaveBeenCalledWith("https://www.youtube.com/watch?v=abc");
  expect(mocks.addDownload).not.toHaveBeenCalled();
  expect(quick).toHaveValue("");
});
