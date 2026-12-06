export function StatusBar() {
  return (
    <footer className="status-bar telemetry" data-testid="status-bar">
      <span>↓ 0 B/s</span>
      <span>↑ 0 B/s</span>
      <span>0 conexões</span>
      <span className="status-bar__spacer" />
      <span>v0.1.0</span>
    </footer>
  );
}
