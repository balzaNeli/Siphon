import { render, screen } from "@testing-library/react";

import { useDownloadsStore } from "../../stores/downloads";
import { downloadFixture } from "../../test/ipc-mock";
import { Sidebar } from "./Sidebar";

it("shows counts next to the status filters", () => {
  useDownloadsStore.setState({
    items: {
      a: downloadFixture({ id: "a", state: "downloading" }),
      b: downloadFixture({ id: "b", state: "completed" }),
    },
    order: ["a", "b"],
  });
  render(<Sidebar />);
  expect(screen.getByTestId("count-all")).toHaveTextContent("2");
  expect(screen.getByTestId("count-active")).toHaveTextContent("1");
  expect(screen.getByTestId("count-completed")).toHaveTextContent("1");
});
