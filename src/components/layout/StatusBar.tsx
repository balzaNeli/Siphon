import { runAction } from "../../lib/actions";
import { formatSpeed } from "../../lib/format";
import { useDownloadsStore } from "../../stores/downloads";
import { useSettingsStore } from "../../stores/settings";
import { Button } from "../ui/Button";

export function StatusBar() {
  const totals = useDownloadsStore((state) => state.totals);
  const settings = useSettingsStore((state) => state.settings);
  const toggleSpeedLimit = useSettingsStore((state) => state.toggleSpeedLimit);
  const limited = Boolean(settings?.globalSpeedLimit);

  return (
    <footer className="status-bar telemetry" data-testid="status-bar">
      <span>↓ {formatSpeed(totals.downBps)}</span>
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
      <span>v{__APP_VERSION__}</span>
    </footer>
  );
}
