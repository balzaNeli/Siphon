import { render, screen } from "@testing-library/react";

import { useDownloadsStore } from "../../stores/downloads";
import { BandwidthSparkline } from "./BandwidthSparkline";

it("shows the live bandwidth and a sparkline path", () => {
  useDownloadsStore.setState({
    totals: { downBps: 1_500_000, upBps: 0, activeConnections: 2 },
  });
  render(<BandwidthSparkline />);
  expect(screen.getByText("1.5 MB/s")).toBeInTheDocument();
  expect(
    screen.getByTestId("bandwidth-sparkline").querySelector("polyline"),
  ).toBeTruthy();
});
