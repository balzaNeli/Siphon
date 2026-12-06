import { formatBytes, formatEta, formatSpeed } from "./format";

it("formats bytes, speed and eta", () => {
  expect(formatBytes(1536)).toBe("1.5 KB");
  expect(formatSpeed(1_500_000)).toBe("1.5 MB/s");
  expect(formatEta(125)).toBe("2m 05s");
});
