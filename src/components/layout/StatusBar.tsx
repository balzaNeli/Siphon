import { useMemo } from "react";

import { runAction } from "../../lib/actions";
import { ACTIVE_STATES } from "../../lib/download-state";
import { formatSpeed } from "../../lib/format";
import { useDownloadsStore } from "../../stores/downloads";
import { useSettingsStore } from "../../stores/settings";
import { Button } from "../ui/Button";

export function StatusBar() {
  const totals = useDownloadsStore((state) => state.totals);
  const items = useDownloadsStore((state) => state.items);
  const settings = useSettingsStore((state) => state.settings);
  const toggleSpeedLimit = useSettingsStore((state) => state.toggleSpeedLimit);
  const limited = Boolean(settings?.globalSpeedLimit);

  const counts = useMemo(() => {
    let active = 0;
    let queued = 0;
    for (const item of Object.values(items)) {
      if (ACTIVE_STATES.has(item.state)) active += 1;
      if (item.state === "queued") queued += 1;
    }
    return { active, queued };
  }, [items]);

  return (
    <footer className="status-bar telemetry" data-testid="status-bar">
      <span className="status-bar__stat">
        {counts.active} ativos · {counts.queued} na fila
      </span>
      <span className="status-bar__live">↓ {formatSpeed(totals.downBps)}</span>
      <span>↑ {formatSpeed(totals.upBps)}</span>
      <span>{totals.activeConnections} conexões</span>
      <span className="status-bar__spacer" />
      <Button
        variant="ghost"
        className={
          limited
            ? "status-bar__limiter status-bar__limiter--on"
            : "status-bar__limiter"
        }
        aria-label={limited ? "Desativar limitador" : "Ativar limitador"}
        onClick={() => void runAction("Não foi possível alterar o limitador", toggleSpeedLimit)}
      >
        {limited
          ? `Limitador: ${formatSpeed(settings?.globalSpeedLimit ?? 0)}`
          : "Limitador: off"}
      </Button>
      <span className="status-bar__version">v{__APP_VERSION__}</span>
    </footer>
  );
}
