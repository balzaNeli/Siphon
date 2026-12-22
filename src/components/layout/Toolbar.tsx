import { AlignJustify } from "lucide-react";
import { useState } from "react";

import { clearFinishedDownloads, reportError, runAction } from "../../lib/actions";
import { ipc } from "../../lib/ipc";
import {
  INVALID_SOURCE,
  isValidSource,
  isYouTubeUrl,
  PROTOCOL_NAMES,
} from "../../lib/sources";
import { useDownloadsStore } from "../../stores/downloads";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";

interface ToolbarProps {
  /** Opens the add dialog, prefilled with `url` when given. */
  onAddUrl: (url?: string) => void;
  onOpenSettings: () => void;
}

export function Toolbar({ onAddUrl, onOpenSettings }: ToolbarProps) {
  const search = useDownloadsStore((state) => state.search);
  const setSearch = useDownloadsStore((state) => state.setSearch);
  const compact = useDownloadsStore((state) => state.compact);
  const toggleCompact = useDownloadsStore((state) => state.toggleCompact);
  const protocolFilter = useDownloadsStore((state) => state.protocolFilter);
  const cycleProtocolFilter = useDownloadsStore((state) => state.cycleProtocolFilter);
  const [quickUrl, setQuickUrl] = useState("");
  const hasFinished = useDownloadsStore((state) =>
    Object.values(state.items).some(
      (download) => download.state === "completed" || download.state === "cancelled",
    ),
  );

  const addQuick = async () => {
    const url = quickUrl.trim();
    if (!url) {
      return;
    }
    if (!isValidSource(url)) {
      reportError("URL inválida", INVALID_SOURCE);
      return;
    }
    // A YouTube video still needs its format (MP4 or MP3): ask in the dialog.
    if (isYouTubeUrl(url)) {
      onAddUrl(url);
      setQuickUrl("");
      return;
    }
    if (await runAction("Falha ao adicionar", () => useDownloadsStore.getState().addDownload(url))) {
      setQuickUrl("");
    }
  };

  // Only forgets completed and cancelled entries: the downloaded files stay where they are.
  const clearFinished = () =>
    runAction("Não foi possível limpar a lista", clearFinishedDownloads);

  return (
    <div className="toolbar" data-testid="toolbar">
      <Button variant="primary" onClick={() => onAddUrl()}>
        Adicionar URL
      </Button>
      <Button variant="secondary" onClick={() => void runAction("Não foi possível pausar todos", ipc.pauseAll)}>
        Pausar todos
      </Button>
      <Button variant="secondary" onClick={() => void runAction("Não foi possível retomar todos", ipc.resumeAll)}>
        Retomar todos
      </Button>
      <Button
        variant="secondary"
        disabled={!hasFinished}
        title="Remove da lista os downloads concluídos e cancelados; os arquivos continuam na pasta"
        onClick={() => void clearFinished()}
      >
        Limpar finalizados
      </Button>
      <input
        className="input toolbar__quick"
        aria-label="URL rápida"
        placeholder="Cole uma URL e pressione Enter"
        value={quickUrl}
        onChange={(event) => setQuickUrl(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter") {
            void addQuick();
          }
        }}
      />
      <input
        className="input toolbar__search"
        type="search"
        placeholder="Buscar downloads…"
        aria-label="Buscar downloads"
        value={search}
        onChange={(event) => setSearch(event.target.value)}
      />
      {protocolFilter && (
        <button
          type="button"
          className="toolbar__filter telemetry"
          title="Filtrar por protocolo (clique para alternar)"
          onClick={cycleProtocolFilter}
        >
          {PROTOCOL_NAMES[protocolFilter]}
        </button>
      )}
      <Button
        variant="icon"
        aria-label={compact ? "Mostrar cards" : "Modo compacto"}
        aria-pressed={compact}
        title="Modo compacto (Ctrl+Shift+D)"
        onClick={toggleCompact}
      >
        <AlignJustify size={14} aria-hidden="true" />
      </Button>
      <Button variant="icon" aria-label="Configurações" onClick={onOpenSettings}>
        <Icon name="settings" />
      </Button>
    </div>
  );
}
