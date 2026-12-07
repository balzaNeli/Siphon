import type { Protocol } from "../types";

export const PROTOCOL_BADGES: Record<Protocol, string> = {
  http: "HTTP",
  torrent: "BT",
  media: "MÍDIA",
};

export const PROTOCOL_NAMES: Record<Protocol, string> = {
  http: "HTTP",
  torrent: "BitTorrent",
  media: "Captura de mídia (yt-dlp)",
};

export const INVALID_SOURCE = "Use uma URL http ou https, um link magnet ou um arquivo .torrent";

/** Absolute path of a `.torrent` file, on Linux (`/…`) or Windows (`C:\…`). */
export function isTorrentPath(text: string): boolean {
  return /\.torrent$/i.test(text) && (/^\//.test(text) || /^[a-z]:[\\/]/i.test(text));
}

export function isMagnet(text: string): boolean {
  return /^magnet:\?\S+$/i.test(text);
}

/** Something the backend can download: http(s), magnet or a local `.torrent`. */
export function isValidSource(text: string): boolean {
  return /^https?:\/\/\S+$/i.test(text) || isMagnet(text) || isTorrentPath(text);
}

/** Torrents are verified piece by piece: a checksum only applies to plain files. */
export function isTorrentSource(text: string): boolean {
  return isMagnet(text) || isTorrentPath(text) || /^https?:\/\/\S+\.torrent$/i.test(text);
}

const YOUTUBE_HOSTS = new Set(["youtube.com", "www.youtube.com", "m.youtube.com", "music.youtube.com"]);

/** A single YouTube video (watch, shorts, live or a youtu.be short link). */
export function isYouTubeUrl(text: string): boolean {
  let url: URL;
  try {
    url = new URL(text);
  } catch {
    return false;
  }
  if (url.protocol !== "https:" && url.protocol !== "http:") {
    return false;
  }
  const host = url.hostname.toLowerCase();
  if (host === "youtu.be") {
    return url.pathname.length > 1;
  }
  if (!YOUTUBE_HOSTS.has(host)) {
    return false;
  }
  return (
    (url.pathname === "/watch" && url.searchParams.has("v")) ||
    /^\/(shorts|live)\/[^/]+/.test(url.pathname)
  );
}
