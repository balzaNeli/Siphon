import { useEffect, useState } from "react";

import { formatSpeed } from "../../lib/format";
import { useDownloadsStore } from "../../stores/downloads";
import { useSettingsStore } from "../../stores/settings";

const HISTORY = 60;

export function BandwidthSparkline() {
  const downBps = useDownloadsStore((state) => state.totals.downBps);
  const speedLimit = useSettingsStore((state) => state.settings?.globalSpeedLimit ?? null);
  const [history, setHistory] = useState<number[]>(() => Array<number>(HISTORY).fill(0));
  const [peakBps, setPeakBps] = useState(0);

  useEffect(() => {
    setHistory((previous) => [...previous.slice(1), downBps]);
    setPeakBps((previous) => Math.max(previous, downBps));
  }, [downBps]);

  const max = Math.max(1, ...history);
  const coords = history.map((value, index) => {
    const x = (index / (HISTORY - 1)) * 100;
    const y = 30 - (value / max) * 26;
    return `${x},${y}`;
  });
  const linePoints = coords.join(" ");
  const areaPoints = `0,34 ${linePoints} 100,34`;
  const formatted = formatSpeed(downBps);
  const spaceIndex = formatted.indexOf(" ");
  const speedNumber = spaceIndex === -1 ? formatted : formatted.slice(0, spaceIndex);
  const speedUnit = spaceIndex === -1 ? "" : formatted.slice(spaceIndex + 1);

  return (
    <div className="bandwidth-sparkline" data-testid="bandwidth-sparkline">
      <span className="bandwidth-sparkline__eyebrow">Velocidade total</span>
      <div className="bandwidth-sparkline__metric telemetry">
        <span className="sr-only">{formatted}</span>
        <span className="bandwidth-sparkline__value" aria-hidden="true">
          {speedNumber}
        </span>
        {speedUnit && (
          <span className="bandwidth-sparkline__unit" aria-hidden="true">
            {speedUnit}
          </span>
        )}
      </div>
      <svg viewBox="0 0 100 34" preserveAspectRatio="none" aria-hidden="true">
        <polygon points={areaPoints} fill="var(--color-primary)" fillOpacity="0.14" />
        <polyline
          points={linePoints}
          fill="none"
          stroke="var(--color-primary)"
          strokeWidth="1.6"
          strokeLinecap="round"
        />
      </svg>
      <div className="bandwidth-sparkline__footer telemetry">
        <span className={speedLimit ? "bandwidth-sparkline__limit--on" : undefined}>
          {speedLimit ? `Lim. ${formatSpeed(speedLimit)}` : "Sem limite"}
        </span>
        <span>Pico {formatSpeed(peakBps)}</span>
      </div>
    </div>
  );
}
