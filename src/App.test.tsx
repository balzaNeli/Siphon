import { render, screen } from "@testing-library/react";
import { App } from "./App";

it("renders the Siphon brand", () => {
  render(<App />);
  expect(screen.getByText("Siphon")).toBeInTheDocument();
});
