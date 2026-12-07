import { useEffect, useState } from "react";

import { InspectorDrawer } from "./components/inspector/InspectorDrawer";
import { DropOverlay } from "./components/DropOverlay";
import { Sidebar } from "./components/layout/Sidebar";
import { StatusBar } from "./components/layout/StatusBar";
import { TitleBar } from "./components/layout/TitleBar";
import { Toolbar } from "./components/layout/Toolbar";
import { AddUrlModal } from "./components/modals/AddUrlModal";
import { ConfirmDialog } from "./components/modals/ConfirmDialog";
import { SettingsModal } from "./components/modals/SettingsModal";
import { DownloadList } from "./components/queue/DownloadList";
import { ToastViewport } from "./components/ui/Toast";
import { useKeyboardShortcuts } from "./hooks/useKeyboardShortcuts";
import { reportError, runAction } from "./lib/actions";
import { isYouTubeUrl } from "./lib/sources";
import { ipc } from "./lib/ipc";
import { useDownloadsStore } from "./stores/downloads";
import { useSettingsStore } from "./stores/settings";
import { useToastsStore } from "./stores/toasts";

export function App() {
  // null: the add dialog is closed; otherwise the URL it opens with.
  const [addUrl, setAddUrl] = useState<string | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [deleteId, setDeleteId] = useState<string | null>(null);
  const [deleteFile, setDeleteFile] = useState(false);

  useEffect(() => {
    const unlisteners: Array<() => void> = [];
    const reload = () => {
      useDownloadsStore
        .getState()
        .reload()
        .catch((error: unknown) => reportError("Não foi possível carregar os downloads", error));
    };
    reload();
    useSettingsStore
      .getState()
      .load()
      .catch((error: unknown) => reportError("Não foi possível carregar as configurações", error));
    void ipc
      .onTelemetry((batch) => useDownloadsStore.getState().applyTelemetry(batch))
      .then((unlisten) => unlisteners.push(unlisten));
    void ipc
      .onStateChange((event) => useDownloadsStore.getState().applyStateChange(event))
      .then((unlisten) => unlisteners.push(unlisten));
    void ipc
      .onClipboardUrl((url) => {
        // A YouTube video needs a format, so it opens the dialog instead of adding.
        const action = isYouTubeUrl(url)
          ? { label: "Escolher formato", run: () => setAddUrl(url) }
          : {
              label: "Adicionar",
              run: () => {
                void runAction("Falha ao adicionar", () =>
                  useDownloadsStore.getState().addDownload(url),
                );
              },
            };
        useToastsStore.getState().push({
          kind: "info",
          title: "URL copiada",
          message: url,
          action,
        });
      })
      .then((unlisten) => unlisteners.push(unlisten));
    void ipc.onResync(reload).then((unlisten) => unlisteners.push(unlisten));
    return () => {
      for (const unlisten of unlisteners) {
        unlisten();
      }
    };
  }, []);

  useEffect(() => {
    const suppressContextMenu = (event: MouseEvent) => event.preventDefault();
    window.addEventListener("contextmenu", suppressContextMenu);
    return () => window.removeEventListener("contextmenu", suppressContextMenu);
  }, []);

  useKeyboardShortcuts({
    onAddUrl: () => setAddUrl(""),
    onDelete: setDeleteId,
    enabled: addUrl === null && !deleteId && !settingsOpen,
  });

  // Dropped links and files go straight to the queue; YouTube still needs a format.
  const enqueueSources = (sources: string[]) => {
    for (const source of sources) {
      if (isYouTubeUrl(source)) {
        setAddUrl(source);
        continue;
      }
      void runAction("Falha ao adicionar", () =>
        useDownloadsStore.getState().addDownload(source),
      );
    }
  };

  return (
    <div className="app-shell">
      <TitleBar />
      <Toolbar
        onAddUrl={(url) => setAddUrl(url ?? "")}
        onOpenSettings={() => setSettingsOpen(true)}
      />
      <div className="app-body">
        <Sidebar />
        <main className="queue-canvas" data-testid="queue-canvas">
          <DownloadList onAddUrl={() => setAddUrl("")} />
        </main>
        <InspectorDrawer />
      </div>
      <StatusBar />

      {addUrl !== null && (
        <AddUrlModal open initialUrl={addUrl} onClose={() => setAddUrl(null)} />
      )}

      <SettingsModal open={settingsOpen} onClose={() => setSettingsOpen(false)} />

      {deleteId && (
        <ConfirmDialog
          title="Remover download?"
          confirmLabel="Remover"
          destructive
          onCancel={() => setDeleteId(null)}
          onConfirm={() => {
            const id = deleteId;
            const withFile = deleteFile;
            setDeleteId(null);
            setDeleteFile(false);
            void runAction("Não foi possível remover", () => ipc.remove(id, withFile)).then(
              (removed) => {
                if (removed) {
                  useDownloadsStore.getState().removeDownload(id);
                }
              },
            );
          }}
        >
          <label className="checkbox">
            <input
              type="checkbox"
              checked={deleteFile}
              onChange={(event) => setDeleteFile(event.target.checked)}
            />
            Apagar arquivo do disco
          </label>
        </ConfirmDialog>
      )}

      <ToastViewport />
      <DropOverlay onSources={enqueueSources} />
    </div>
  );
}
