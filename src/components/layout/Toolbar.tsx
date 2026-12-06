import { useDownloadsStore } from "../../stores/downloads";

export function Toolbar() {
  const search = useDownloadsStore((state) => state.search);
  const setSearch = useDownloadsStore((state) => state.setSearch);

  return (
    <div className="toolbar" data-testid="toolbar">
      <span className="toolbar__spacer" />
      <input
        className="input toolbar__search"
        type="search"
        placeholder="Buscar downloads…"
        aria-label="Buscar downloads"
        value={search}
        onChange={(event) => setSearch(event.target.value)}
      />
    </div>
  );
}
