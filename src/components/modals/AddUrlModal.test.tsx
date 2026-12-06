import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, vi } from "vitest";

import { mockIpc } from "../../test/ipc-mock";
import { AddUrlModal } from "./AddUrlModal";

afterEach(() => {
  vi.restoreAllMocks();
});

it("rejects invalid urls and adds valid ones", async () => {
  const mocks = mockIpc();
  render(<AddUrlModal open onClose={() => {}} />);

  await userEvent.type(screen.getByLabelText("URL"), "ftp://example.com/x");
  await userEvent.click(screen.getByRole("button", { name: "Adicionar" }));

  expect(screen.getByText("Use uma URL http ou https")).toBeInTheDocument();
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
