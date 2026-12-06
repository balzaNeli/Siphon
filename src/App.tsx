import { Sidebar } from "./components/layout/Sidebar";
import { StatusBar } from "./components/layout/StatusBar";
import { TitleBar } from "./components/layout/TitleBar";
import { Toolbar } from "./components/layout/Toolbar";
import { DownloadList } from "./components/queue/DownloadList";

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
      </div>
      <StatusBar />
    </div>
  );
}
