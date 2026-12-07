import { useEffect, useRef, useState } from "react";

import { reportError } from "../../lib/actions";
import { copyText } from "../../lib/clipboard";
import { Icon } from "./Icon";

interface CopyButtonProps {
  value: string;
  label?: string;
}

const FEEDBACK_MS = 1500;

/** Copies `value` and shows an emerald "Copiado" for 1.5s. */
export function CopyButton({ value, label = "Copiar" }: CopyButtonProps) {
  const [copied, setCopied] = useState(false);
  const timer = useRef<number | undefined>(undefined);

  useEffect(() => () => window.clearTimeout(timer.current), []);

  const copy = async () => {
    try {
      await copyText(value);
      setCopied(true);
      window.clearTimeout(timer.current);
      timer.current = window.setTimeout(() => setCopied(false), FEEDBACK_MS);
    } catch (error) {
      reportError("Não foi possível copiar", error);
    }
  };

  return (
    <button
      type="button"
      className="copy-button"
      aria-label={copied ? "Copiado" : label}
      onClick={() => void copy()}
    >
      {copied ? (
        <span className="copy-button__done" role="status">
          Copiado
        </span>
      ) : (
        <Icon name="copy" size={12} />
      )}
    </button>
  );
}
