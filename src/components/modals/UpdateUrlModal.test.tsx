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
