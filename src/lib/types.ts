// Shapes of what the Rust commands in src-tauri/src/lib.rs return. Keep in step with it.

/** completed / missed: days that have passed (ridden, or planned and not done). Never sent. */
export type Status = "new" | "changed" | "on_igpsport" | "no_steps" | "unconvertible" | "unsupported" | "completed" | "missed";
export type LiveState = "uploading" | "done" | "failed";

export interface Preferences {
  naming: "original" | "date" | "weekday" | "dateWeekday" | "duration" | "dateDuration";
  days: number;
  completed: boolean;
  missed: boolean;
  automatic: boolean;
}

export const defaults: Preferences = { naming: "original", days: 7, completed: true, missed: true, automatic: false };

export interface Candidate {
  revision: string;
  event: string;
  id: string;
  title: string;
  date: string;
  completed: boolean;
}

export interface SettingsView {
  preferences: Preferences;
  igpUser: string;
  hasPassword: boolean;
  hasApiKey: boolean;
}

export interface SaveSettingsArgs {
  igpUser: string;
  igpPassword: string | null;
  apiKey: string | null;
}

export interface Range {
  oldest: string; // YYYY-MM-DD
  newest: string;
}

/** One block of the workout profile, in % FTP. */
export interface Seg {
  secs: number;
  from: number;
  to: number;
}

/** An intervals.icu target: a single value or a start–end range. */
export interface Target {
  units?: string;
  value?: number;
  start?: number;
  end?: number;
}

/** A step of intervals.icu `workout_doc.steps`, as-is. */
export interface Step {
  duration?: number;
  power?: Target;
  _power?: Target; // resolved watts
  hr?: Target;
  cadence?: Target;
  ramp?: boolean;
  warmup?: boolean;
  cooldown?: boolean;
  intensity?: string;
  text?: string;
  until_lap_press?: boolean;
  reps?: number;
  steps?: Step[];
}

export interface PlannedRow {
  eventId: number;
  date: string;
  name: string;
  activityType: string;
  status: Status;
  /** Why an "unconvertible" workout can't be sent. */
  problem?: string | null;
  /** A "changed" workout that differs only by the naming setting. */
  renamed?: boolean;
  durationSecs: number;
  load: number | null;
  profile: Seg[];
  description?: string;
  steps?: Step[] | null;
  ftp?: number | null;
}

export interface UploadArgs extends Range {
  eventIds: number[];
  force: boolean;
}

export interface UploadSummary {
  uploaded: number;
  updated: number;
  skipped: number;
  failed: number;
}

export interface Progress {
  eventId: number;
  state: LiveState;
}
