import type { ChunkView } from "../../types";

interface ChunkMapProps {
  chunks: ChunkView[];
  className?: string;
}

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
    <div className={classes} data-testid="chunk-map" aria-label="Mapa de chunks">
      {chunks.map((chunk) => (
        <span
          key={chunk.index}
          data-testid="chunk-segment"
          className={`chunk-segment segment-${chunk.status}`}
          style={{ width: `${((chunk.end - chunk.start) / total) * 100}%` }}
          title={`#${chunk.index}: ${chunk.downloaded}/${chunk.end - chunk.start} bytes`}
        />
      ))}
    </div>
  );
}
