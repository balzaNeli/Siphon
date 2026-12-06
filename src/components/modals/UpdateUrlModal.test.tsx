import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, vi } from "vitest";

import { mockIpc } from "../../test/ipc-mock";
import { UpdateUrlModal } from "./UpdateUrlModal";

afterEach(() => {
  vi.restoreAllMocks();
});

it("updates the source url of an expired download", async () => {
  const mocks = mockIpc();
  render(<UpdateUrlModal downloadId="d1" onClose={() => {}} />);

  await userEvent.type(
    screen.getByLabelText("Nova URL"),
    "https://example.com/fresh?sig=1",
  );
  await userEvent.click(screen.getByRole("button", { name: "Atualizar" }));

  expect(mocks.updateUrl).toHaveBeenCalledWith(
    "d1",
    "https://example.com/fresh?sig=1",
  );
});

it("shows why a url update was refused", async () => {
  const mocks = mockIpc();
  mocks.updateUrl.mockRejectedValue("resource changed at the new url");
  const onClose = vi.fn();
  render(<UpdateUrlModal downloadId="d1" onClose={onClose} />);
  await userEvent.type(screen.getByLabelText("Nova URL"), "https://example.com/other");
  await userEvent.click(screen.getByRole("button", { name: "Atualizar" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("resource changed at the new url");
  expect(onClose).not.toHaveBeenCalled();
});
