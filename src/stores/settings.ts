import { create } from "zustand";

import { ipc } from "../lib/ipc";
import type { Settings, SettingsPatch } from "../types";

interface SettingsState {
  settings: Settings | null;
  lastSpeedLimit: number | null;
  load: () => Promise<void>;
  save: (patch: SettingsPatch) => Promise<void>;
  toggleSpeedLimit: () => Promise<void>;
}

export const useSettingsStore = create<SettingsState>((set, get) => ({
  settings: null,
  lastSpeedLimit: null,

  load: async () => {
    const settings = await ipc.getSettings();
    set({ settings, lastSpeedLimit: settings.globalSpeedLimit });
  },

  save: async (patch) => {
    const settings = await ipc.saveSettings(patch);
    set({
      settings,
      lastSpeedLimit: settings.globalSpeedLimit ?? get().lastSpeedLimit,
    });
  },

  toggleSpeedLimit: async () => {
    const { settings, lastSpeedLimit } = get();
    const next = settings?.globalSpeedLimit ? null : (lastSpeedLimit ?? 1_000_000);
    await get().save({ globalSpeedLimit: next });
  },
}));
