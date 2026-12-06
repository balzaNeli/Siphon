import { useState } from "react";

import { InspectorDrawer } from "./components/inspector/InspectorDrawer";
import { Sidebar } from "./components/layout/Sidebar";
import { StatusBar } from "./components/layout/StatusBar";
import { TitleBar } from "./components/layout/TitleBar";
import { Toolbar } from "./components/layout/Toolbar";
import { AddUrlModal } from "./components/modals/AddUrlModal";
import { ConfirmDialog } from "./components/modals/ConfirmDialog";
import { DownloadList } from "./components/queue/DownloadList";
import { ToastViewport } from "./components/ui/Toast";
import { useKeyboardShortcuts } from "./hooks/useKeyboardShortcuts";
import { ipc } from "./lib/ipc";

export function App() {
  const [addUrlOpen, setAddUrlOpen] = useState(false);
  const [deleteId, setDeleteId] = useState<string | null>(null);
  const [deleteFile, setDeleteFile] = useState(false);

  useKeyboardShortcuts({
    onAddUrl: () => setAddUrlOpen(true),
    onDelete: setDeleteId,
    enabled: !addUrlOpen && !deleteId,
  });

  return (
    <div className="app-shell">
      <TitleBar />
      <Toolbar onAddUrl={() => setAddUrlOpen(true)} />
      <div className="app-body">
        <Sidebar />
        <main className="queue-canvas" data-testid="queue-canvas">
          <DownloadList />
        </main>
        <InspectorDrawer />
      </div>
      <StatusBar />

      {addUrlOpen && <AddUrlModal open onClose={() => setAddUrlOpen(false)} />}

      {deleteId && (
        <ConfirmDialog
          title="Remover download?"
          confirmLabel="Remover"
          destructive
          onCancel={() => setDeleteId(null)}
          onConfirm={() => {
            void ipc.remove(deleteId, deleteFile);
            setDeleteId(null);
            setDeleteFile(false);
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
    </div>
  );
}
