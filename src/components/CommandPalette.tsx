import { Command } from "cmdk";
import {
  AlignJustify,
  ClipboardPaste,
  FileText,
  Filter,
  Pause,
  Play,
  Settings,
  Trash2,
} from "lucide-react";
import { useRef } from "react";

import { clearFinishedDownloads, runAction } from "../lib/actions";
import { parseSources } from "../lib/drop";
import { ipc } from "../lib/ipc";
import { PROTOCOL_NAMES } from "../lib/sources";
import { useDownloadsStore } from "../stores/downloads";

interface CommandPaletteProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onAddUrl: (url?: string) => void;
  onOpenSettings: () => void;
  onSources: (sources: string[]) => void;
}

/**
 * `Ctrl/Cmd+K` palette: every queue-wide action reachable from the keyboard.
 * Styled with the Nuxt × Prism overlay tokens from the Figma Design Refactor.
 */
export function CommandPalette({
  open,
  onOpenChange,
  onAddUrl,
  onOpenSettings,
  onSources,
}: CommandPaletteProps) {
  const fileInput = useRef<HTMLInputElement>(null);
  const compact = useDownloadsStore((state) => state.compact);
  const protocolFilter = useDownloadsStore((state) => state.protocolFilter);

  const run = (action: () => void) => {
    onOpenChange(false);
    action();
  };

  // Best effort: webviews without the async clipboard API just open the dialog.
  const pasteUrl = async () => {
    onOpenChange(false);
    let text: string;
    try {
      text = (await navigator.clipboard?.readText?.())?.trim() ?? "";
    } catch {
      text = "";
    }
    onAddUrl(text || undefined);
  };

  return (
    <>
      <input
        ref={fileInput}
        type="file"
        accept=".txt,text/plain"
        hidden
        aria-hidden="true"
        onChange={(event) => {
          const file = event.target.files?.[0];
          event.target.value = "";
          if (!file) {
            return;
          }
          void file.text().then((text) => {
            const sources = parseSources(text);
            if (sources.length > 0) {
              onSources(sources);
            }
          });
        }}
      />
      <Command.Dialog
        open={open}
        onOpenChange={onOpenChange}
        label="Comandos"
        overlayClassName="command-overlay"
        contentClassName="command-palette"
      >
        <Command.Input
          className="command-palette__input"
          placeholder="Digite um comando…"
          aria-label="Buscar comando"
        />
        <Command.List className="command-palette__list">
          <Command.Empty className="command-palette__empty">
            Nenhum comando encontrado.
          </Command.Empty>

          <Command.Group heading="Adicionar" className="command-palette__group">
            <Command.Item
              className="command-palette__item"
              value="colar url"
              onSelect={() => void pasteUrl()}
            >
              <ClipboardPaste size={14} aria-hidden="true" />
              Colar URL
              <kbd className="command-palette__kbd telemetry">Ctrl+V</kbd>
            </Command.Item>
            <Command.Item
              className="command-palette__item"
              value="importar lista txt"
              onSelect={() => {
                onOpenChange(false);
                fileInput.current?.click();
              }}
            >
              <FileText size={14} aria-hidden="true" />
              Importar lista .txt
            </Command.Item>
          </Command.Group>

          <Command.Group heading="Fila" className="command-palette__group">
            <Command.Item
              className="command-palette__item"
              value="pausar todos"
              onSelect={() =>
                run(() =>
                  void runAction("Não foi possível pausar todos", ipc.pauseAll),
                )
              }
            >
              <Pause size={14} aria-hidden="true" />
              Pausar todos
            </Command.Item>
            <Command.Item
              className="command-palette__item"
              value="retomar todos"
              onSelect={() =>
                run(() =>
                  void runAction("Não foi possível retomar todos", ipc.resumeAll),
                )
              }
            >
              <Play size={14} aria-hidden="true" />
              Retomar todos
            </Command.Item>
            <Command.Item
              className="command-palette__item"
              value="limpar concluidos"
              onSelect={() =>
                run(() =>
                  void runAction("Não foi possível limpar a lista", clearFinishedDownloads),
                )
              }
            >
              <Trash2 size={14} aria-hidden="true" />
              Limpar concluídos
            </Command.Item>
          </Command.Group>

          <Command.Group heading="Interface" className="command-palette__group">
            <Command.Item
              className="command-palette__item"
              value="alternar modo compacto"
              onSelect={() => run(() => useDownloadsStore.getState().toggleCompact())}
            >
              <AlignJustify size={14} aria-hidden="true" />
              {compact ? "Desativar" : "Ativar"} modo compacto
              <kbd className="command-palette__kbd telemetry">Ctrl Shift D</kbd>
            </Command.Item>
            <Command.Item
              className="command-palette__item"
              value="filtrar por protocolo"
              // Kept open so the new filter is visible in the label.
              onSelect={() => useDownloadsStore.getState().cycleProtocolFilter()}
            >
              <Filter size={14} aria-hidden="true" />
              Filtrar por protocolo:{" "}
              {protocolFilter ? PROTOCOL_NAMES[protocolFilter] : "Todos"}
            </Command.Item>
            <Command.Item
              className="command-palette__item"
              value="abrir configuracoes"
              onSelect={() => run(onOpenSettings)}
            >
              <Settings size={14} aria-hidden="true" />
              Abrir configurações
            </Command.Item>
          </Command.Group>
        </Command.List>
        <footer className="command-palette__footer telemetry">
          <span>↑↓ navegar</span>
          <span>Enter executar</span>
          <span>Esc fechar</span>
        </footer>
      </Command.Dialog>
    </>
  );
}
