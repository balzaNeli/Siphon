import { isTorrentPath, isTorrentSource, isValidSource, isYouTubeUrl } from "./sources";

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

describe("isYouTubeUrl", () => {
  it.each([
    "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
    "https://youtube.com/watch?v=dQw4w9WgXcQ&t=42",
    "https://m.youtube.com/watch?v=dQw4w9WgXcQ",
    "https://music.youtube.com/watch?v=dQw4w9WgXcQ",
    "https://youtu.be/dQw4w9WgXcQ",
    "https://www.youtube.com/shorts/abc123",
    "https://www.youtube.com/live/abc123",
    "HTTPS://WWW.YOUTUBE.COM/watch?v=abc",
  ])("recognizes %s", (url) => {
    expect(isYouTubeUrl(url)).toBe(true);
  });

  it.each([
    "https://www.youtube.com/",
    "https://www.youtube.com/@channel",
    "https://notyoutube.com/watch?v=abc",
    "https://youtube.com.evil.example/watch?v=abc",
    "https://example.com/youtube.com/watch?v=abc",
    "magnet:?xt=urn:btih:abc",
    "not a url",
  ])("ignores %s", (url) => {
    expect(isYouTubeUrl(url)).toBe(false);
  });
});
