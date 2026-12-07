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
    label: "Verifying SHA-256",
    color: "#10b981",
    shine: "#d1fae5",
    tone: "success",
  },
  awaitingUrl: {
    label: "Awaiting URL",
    color: "#f59e0b",
    shine: "#fde68a",
    tone: "warning",
  },
};

/**
 * Shiny badge for the two states that genuinely need the user's attention.
 * Kept out of the virtualized queue rows and paused while the app is hidden.
 */
export function AttentionBadge({ state }: { state: DownloadState }) {
  const visible = useDocumentVisible();
  const config = ATTENTION[state];
  if (!config) {
    return null;
  }

  return (
    <span className={`attention-badge attention-badge--${config.tone}`}>
      <ShinyText
        text={config.label}
        color={config.color}
        shineColor={config.shine}
        speed={3}
        disabled={!visible}
      />
    </span>
  );
}
