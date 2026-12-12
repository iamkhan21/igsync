import { fmtStepDur } from "./format.ts";
import type { Seg, Step, Target } from "./types";

// Zone colours are design tokens (app.css). Class names are spelled out so Tailwind finds them.
export const ZONE_FILL = ["fill-z0", "fill-z1", "fill-z2", "fill-z3", "fill-z4", "fill-z5", "fill-z6", "fill-z7"];
export const ZONE_BG = ["bg-z0", "bg-z1", "bg-z2", "bg-z3", "bg-z4", "bg-z5", "bg-z6", "bg-z7"];

/** Coggan-style zone 0–7 for a % FTP value (0 = no target). */
export function zoneOf(pct: number) {
  if (pct <= 0) return 0;
  return pct < 55 ? 1 : pct < 75 ? 2 : pct < 90 ? 3 : pct < 105 ? 4 : pct < 120 ? 5 : pct < 150 ? 6 : 7;
}

const ZONE_MID = [45, 65, 83, 98, 113, 135, 160];
const RAMP_STEP_SECS = 180,
  MAX_RAMP_STEPS = 8; // keep in step with convert.rs

const lc = (v: unknown) => String(v || "").toLowerCase();

/** "76–85%", "60%", ramps "50 → 70%". */
function rng(o: Target | undefined, unit: string, ramp?: boolean, round?: boolean) {
  if (!o) return "";
  const f = (v: number) => (round ? Math.round(v) : +(+v).toFixed(1));
  const a = o.start ?? o.value,
    b = o.end ?? o.value;
  if (a == null && b == null) return "";
  if (a == null || b == null || +a === +b) return `${f((a ?? b)!)}${unit}`;
  return `${f(a)}${ramp ? " → " : "–"}${f(b)}${unit}`;
}

function mid(o: Target | undefined) {
  if (!o) return null;
  const a = o.start ?? o.value,
    b = o.end ?? o.value;
  return a == null && b == null ? null : (+(a ?? b)! + +(b ?? a)!) / 2;
}

const zoneMid = (z: number) => ZONE_MID[Math.min(7, Math.max(1, Math.round(z))) - 1];

function stepPct(s: Step, ftp?: number | null) {
  const u = lc(s.power?.units);
  if (u === "%ftp") return mid(s.power);
  if (u === "power_zone") {
    const a = s.power?.start ?? s.power?.value ?? s.power?.end;
    const b = s.power?.end ?? s.power?.value ?? a;
    if (a != null && b != null) return (zoneMid(a) + zoneMid(b)) / 2;
  }
  const watts = mid(s._power) ?? (u === "w" ? mid(s.power) : null);
  if (watts != null && ftp && ftp > 0) return (watts / ftp) * 100;
  return null;
}

function powerText(s: Step) {
  const p = s.power,
    u = lc(p?.units);
  let main = "";
  if (p)
    main =
      u === "%ftp" ? rng(p, "%", s.ramp)
      : u === "power_zone" ? "Z" + rng(p, "", s.ramp)
      : u === "w" ? rng(p, " W", s.ramp, true)
      : rng(p, ` ${p.units || ""}`, s.ramp);
  const sub = s._power && u !== "w" ? rng(s._power, " W", s.ramp, true) : "";
  if (!main && s.hr) {
    const hu = lc(s.hr.units);
    main =
      hu === "hr_zone" ? "HR Z" + rng(s.hr, "", s.ramp)
      : hu === "%lthr" ? rng(s.hr, "% LTHR", s.ramp)
      : hu === "%hr" ? rng(s.hr, "% max HR", s.ramp)
      : rng(s.hr, " bpm", s.ramp, true);
  }
  return { main, sub };
}

function kindName(s: Step) {
  const i = lc(s.intensity);
  if (s.warmup || i === "warmup") return "Warm-up";
  if (s.cooldown || i === "cooldown") return "Cool-down";
  if (i === "rest" || i === "recovery") return "Recovery";
  return "Work";
}

const rampStairs = (secs: number) => Math.min(MAX_RAMP_STEPS, Math.max(2, Math.round(secs / RAMP_STEP_SECS)));

export type StepRow =
  | { kind: "rep"; label: string }
  | {
      kind: "step";
      inside: boolean;
      zone: number;
      title: string;
      ramp: boolean;
      lap: boolean;
      note: string;
      time: string;
      main: string;
      sub: string;
      cadence: string;
    };

function fixedDuration(steps: Step[]): number | null {
  let total = 0;
  for (const s of steps) {
    if (!s || s.until_lap_press) return null;
    if (s.reps && Array.isArray(s.steps)) {
      const nested = fixedDuration(s.steps);
      if (nested == null) return null;
      total += nested * s.reps;
    } else if (s.duration && s.duration > 0) total += +s.duration;
    else return null;
  }
  return total;
}

/** Flatten steps and repeats into table rows. */
export function stepRows(steps: Step[] | null | undefined, ftp?: number | null, inside = false): StepRow[] {
  const out: StepRow[] = [];
  for (const s of steps || []) {
    if (!s || typeof s !== "object") continue;
    if (s.reps && Array.isArray(s.steps) && s.steps.length) {
      const secs = fixedDuration(s.steps);
      const time = secs == null ? "open duration" : fmtStepDur(secs * s.reps);
      out.push({ kind: "rep", label: `${s.reps}× ${s.text?.trim() || "repeat"} · ${time}` });
      out.push(...stepRows(s.steps, ftp, true));
      continue;
    }
    const lap = !!s.until_lap_press;
    const secs = lap ? null : +(s.duration ?? 0) || null;
    const kind = kindName(s);
    const title = s.text?.trim() || kind;
    const notes: string[] = [];
    if (title !== kind) notes.push(kind);
    if (s.ramp && secs != null && secs >= 120) {
      const n = rampStairs(secs);
      notes.push(`→ ${n} steps of ~${fmtStepDur(Math.floor(secs / n))} on iGPSPORT`);
    }
    out.push({
      kind: "step",
      inside,
      zone: zoneOf(stepPct(s, ftp) ?? 0),
      title,
      ramp: !!s.ramp,
      lap,
      note: notes.join(" · "),
      time: fmtStepDur(secs) || "—",
      ...powerText(s),
      cadence: rng(s.cadence, " rpm"),
    });
  }
  return out;
}

export function hasRamp(steps: Step[] | null | undefined): boolean {
  return (steps || []).some((s) => s?.ramp || hasRamp(s?.steps));
}

/**
 * Highest upper end of any power target, in % FTP (115–120% → 120). Bars are drawn at
 * the middle of their range, so this is the natural top of the scale.
 */
export function peakUpper(steps: Step[] | null | undefined, ftp?: number | null): number {
  let peak = 0;
  const hi = (o?: Target) => Math.max(...[o?.start, o?.end, o?.value].filter((v) => v != null).map(Number), 0);
  for (const s of steps || []) {
    if (!s || typeof s !== "object") continue;
    if (Array.isArray(s.steps)) {
      peak = Math.max(peak, peakUpper(s.steps, ftp));
      continue;
    }
    const u = lc(s.power?.units);
    if (u === "%ftp") peak = Math.max(peak, hi(s.power));
    else if (u === "power_zone") peak = Math.max(peak, zoneMid(hi(s.power)));
    else if (ftp && ftp > 0) peak = Math.max(peak, (hi(s._power ?? (u === "w" ? s.power : undefined)) / ftp) * 100);
  }
  return peak;
}

export interface Bar {
  points: string;
  zone: number;
  end: number;
}

/** Profile polygons in a W×H box, scaled so `top` % FTP reaches the top edge. */
export function bars(segs: Seg[], W: number, H: number, top: number, minH: number): Bar[] {
  const total = segs.reduce((a, s) => a + s.secs, 0);
  if (!total) return [];
  const y = (v: number) => (v <= 0 ? H - minH : H - Math.max(minH, (v / top) * H)).toFixed(2);
  let end = 0;
  return segs.map((s) => {
    const x0 = (end / total * W).toFixed(2);
    end += s.secs;
    const x1 = (end / total * W).toFixed(2);
    return {
      points: `${x0},${H} ${x0},${y(s.from)} ${x1},${y(s.to)} ${x1},${H}`,
      zone: zoneOf((s.from + s.to) / 2),
      end,
    };
  });
}
