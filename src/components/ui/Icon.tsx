const PATHS = {
  all: "M2 3h12v2H2zM2 7h12v2H2zM2 11h12v2H2z",
  active: "M7 2h2v7h3l-4 5-4-5h3z",
  queued:
    "M8 1a7 7 0 1 0 0 14A7 7 0 0 0 8 1zm0 2a5 5 0 1 1 0 10A5 5 0 0 1 8 3zm-.5 2v3.8l3 1.7.8-1.3-2.3-1.3V5z",
  completed: "M6.2 12.2 2 8l1.4-1.4 2.8 2.8 6.4-6.4L14 4.4z",
  archives: "M2 4h12v2H2zM3 7h10v6H3z",
  media: "M5 3l8 5-8 5z",
  software: "M8 1 2 4v8l6 3 6-3V4zM4 5.3l3 1.5v3.9l-3-1.5zm5 0 3-1.5v3.9l-3 1.5z",
  documents: "M3 1h7l3 3v11H3z",
  torrents:
    "M8 1a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM3 10a2 2 0 1 0 0 4 2 2 0 0 0 0-4zm10 0a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM7.3 5.5h1.4v2.1l3 2.2-.8 1.1L8 8.9l-2.9 2-.8-1.1 3-2.2z",
  streams: "M1 3h14v10H1zm2 2v6h10V5zm3 1 4 2-4 2z",
  other:
    "M3 7a1.5 1.5 0 1 0 0 3 1.5 1.5 0 0 0 0-3zm5 0a1.5 1.5 0 1 0 0 3 1.5 1.5 0 0 0 0-3zm5 0a1.5 1.5 0 1 0 0 3 1.5 1.5 0 0 0 0-3z",
  settings: "M2 4h6v2H2zm8-1h4v4h-4zM2 10h4v2H2zm6-1h6v4H8z",
  copy: "M4 1h8v2H6v6H4zM2 4h8v11H2zm2 2v7h4V6z",
} as const;

export type IconName = keyof typeof PATHS;

export function Icon({ name, size = 16 }: { name: IconName; size?: number }) {
  return (
    <svg
      className="icon"
      width={size}
      height={size}
      viewBox="0 0 16 16"
      aria-hidden="true"
      focusable="false"
    >
      <path d={PATHS[name]} fill="currentColor" />
    </svg>
  );
}
