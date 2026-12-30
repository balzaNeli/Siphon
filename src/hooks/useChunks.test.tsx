import { act, renderHook } from "@testing-library/react";
import { vi } from "vitest";
import { mockIpc } from "../test/ipc-mock";
import { useChunks } from "./useChunks";

it("shares a pending request between the row and inspector and waits before polling", async () => {
  vi.useFakeTimers();
  try {
    const { chunks } = mockIpc();
    chunks.mockReturnValueOnce(new Promise((_, reject) => {
      setTimeout(() => reject(new Error("offline")), 5000);
    }));
    const inspector = renderHook(() => useChunks("d1", "downloading"));
    renderHook(() => useChunks("d1", "downloading"));
    await act(() => vi.advanceTimersByTimeAsync(4500));
    expect(chunks).toHaveBeenCalledOnce();
    await act(() => vi.advanceTimersByTimeAsync(500));
    expect(inspector.result.current).toBe(true);
    await act(() => vi.advanceTimersByTimeAsync(2000));
    expect(inspector.result.current).toBe(false);
  } finally {
    vi.restoreAllMocks();
    vi.useRealTimers();
  }
});
