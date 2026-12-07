import { render, screen } from "@testing-library/react";
import { expect, it } from "vitest";

import { AttentionBadge } from "./AttentionBadge";

it("highlights only the states that need attention", () => {
  const { rerender } = render(<AttentionBadge state="verifying" />);
  expect(screen.getByText("Verifying SHA-256")).toBeInTheDocument();

  rerender(<AttentionBadge state="awaitingUrl" />);
  expect(screen.getByText("Awaiting URL")).toBeInTheDocument();

  rerender(<AttentionBadge state="downloading" />);
  expect(screen.queryByText("Verifying SHA-256")).not.toBeInTheDocument();
  expect(screen.queryByText("Awaiting URL")).not.toBeInTheDocument();
});
