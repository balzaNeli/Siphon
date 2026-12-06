import { useEffect, useState } from "react";

import { formatSpeed } from "../../lib/format";
import { useDownloadsStore } from "../../stores/downloads";

const HISTORY = 60;

export function BandwidthSparkline() {
  const downBps = useDownloadsStore((state) => state.totals.downBps);
  const [history, setHistory] = useState<number[]>(() => Array<number>(HISTORY).fill(0));

  useEffect(() => {
    setHistory((previous) => [...previous.slice(1), downBps]);
  }, [downBps]);

  const max = Math.max(1, ...history);
  const points = history
    .map(
      (value, index) =>
        `${(index / (HISTORY - 1)) * 100},${28 - (value / max) * 26}`,
    )
    .join(" ");

  return (
    <div className="bandwidth-sparkline" data-testid="bandwidth-sparkline">
      <div className="bandwidth-sparkline__header">
        <span>Banda</span>
        <span className="telemetry">{formatSpeed(downBps)}</span>
      </div>
      <svg viewBox="0 0 100 30" preserveAspectRatio="none" aria-hidden="true">
        <polyline points={points} fill="none" stroke="var(--color-signal)" strokeWidth="1" />
      </svg>
    </div>
  );
}
