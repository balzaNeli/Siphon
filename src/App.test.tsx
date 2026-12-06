import { render, screen } from "@testing-library/react";
import { App } from "./App";

it("renders the Siphon brand", () => {
  render(<App />);
  expect(screen.getByText("Siphon")).toBeInTheDocument();
});

it("renders the four shell regions", () => {
  render(<App />);
  for (const id of ["title-bar", "toolbar", "sidebar", "queue-canvas", "status-bar"]) {
    expect(screen.getByTestId(id)).toBeInTheDocument();
  }
});
