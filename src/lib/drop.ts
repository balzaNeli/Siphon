import { isValidSource } from "./sources";

/**
 * Turns pasted or dropped text into enqueueable sources: one per line,
 * ignoring blanks, `#` comments (used by `text/uri-list`) and invalid entries.
 */
export function parseSources(text: string): string[] {
  const seen = new Set<string>();
  const sources: string[] = [];
  for (const raw of text.split(/\r?\n/)) {
    const line = raw.trim();
    if (!line || line.startsWith("#") || !isValidSource(line) || seen.has(line)) {
      continue;
    }
    seen.add(line);
    sources.push(line);
  }
  return sources;
}

/**
 * Extracts sources from a drag-and-drop payload: dropped links, `.txt`
 * bundles of links, and `.torrent` files (which the backend reads by path).
 */
export async function collectDropSources(
  dataTransfer: Pick<DataTransfer, "getData" | "files">,
): Promise<string[]> {
  const text =
    dataTransfer.getData("text/uri-list") || dataTransfer.getData("text/plain");
  const sources = parseSources(text);

  for (const file of Array.from(dataTransfer.files ?? [])) {
    if (/\.txt$/i.test(file.name)) {
      sources.push(...parseSources(await file.text()));
    } else if (/\.torrent$/i.test(file.name)) {
      const path = (file as File & { path?: string }).path;
      if (path) {
        sources.push(path);
      }
    }
  }

  return Array.from(new Set(sources));
}
