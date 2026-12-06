import { isTorrentPath, isTorrentSource, isValidSource } from "./sources";

it("accepts http, magnet and torrent files", () => {
  expect(isValidSource("https://example.com/a.zip")).toBe(true);
  expect(isValidSource("magnet:?xt=urn:btih:abc")).toBe(true);
  expect(isValidSource("/home/me/a.torrent")).toBe(true);
  expect(isValidSource("C:\\Users\\me\\a.torrent")).toBe(true);
  expect(isValidSource("ftp://example.com/a")).toBe(false);
  expect(isValidSource("/etc/passwd")).toBe(false);
  expect(isValidSource("magnet:")).toBe(false);
});

it("recognizes torrent sources", () => {
  expect(isTorrentSource("https://example.com/a.torrent")).toBe(true);
  expect(isTorrentSource("https://example.com/a.zip")).toBe(false);
  expect(isTorrentPath("relative/a.torrent")).toBe(false);
});
