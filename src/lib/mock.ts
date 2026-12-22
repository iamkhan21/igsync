// Fake backend for previewing the UI in a plain browser (`npm run ui`). Never used inside Tauri.
import type { Transport } from "./api";
import { iso } from "./format";
import { defaults, type Candidate, type Preferences } from "./types";
import type { PlannedRow, Range, Seg, Step, UploadArgs } from "./types";

export function mockTransport(): Transport {
  const handlers: Record<string, ((p: unknown) => void)[]> = {};
  const emit = (name: string, payload: unknown) => (handlers[name] || []).forEach((h) => h(payload));
  const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
  const day = (n: number) => {
    const d = new Date();
    d.setDate(d.getDate() + n);
    return iso(d);
  };
  const ss = (secs: number, from: number, to = from): Seg => ({ secs, from, to });
  const FTP = 275;
  let preferences = { ...defaults };
  let uploads = [
    { id: "51", event: "31", title: "Endurance", date: day(-10), completed: true },
    { id: "52", event: "32", title: "Recovery spin", date: day(-21), completed: false },
  ];
  const w = (pct: number) => Math.round((pct * FTP) / 100);
  const st = (duration: number, a: number, b: number | null, extra: Partial<Step> = {}): Step => ({
    duration,
    power: b == null ? { units: "%ftp", value: a } : { units: "%ftp", start: a, end: b },
    _power: b == null ? { value: w(a) } : { start: w(a), end: w(b) },
    ...extra,
  });
  const rpm = (a: number, b?: number) =>
    b == null ? { value: a, units: "rpm" } : { start: a, end: b, units: "rpm" };

  const tempo: PlannedRow = {
    eventId: 7, date: day(0), name: "Темп 2×25", activityType: "VirtualRide", status: "new", durationSecs: 6600, load: 94, ftp: FTP,
    profile: [ss(900, 50, 70), ss(600, 65), ss(1500, 80.5), ss(600, 60), ss(1500, 80.5), ss(900, 65), ss(600, 50)],
    steps: [
      st(900, 50, 70, { warmup: true, ramp: true, cadence: rpm(90) }),
      st(600, 60, 70, { cadence: rpm(85, 95) }),
      st(1500, 76, 85, { text: "Tempo", cadence: rpm(85, 90) }),
      st(600, 60, null, { intensity: "recovery", cadence: rpm(90) }),
      st(1500, 76, 85, { text: "Tempo", cadence: rpm(85, 90) }),
      st(900, 60, 70, { cadence: rpm(85, 95) }),
      st(600, 50, null, { cooldown: true, cadence: rpm(90) }),
    ],
    description:
      "Warmup\n- 15m ramp 50-70% 90rpm\n- 10m 60-70% 85-95rpm\n\nMain\n- 25m 76-85% 85-90rpm\n- 10m 60% 90rpm\n- 25m 76-85% 85-90rpm\n\nZ2\n- 15m 60-70% 85-95rpm\n\nCooldown\n- 10m 50% 90rpm\n\nKey session 2. Tempo 2×25 (was 2×20) at 209–234 W, steady in ERG, breathing under control.\nFuel: 60 g carbs/h on a timer — every 20 min.",
  };
  const vo2: PlannedRow = {
    eventId: 8, date: day(2), name: "VO2max 5×4 min", activityType: "Ride", status: "changed", renamed: true, durationSecs: 3900, load: 74, ftp: FTP,
    profile: [ss(900, 50, 75), ...Array(5).fill([ss(240, 118), ss(240, 45)]).flat(), ss(600, 55, 40)],
    steps: [
      st(900, 50, 75, { warmup: true, ramp: true }),
      { reps: 5, text: "VO2", steps: [st(240, 115, 120, { cadence: rpm(95, 105) }), st(240, 45, null, { intensity: "recovery" })] },
      st(600, 55, 40, { cooldown: true, ramp: true }),
    ],
    description: "- 15m ramp 50-75%\n\n5x\n- 4m 115-120% 95-105rpm\n- 4m 45%\n\n- 10m ramp 55-40%\n\nHold the top of the range on the last two.",
  };
  // Earlier this week: one ridden, one not.
  const past = (n: number) => day(-n);
  const data: PlannedRow[] = [
    { eventId: 20, date: past(5), name: "Endurance 2h", activityType: "Ride", status: "completed", durationSecs: 7200, load: 88,
      profile: [ss(600, 55, 65), ss(6000, 65), ss(600, 55, 45)] },
    { eventId: 21, date: past(3), name: "Sweet Spot 2×20", activityType: "VirtualRide", status: "missed", durationSecs: 4200, load: 76,
      profile: [ss(600, 45, 70), ss(1200, 90), ss(300, 50), ss(1200, 90), ss(600, 50)] },
    { eventId: 22, date: past(1), name: "Openers", activityType: "Ride", status: "completed", durationSecs: 2700, load: 35,
      profile: [ss(900, 50, 65), ss(60, 120), ss(240, 50), ss(60, 120), ss(240, 50), ss(600, 50)] },
    tempo,
    vo2,
    { eventId: 1, date: day(1), name: "Sweet Spot 3×12", activityType: "Ride", status: "on_igpsport", durationSecs: 4500, load: 82,
      profile: [ss(600, 45, 70), ...Array(3).fill([ss(720, 90), ss(300, 50)]).flat(), ss(600, 60, 40)] },
    { eventId: 3, date: day(3), name: "Endurance — gravel loop", activityType: "GravelRide", status: "new", durationSecs: 9000, load: 105,
      profile: [ss(600, 55, 68), ss(7800, 68), ss(600, 60, 45)] },
    { eventId: 9, date: day(3), name: "Hill repeats 5 km", activityType: "Ride", status: "unconvertible", durationSecs: 1500, load: 40,
      problem: "“Climb” is set by distance. Give it a time in intervals.icu",
      steps: [st(900, 60, null, { warmup: true }), { text: "Climb", power: { units: "%ftp", value: 95 } }, st(600, 50, null, { cooldown: true })],
      profile: [ss(900, 60), ss(300, 95), ss(600, 50)] },
    { eventId: 4, date: day(4), name: "Recovery spin", activityType: "VirtualRide", status: "new", durationSecs: 2700, load: 22,
      profile: [ss(2700, 48)] },
    { eventId: 5, date: day(4), name: "Strength — legs", activityType: "WeightTraining", status: "unsupported", durationSecs: 2700, load: 30, profile: [] },
    { eventId: 6, date: day(5), name: "Threshold over-unders with a deliberately long title to check truncation", activityType: "Ride", status: "new", durationSecs: 4800, load: 96,
      profile: [ss(900, 50, 75), ...Array(4).fill([ss(120, 95), ss(60, 108), ss(120, 95), ss(300, 50)]).flat(), ss(600, 0)] },
  ];

  return {
    listen: async (name, h) => {
      (handlers[name] ||= []).push(h as (p: unknown) => void);
    },
    invoke: async <T>(cmd: string, args?: Record<string, unknown>) => {
      await wait(400);
      if (cmd === "get_settings") return { igpUser: "rider@example.com", hasPassword: true, hasApiKey: true, preferences } as T;
      if (cmd === "save_preferences") preferences = args?.preferences as Preferences;
      if (cmd === "review_cleanup") return uploads.filter(r =>
        r.date <= day(-preferences.days) && (r.completed ? preferences.completed : preferences.missed)) as T;
      if (cmd === "remove_workouts") {
        const selected = args?.selected as Candidate[];
        uploads = uploads.filter(r => !selected.some(s => s.id === r.id));
        return selected.length as T;
      }
      if (cmd === "preview") {
        const { oldest, newest } = args as unknown as Range;
        return data.filter((r) => r.date >= oldest && r.date <= newest).map((r) => structuredClone(r)) as T;
      }
      if (cmd === "upload") {
        const { eventIds } = args as unknown as UploadArgs;
        for (const id of eventIds) {
          emit("progress", { eventId: id, state: "uploading" });
          await wait(500);
          emit("progress", { eventId: id, state: "done" });
        }
        return { uploaded: eventIds.length, updated: 0, skipped: 0, failed: 0 } as T;
      }
      return null as T;
    },
  };
}
