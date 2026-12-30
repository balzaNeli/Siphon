import { render, screen } from "@testing-library/react";
import { expect, it } from "vitest";

import { AttentionBadge } from "./AttentionBadge";

it("highlights only the states that need attention", () => {
  const { rerender } = render(<AttentionBadge state="verifying" />);
  expect(screen.getByText("Verificando SHA-256")).toBeInTheDocument();

  rerender(<AttentionBadge state="awaitingUrl" />);
  expect(screen.getByText("Aguardando URL")).toBeInTheDocument();

  rerender(<AttentionBadge state="downloading" />);
  expect(screen.queryByText("Verificando SHA-256")).not.toBeInTheDocument();
  expect(screen.queryByText("Aguardando URL")).not.toBeInTheDocument();
});
