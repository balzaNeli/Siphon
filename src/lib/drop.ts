import { reportError } from "./actions";
import { ipc } from "./ipc";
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

const MAX_LIST_BYTES = 8 * 1024 * 1024;

export async function readSourceList(file: File | string): Promise<string[]> {
  const name = typeof file === "string" ? file.split(/[\\/]/).pop() : file.name;
  try {
    if (typeof file !== "string" && file.size > MAX_LIST_BYTES) {
      throw new Error("A lista excede o limite de 8 MiB.");
    }
    const text = typeof file === "string" ? await ipc.readTextFile(file) : await file.text();
    return parseSources(text);
  } catch (error) {
    reportError(`Não foi possível importar ${name}`, error);
    return [];
  }
}

export async function sourcesFromPaths(paths: string[]): Promise<string[]> {
  const sources = new Set<string>();
  for (const path of paths) {
    if (/\.torrent$/i.test(path)) {
      sources.add(path);
    } else if (/\.txt$/i.test(path)) {
      for (const link of await readSourceList(path)) sources.add(link);
    }
  }
  return Array.from(sources);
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
  const sources = new Set(parseSources(text));

  for (const file of Array.from(dataTransfer.files ?? [])) {
    if (/\.txt$/i.test(file.name)) {
      for (const link of await readSourceList(file)) sources.add(link);
    } else if (/\.torrent$/i.test(file.name)) {
      const path = (file as File & { path?: string }).path;
      if (path) {
        sources.add(path);
      }
    }
  }

  return Array.from(sources);
}
