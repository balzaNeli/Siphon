import { Button } from "../ui/Button";

interface EmptyStateProps {
  onAdd?: () => void;
}

export function EmptyState({ onAdd }: EmptyStateProps) {
  return (
    <div className="empty-state">
      <h2 className="empty-state__title">Nenhum download</h2>
      <p className="empty-state__text">
        Cole uma URL ou use Ctrl+V para adicionar um download.
      </p>
      {onAdd && (
        <Button variant="primary" onClick={onAdd}>
          Adicionar URL
        </Button>
      )}
    </div>
  );
}
