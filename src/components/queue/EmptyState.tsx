import { useRef } from "react";
import type { CSSProperties, KeyboardEvent, ReactNode } from "react";

import { useDocumentVisible } from "../../hooks/useDocumentVisible";
import { reportError, runAction } from "../../lib/actions";
import { parseSources } from "../../lib/drop";
import { useDownloadsStore } from "../../stores/downloads";
import BlurText from "../BlurText";
import CountUp from "../CountUp";
import SpotlightCard from "../SpotlightCard";

/** Engine ceiling: parallel connections per file. */
export const MAX_CONNECTIONS_PER_FILE = 32;

const SPOTLIGHT = "rgba(0, 220, 130, 0.12)";

const CARD_STYLE = {
  "--spotlight-card-surface": "#111111",
  "--spotlight-card-border": "#262626",
  "--spotlight-card-shadow": "none",
  borderRadius: "var(--radius-md)",
  padding: "18px",
} as CSSProperties;

interface EmptyStateProps {
  onAddUrl?: () => void;
}

interface CardActionProps {
  label: string;
  onActivate: () => void;
  children: ReactNode;
}

function CardAction({ label, onActivate, children }: CardActionProps) {
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      onActivate();
    }
  };

  return (
    <SpotlightCard
      className="empty-card"
      spotlightColor={SPOTLIGHT}
      style={CARD_STYLE}
      role="button"
      tabIndex={0}
      aria-label={label}
      onClick={onActivate}
      onKeyDown={onKeyDown}
    >
      {children}
    </SpotlightCard>
  );
}

export function EmptyState({ onAddUrl }: EmptyStateProps) {
  const fileInputRef = useRef<HTMLInputElement>(null);
  const visible = useDocumentVisible();

  const importBatch = async (files: FileList | null) => {
    const file = files?.[0];
    if (!file) {
      return;
    }
    const text = await file.text().catch((error: unknown) => {
      reportError("Não foi possível ler o arquivo", error);
      return "";
    });
    for (const source of parseSources(text)) {
      const added = await runAction("Falha ao importar", () =>
        useDownloadsStore.getState().addDownload(source),
      );
      if (!added) {
        break;
      }
    }
    if (fileInputRef.current) {
      fileInputRef.current.value = "";
    }
  };

  return (
    <div className="empty-state empty-state--interactive">
      <BlurText
        text="Pronto para puxar da web"
        className="empty-state__title"
        delay={80}
        stepDuration={0.3}
      />
      <p className="empty-state__text">
        Cole um link, importe uma lista ou solte arquivos na janela.
      </p>

      <div className="empty-state__cards">
        <CardAction label="Colar URL (Ctrl+V)" onActivate={() => onAddUrl?.()}>
          <span className="empty-card__eyebrow">Colar URL</span>
          <span className="empty-card__hint">Ctrl+V</span>
          <span className="empty-card__description">
            Adicionar o link da área de transferência
          </span>
        </CardAction>

        <CardAction
          label="Importar em lote (.txt ou links)"
          onActivate={() => fileInputRef.current?.click()}
        >
          <span className="empty-card__eyebrow">Importar em lote</span>
          <span className="empty-card__hint empty-card__hint--neutral">.txt / links</span>
          <span className="empty-card__description">
            Enfileirar várias URLs de uma vez
          </span>
        </CardAction>

        <SpotlightCard
          className="empty-card empty-card--static"
          spotlightColor={SPOTLIGHT}
          style={CARD_STYLE}
          aria-label={`Capacidade do motor: ${MAX_CONNECTIONS_PER_FILE} conexões paralelas por arquivo`}
        >
          <span className="empty-card__eyebrow">Capacidade do motor</span>
          <span className="empty-card__metric telemetry">
            <CountUp
              to={MAX_CONNECTIONS_PER_FILE}
              duration={1.2}
              easing="easeOut"
              trigger="load"
              startWhen={visible}
            />
          </span>
          <span className="empty-card__description">
            conexões paralelas por arquivo
          </span>
        </SpotlightCard>
      </div>

      <input
        ref={fileInputRef}
        data-testid="batch-import-input"
        className="sr-only"
        type="file"
        accept=".txt,text/plain"
        aria-hidden="true"
        tabIndex={-1}
        onChange={(event) => void importBatch(event.target.files)}
      />
    </div>
  );
}
