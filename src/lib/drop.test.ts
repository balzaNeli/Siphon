import { afterEach, describe, expect, it, vi } from "vitest";

import { useToastsStore } from "../stores/toasts";
import { collectDropSources, parseSources, sourcesFromPaths } from "./drop";
import { ipc } from "./ipc";

afterEach(() => { vi.restoreAllMocks(); });

it("preserves native paths and valid links after a list fails", async () => {
  vi.spyOn(ipc, "readTextFile")
    .mockRejectedValueOnce(new Error("erro"))
    .mockResolvedValueOnce("https://example.org/arquivo");
  expect(await sourcesFromPaths(["/a.torrent", "/b.txt", "/c.txt"])).toEqual([
    "/a.torrent", "https://example.org/arquivo",
  ]);
  expect(useToastsStore.getState().toasts[0]?.title).toContain("b.txt");
});

function dropFiles(...files: File[]) {
  return collectDropSources({ getData: () => "", files: files as unknown as FileList });
}

it("preserves valid DOM files after read errors and rejects oversized files before reading", async () => {
  const failed = new File([], "erro.txt");
  vi.spyOn(failed, "text").mockRejectedValue(new Error("erro"));
  const large = new File([], "grande.txt");
  Object.defineProperty(large, "size", { value: 8 * 1024 * 1024 + 1 });
  const read = vi.spyOn(large, "text");
  expect(await dropFiles(failed, large, new File(["https://a.com/f"], "ok.txt")))
    .toEqual(["https://a.com/f"]);
  expect(read).not.toHaveBeenCalled();
  expect(useToastsStore.getState().toasts.map((t) => t.title)).toEqual([
    expect.stringContaining("erro.txt"), expect.stringContaining("grande.txt"),
  ]);
});

it("imports a valid list larger than the JS function argument limit", async () => {
  const text = Array.from({ length: 160000 }, (_, i) => "https://a.com/" + i).join("\n");
  expect(await dropFiles(new File([text], "links.txt"))).toHaveLength(160000);
});

describe("parseSources", () => {
  it("keeps valid links and ignores blanks, comments and junk", () => {
    expect(
      parseSources(
        "\n https://a.com/f.zip \n# comment\nmagnet:?xt=urn:btih:abc\nnot a url\n",
      ),
    ).toEqual(["https://a.com/f.zip", "magnet:?xt=urn:btih:abc"]);
  });

  it("deduplicates repeated sources", () => {
    expect(parseSources("https://a.com/f.zip\nhttps://a.com/f.zip")).toEqual([
      "https://a.com/f.zip",
    ]);
  });
});

describe("collectDropSources", () => {
  it("reads plain text and uri-list payloads", async () => {
    const dataTransfer = {
      getData: (type: string) =>
        type === "text/uri-list" ? "https://a.com/f.zip" : "",
      files: [],
    } as unknown as DataTransfer;

    expect(await collectDropSources(dataTransfer)).toEqual([
      "https://a.com/f.zip",
    ]);
  });

  it("reads .txt files line by line", async () => {
    const file = new File(
      ["https://a.com/1.zip\nhttps://a.com/2.zip\n"],
      "links.txt",
      { type: "text/plain" },
    );
    const dataTransfer = {
      getData: () => "",
      files: [file],
    } as unknown as DataTransfer;

    expect(await collectDropSources(dataTransfer)).toEqual([
      "https://a.com/1.zip",
      "https://a.com/2.zip",
    ]);
  });
});
