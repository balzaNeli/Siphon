import { Sidebar } from "./components/layout/Sidebar";
import { StatusBar } from "./components/layout/StatusBar";
import { TitleBar } from "./components/layout/TitleBar";
import { Toolbar } from "./components/layout/Toolbar";
import { DownloadList } from "./components/queue/DownloadList";
import { InspectorDrawer } from "./components/inspector/InspectorDrawer";

export function App() {
  return (
    <div className="app-shell">
      <TitleBar />
      <Toolbar />
      <div className="app-body">
        <Sidebar />
        <main className="queue-canvas" data-testid="queue-canvas">
          <DownloadList />
        </main>
        <InspectorDrawer />
      </div>
      <StatusBar />
    </div>
  );
}
