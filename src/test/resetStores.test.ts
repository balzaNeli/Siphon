import { useDownloadsStore } from "../stores/downloads";
import { useSettingsStore } from "../stores/settings";

it.each([1, 2])("starts with clean stores in every test (%i)", () => {
  expect(useDownloadsStore.getState().compact).toBe(false);
  expect(useSettingsStore.getState().lastSpeedLimit).toBeNull();
  useDownloadsStore.setState({ compact: true });
  useSettingsStore.setState({ lastSpeedLimit: 1000 });
});
