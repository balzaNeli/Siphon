import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";

import { DropOverlay } from "./DropOverlay";

afterEach(() => {
  vi.restoreAllMocks();
});

const dragEvent = (data: Partial<{ text: string; types: string[] }> = {}) => ({
  dataTransfer: {
    types: data.types ?? ["text/plain"],
    getData: () => data.text ?? "",
    files: [],
  },
});

it("shows the drop zone while dragging and enqueues the dropped link", async () => {
  const onSources = vi.fn();
  render(<DropOverlay onSources={onSources} />);
  expect(screen.queryByTestId("drop-overlay")).not.toBeInTheDocument();

  fireEvent.dragEnter(window, dragEvent({ text: "https://a.com/f.zip" }));
  expect(screen.getByTestId("drop-overlay")).toBeInTheDocument();

  fireEvent.drop(window, dragEvent({ text: "https://a.com/f.zip" }));

  await waitFor(() =>
    expect(onSources).toHaveBeenCalledWith(["https://a.com/f.zip"]),
  );
  expect(screen.queryByTestId("drop-overlay")).not.toBeInTheDocument();
});

it("hides the zone when the drag leaves the window", () => {
  render(<DropOverlay onSources={vi.fn()} />);

  fireEvent.dragEnter(window, dragEvent());
  fireEvent.dragLeave(window, dragEvent());

  expect(screen.queryByTestId("drop-overlay")).not.toBeInTheDocument();
});

it("ignores drags that carry no link or file", () => {
  render(<DropOverlay onSources={vi.fn()} />);

  fireEvent.dragEnter(window, dragEvent({ types: ["text/html"] }));

  expect(screen.queryByTestId("drop-overlay")).not.toBeInTheDocument();
});
