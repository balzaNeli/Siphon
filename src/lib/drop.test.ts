import { describe, expect, it } from "vitest";

import { collectDropSources, parseSources } from "./drop";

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
