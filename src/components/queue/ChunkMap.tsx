import { Tooltip } from "radix-ui";

import { formatBytes } from "../../lib/format";
import type { ChunkView } from "../../types";

interface ChunkMapProps {
  chunks: ChunkView[];
  className?: string;
}

/** One segment per connection; hovering a segment names its thread and progress. */
export function ChunkMap({ chunks, className }: ChunkMapProps) {
  const total = chunks.reduce((max, chunk) => Math.max(max, chunk.end), 0);
  const classes = ["chunk-map", className].filter(Boolean).join(" ");
  if (total === 0) {
    return (
      <div className={`${classes} chunk-map--empty`} data-testid="chunk-map">
        <span className="chunk-map__empty-label">Sem chunks registrados</span>
      </div>
    );
  }
  return (
    <Tooltip.Provider delayDuration={0} skipDelayDuration={0}>
      <div className={classes} data-testid="chunk-map" aria-label="Mapa de chunks">
        {chunks.map((chunk) => {
          const size = chunk.end - chunk.start;
          const percent = size > 0 ? Math.min(100, (chunk.downloaded / size) * 100) : 0;
          return (
            <Tooltip.Root key={chunk.index}>
              <Tooltip.Trigger asChild>
                <span
                  data-testid="chunk-segment"
                  className={`chunk-segment segment-${chunk.status}`}
                  style={{ width: `${(size / total) * 100}%` }}
                  role="img"
                  tabIndex={0}
                  aria-label={`Thread ${chunk.index}: ${Math.round(percent)}%`}
                />
              </Tooltip.Trigger>
              <Tooltip.Portal>
                <Tooltip.Content className="tooltip" side="top" sideOffset={6}>
                  <span className="tooltip__title telemetry">Thread #{chunk.index}</span>
                  <span className="tooltip__meta telemetry">
                    {formatBytes(chunk.downloaded)} / {formatBytes(size)} ·{" "}
                    {Math.round(percent)}%
                  </span>
                  <Tooltip.Arrow className="tooltip__arrow" />
                </Tooltip.Content>
              </Tooltip.Portal>
            </Tooltip.Root>
          );
        })}
      </div>
    </Tooltip.Provider>
  );
}
