import { useEffect, useRef, useState } from "react";

import { CommandPalette } from "./components/CommandPalette";
import { DropOverlay } from "./components/DropOverlay";
import { InspectorDrawer } from "./components/inspector/InspectorDrawer";
import { ContentHeader } from "./components/layout/ContentHeader";
import { Sidebar } from "./components/layout/Sidebar";
import { StatusBar } from "./components/layout/StatusBar";
import { Toolbar } from "./components/layout/Toolbar";
import { AddUrlModal } from "./components/modals/AddUrlModal";
import { ConfirmDialog } from "./components/modals/ConfirmDialog";
import { SettingsModal } from "./components/modals/SettingsModal";
import { DownloadList } from "./components/queue/DownloadList";
import { SonnerViewport } from "./components/ui/SonnerViewport";
import { useKeyboardShortcuts } from "./hooks/useKeyboardShortcuts";
import { useTaskbarProgress } from "./hooks/useTaskbarProgress";
import { reportError, runAction } from "./lib/actions";
import { ipc } from "./lib/ipc";
import { importBatch } from "./lib/importBatch";
import { isYouTubeUrl } from "./lib/sources";
import { useDownloadsStore } from "./stores/downloads";
import { useSettingsStore } from "./stores/settings";
import { useToastsStore } from "./stores/toasts";

export function App() {
  const [dialogs, setDialogs] = useState({ urls: Array<string>(), index: 0, id: 0 });
  const addUrl = dialogs.urls[dialogs.index];
  const batches = useRef(Promise.resolve());
  const requestAdd = (url = "") => {
    setDialogs((current) => ({ ...current, urls: current.urls.concat(url) }));
  };
  const closeAdd = () => {
    setDialogs((current) => {
      // A probe may finish after the user dismissed its dialog.
      if (current.id !== dialogs.id) return current;
      const { urls, index, id } = current;
      return index + 1 < urls.length
        ? { urls, index: index + 1, id: id + 1 }
        : { urls: [], index: 0, id: id + 1 };
    });
  };
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [commandOpen, setCommandOpen] = useState(false);
  const [deleteId, setDeleteId] = useState<string | null>(null);
  const [deleteFile, setDeleteFile] = useState(false);
  useTaskbarProgress();

  useEffect(() => {
    let cancelled = false;
    const unlisteners: Array<() => void> = [];
    const register = (promise: Promise<() => void>) => {
      void promise.then((unlisten) => {
        if (cancelled) {
          unlisten();
        } else {
          unlisteners.push(unlisten);
        }
      }).catch((error: unknown) => {
        if (!cancelled) reportError("Não foi possível receber eventos", error);
      });
    };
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
    register(
      ipc.onTelemetry((batch) => useDownloadsStore.getState().applyTelemetry(batch)),
    );
    register(
      ipc.onStateChange((event) => {
        useDownloadsStore.getState().applyStateChange(event);
        const download = useDownloadsStore.getState().items[event.id];
        if (event.state === "completed") {
          useToastsStore.getState().push({
            kind: "success",
            title: "Download concluído",
            message: download?.filename,
            action: {
              label: "Abrir pasta",
              run: () =>
                void runAction("Não foi possível abrir a pasta", () =>
                  ipc.reveal(event.id),
                ),
            },
          });
        } else if (event.state === "failed") {
          useToastsStore.getState().push({
            kind: "error",
            title: "Download falhou",
            message:
              event.error ??
              download?.errorMessage ??
              download?.filename ??
              undefined,
            action: {
              label: "Tentar novamente",
              run: () =>
                void runAction("Não foi possível tentar novamente", () =>
                  ipc.retry(event.id),
                ),
            },
          });
        }
      }),
    );
    register(
      ipc.onClipboardUrl((url) => {
        // A YouTube video needs a format, so it opens the dialog instead of adding.
        const action = isYouTubeUrl(url)
          ? { label: "Escolher formato", run: () => requestAdd(url) }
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
      }),
    );
    register(ipc.onResync(reload));
    return () => {
      cancelled = true;
      for (const unlisten of unlisteners) unlisten();
    };
  }, []);

  useKeyboardShortcuts({
    onAddUrl: requestAdd,
    onDelete: setDeleteId,
    onCommandPalette: () => setCommandOpen(true),
    enabled: addUrl === undefined && !deleteId && !settingsOpen && !commandOpen,
  });

  // Dropped links and files go straight to the queue; YouTube still needs a format.
  const enqueueSources = (sources: string[]) => {
    const videos: string[] = [];
    const direct: string[] = [];
    for (const source of sources) {
      (isYouTubeUrl(source) ? videos : direct).push(source);
    }
    if (videos.length) {
      setDialogs((current) => ({ ...current, urls: current.urls.concat(videos) }));
    }
    if (direct.length) {
      batches.current = batches.current
        .then(() => importBatch(direct))
        .catch((error: unknown) => reportError("Falha na importação", error));
    }
  };

  return (
    <>
      <div className="app-shell">
        <Sidebar onOpenSettings={() => setSettingsOpen(true)} />
        <div className="app-main">
          <Toolbar
            onAddUrl={requestAdd}
            onOpenSettings={() => setSettingsOpen(true)}
            onOpenCommandPalette={() => setCommandOpen(true)}
          />
          <ContentHeader />
          <div className="app-workspace">
            <main className="queue-canvas" data-testid="queue-canvas">
              <DownloadList
                onSources={enqueueSources}
                onAddUrl={() => requestAdd()}
                onRemoveRequest={(id) => {
                  setDeleteFile(false);
                  setDeleteId(id);
                }}
              />
            </main>
            <InspectorDrawer />
          </div>
          <StatusBar />
        </div>
      </div>

      {addUrl !== undefined && !settingsOpen && !commandOpen && !deleteId && (
        <AddUrlModal key={dialogs.id} open initialUrl={addUrl} onClose={closeAdd} />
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

      <CommandPalette
        open={commandOpen}
        onOpenChange={setCommandOpen}
        onAddUrl={requestAdd}
        onOpenSettings={() => setSettingsOpen(true)}
        onSources={enqueueSources}
      />
      <SonnerViewport />
      <DropOverlay onSources={enqueueSources} />
    </>
  );
}
