import { useDocumentVisible } from "../../hooks/useDocumentVisible";
import type { DownloadState } from "../../types";
import ShinyText from "../ShinyText";

interface AttentionStyle {
  label: string;
  color: string;
  shine: string;
  tone: "success" | "warning";
}

const ATTENTION: Partial<Record<DownloadState, AttentionStyle>> = {
  verifying: {
    label: "Verificando",
    color: "#a684ff",
    shine: "#ddd6fe",
    tone: "success",
  },
  awaitingUrl: {
    label: "Aguardando URL",
    color: "#fdc700",
    shine: "#fef08a",
    tone: "warning",
  },
};

/**
 * Shiny badge for the two states that genuinely need the user's attention.
 * Kept out of the virtualized queue rows and paused while the app is hidden.
 */
export function AttentionBadge({ state, algorithm = "SHA-256" }: {
  state: DownloadState;
  algorithm?: string;
}) {
  const visible = useDocumentVisible();
  const config = ATTENTION[state];
  if (!config) {
    return null;
  }

  return (
    <span className={`attention-badge attention-badge--${config.tone}`}>
      <ShinyText
        text={state === "verifying" ? `${config.label} ${algorithm}` : config.label}
        color={config.color}
        shineColor={config.shine}
        speed={3}
        disabled={!visible}
      />
    </span>
  );
}
