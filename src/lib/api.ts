import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { mockTransport } from "./mock";
import type {
  Candidate,
  Preferences,
  PlannedRow,
  Progress,
  Range,
  SaveSettingsArgs,
  SettingsView,
  UploadArgs,
  UploadSummary,
} from "./types";

export interface Transport {
  invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T>;
  listen<T>(event: string, handler: (payload: T) => void): Promise<unknown>;
}

// The real backend inside Tauri; a mock when the page runs in a plain browser (`npm run ui`).
const t: Transport = isTauri()
  ? { invoke, listen: (event, handler) => listen(event, (e) => handler(e.payload as never)) }
  : mockTransport();

export const api = {
  savePreferences: (preferences: Preferences) => t.invoke<void>("save_preferences", { preferences }),
  reviewCleanup: () => t.invoke<Candidate[]>("review_cleanup"),
  removeWorkouts: (selected: Candidate[]) => t.invoke<number>("remove_workouts", { selected }),
  startupCleanup: () => t.invoke<number>("startup_cleanup"),
  getSettings: () => t.invoke<SettingsView>("get_settings"),
  saveSettings: (args: SaveSettingsArgs) => t.invoke<void>("save_settings", { ...args }),
  forgetCredentials: () => t.invoke<void>("forget_credentials"),
  preview: (range: Range) => t.invoke<PlannedRow[]>("preview", { ...range }),
  upload: (args: UploadArgs) => t.invoke<UploadSummary>("upload", { ...args }),
  onLog: (handler: (line: string) => void) => t.listen<string>("log", handler),
  onProgress: (handler: (p: Progress) => void) => t.listen<Progress>("progress", handler),
};
