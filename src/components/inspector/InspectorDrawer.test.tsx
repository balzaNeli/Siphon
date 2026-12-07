import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, vi } from "vitest";

import { useDownloadsStore } from "../../stores/downloads";
import { chunkFixture, downloadFixture, mockIpc } from "../../test/ipc-mock";
import { ChunkMap } from "../queue/ChunkMap";
import { InspectorDrawer } from "./InspectorDrawer";

afterEach(() => {
  vi.restoreAllMocks();
  Object.defineProperty(navigator, "clipboard", {
    configurable: true,
    value: undefined,
  });
});

it("draws proportional chunk segments with status classes", () => {
  render(
    <ChunkMap
      chunks={[
        chunkFixture({
          index: 0,
          start: 0,
          end: 25,
          downloaded: 25,
          status: "done",
        }),
        chunkFixture({
          index: 1,
          start: 25,
          end: 100,
          downloaded: 10,
          status: "active",
        }),
      ]}
    />,
  );
  const segments = screen.getAllByTestId("chunk-segment");
  expect(segments).toHaveLength(2);
  expect(segments[0]).toHaveStyle({ width: "25%" });
  expect(segments[0]).toHaveClass("segment-done");
  expect(segments[1]).toHaveClass("segment-active");
});

it("loads chunks when a download is selected", async () => {
  const mocks = mockIpc();
  mocks.chunks.mockResolvedValue([
    chunkFixture({
      index: 0,
      start: 0,
      end: 100,
      downloaded: 40,
      status: "active",
    }),
  ]);
  useDownloadsStore.setState({
    items: { d1: downloadFixture() },
    order: ["d1"],
    selectedId: "d1",
    chunksById: {},
  });

  render(<InspectorDrawer />);

  expect(screen.getByText("file.zip")).toBeInTheDocument();
  expect(screen.getByText("C:/Downloads")).toBeInTheDocument();
  expect(screen.getByText(/sha256/i)).toBeInTheDocument();
  expect(await screen.findByTestId("chunk-detail")).toBeInTheDocument();
  await waitFor(() => expect(mocks.chunks).toHaveBeenCalledWith("d1"));
});

it("shows the failure reason and hides actions that cannot work", () => {
  mockIpc();
  useDownloadsStore.setState({
    items: {
      d1: downloadFixture({ state: "failed", errorMessage: "hash doesn't match the expected value" }),
    },
    order: ["d1"],
    selectedId: "d1",
    chunksById: {},
  });
  render(<InspectorDrawer />);
  expect(screen.getByText("hash doesn't match the expected value")).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Abrir arquivo" })).not.toBeInTheDocument();
});

it("hides http-only details for a torrent", () => {
  mockIpc();
  useDownloadsStore.setState({
    items: {
      d1: downloadFixture({
        protocol: "torrent",
        url: "magnet:?xt=urn:btih:abc",
        state: "paused",
      }),
    },
    order: ["d1"],
    selectedId: "d1",
  });
  render(<InspectorDrawer />);
  expect(screen.getByText("BitTorrent")).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Atualizar URL" })).not.toBeInTheDocument();
  expect(screen.queryByText("Checksum")).not.toBeInTheDocument();
  expect(screen.queryByText("Chunks")).not.toBeInTheDocument();
});

it("copies the url and the checksum with visible feedback", async () => {
  mockIpc();
  const writeText = vi.fn().mockResolvedValue(undefined);
  Object.defineProperty(navigator, "clipboard", {
    configurable: true,
    value: { writeText },
  });
  useDownloadsStore.setState({
    items: { d1: downloadFixture({ computedHash: "abc123", hashAlgo: "sha256" }) },
    order: ["d1"],
    selectedId: "d1",
    chunksById: {},
  });
  render(<InspectorDrawer />);

  await userEvent.click(screen.getByRole("button", { name: "Copiar URL" }));
  expect(writeText).toHaveBeenCalledWith("https://example.com/file.zip");

  await userEvent.click(screen.getByRole("button", { name: "Copiar checksum" }));
  expect(writeText).toHaveBeenCalledWith("abc123");
  expect((await screen.findAllByText("Copiado")).length).toBeGreaterThan(0);
});

it("flags a running hash verification", () => {
  mockIpc();
  useDownloadsStore.setState({
    items: { d1: downloadFixture({ state: "verifying" }) },
    order: ["d1"],
    selectedId: "d1",
    chunksById: {},
  });
  render(<InspectorDrawer />);
  expect(screen.getByText("Verifying SHA-256")).toBeInTheDocument();
});
