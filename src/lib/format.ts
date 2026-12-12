import type { Range } from "./types";

/** A calendar week, Monday to Sunday. */
export const DAYS = 7;

export const iso = (d: Date) =>
  new Date(d.getTime() - d.getTimezoneOffset() * 60000).toISOString().slice(0, 10);
export const todayIso = () => iso(new Date());

export function parseIso(s: string) {
  const [y, m, d] = s.split("-").map(Number);
  return new Date(y, m - 1, d);
}

export function fmtDur(secs: number) {
  const m = Math.round(secs / 60);
  if (m < 60) return `${m} min`;
  const h = Math.floor(m / 60),
    r = m % 60;
  return r ? `${h}h ${String(r).padStart(2, "0")}m` : `${h}h`;
}

/** 4:30 for odd lengths, otherwise like fmtDur. */
export function fmtStepDur(secs: number | null | undefined) {
  if (secs == null) return "";
  secs = Math.round(secs);
  return secs % 60
    ? `${Math.floor(secs / 60)}:${String(Math.round(secs % 60)).padStart(2, "0")}`
    : fmtDur(secs);
}

/**
 * This week (offset 0) or next week (1), Monday to Sunday. Recomputed on each load, so
 * an app left open over the weekend moves on.
 */
export function week(offset = 0): Range & { label: string } {
  const s = new Date();
  s.setHours(0, 0, 0, 0);
  s.setDate(s.getDate() - ((s.getDay() + 6) % 7) + 7 * offset); // back to Monday
  const e = new Date(s);
  e.setDate(s.getDate() + DAYS - 1);
  const sameMonth = s.getMonth() === e.getMonth();
  const label = sameMonth
    ? `${s.toLocaleDateString(undefined, { month: "short" })} ${s.getDate()} – ${e.getDate()}`
    : `${s.toLocaleDateString(undefined, { day: "numeric", month: "short" })} – ${e.toLocaleDateString(undefined, { day: "numeric", month: "short" })}`;
  return { oldest: iso(s), newest: iso(e), label };
}

const TYPE: Record<string, string> = {
  Ride: "",
  MountainBikeRide: "MTB",
  GravelRide: "Gravel",
  VirtualRide: "Indoor",
  EBikeRide: "E-bike",
  EMountainBikeRide: "E-MTB",
  TrackRide: "Track",
  Cyclocross: "Cyclocross",
};

/** Short sport label for cards; "" for a plain road ride. */
export const typeLabel = (t: string) => TYPE[t] ?? t;

export interface Day {
  iso: string;
  date: Date;
  today: boolean;
  past: boolean;
}

/** The 7 days of a range, for the week strip. */
export function days(oldest: string): Day[] {
  const start = parseIso(oldest);
  const t = todayIso();
  return Array.from({ length: DAYS }, (_, i) => {
    const date = new Date(start);
    date.setDate(start.getDate() + i);
    const d = iso(date);
    return { iso: d, date, today: d === t, past: d < t };
  });
}

/** "just now", "2 min ago", "1 h ago". */
export function ago(then: number, now: number) {
  const m = Math.floor((now - then) / 60000);
  if (m < 1) return "just now";
  if (m < 60) return `${m} min ago`;
  return `${Math.floor(m / 60)} h ago`;
}

/**
 * The coach's own words from an intervals.icu description, without the step lines the
 * steps table already shows. Drops every paragraph that holds a step ("- 10m 60%") or a
 * repeat header ("5x"); section headers ("Warmup") sit in those same paragraphs.
 */
export function coachNotes(description: string | null | undefined) {
  return (description ?? "")
    .split(/\n\s*\n/)
    .map((p) => p.trim())
    .filter((p) => p && !p.split("\n").some((l) => /^\s*-\s/.test(l) || /^\s*\d+\s*x\s*$/i.test(l)))
    .join("\n\n");
}
