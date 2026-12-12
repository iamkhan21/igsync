import type { Seg } from "./types";

export function profilePeak(segs: Seg[]) {
  return segs.reduce((max, s) => Math.max(max, s.from, s.to), 0);
}

export function elapsed(seconds: number) {
  const t = Math.round(seconds);
  const h = Math.floor(t / 3600);
  const m = Math.floor(t / 60) % 60;
  const pad = (v: number) => String(v).padStart(2, "0");
  return h ? `${h}:${pad(m)}:${pad(t % 60)}` : `${m}:${pad(t % 60)}`;
}

// Keep both endpoints visible and reserve enough space for the final timestamp.
export function timeTicks(total: number, width: number) {
  if (!(total > 0) || !Number.isFinite(total)) return [];
  const min = total / Math.max(1, Math.floor(width / 68));
  const step = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1200, 1800, 3600, 7200]
    .find((s) => s >= min) ?? Math.ceil(min / 3600) * 3600;
  const ticks = [{ left: 0, label: "0" }];
  for (let t = step; t <= total - min; t += step) {
    ticks.push({ left: (t / total) * 100, label: elapsed(t) });
  }
  ticks.push({ left: 100, label: elapsed(total) });
  return ticks;
}

// Find the first interval ending after the pointer, clamping the right edge.
export function intervalAt(bars: { end: number }[], seconds: number) {
  let lo = 0, hi = bars.length - 1;
  while (lo < hi) {
    const mid = Math.floor((lo + hi) / 2);
    if (bars[mid].end <= seconds) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

export function profileLabel(s: Seg, ftp?: number | null) {
  if (!s.from && !s.to) return "No power target";
  const range = (scale: number, precision = 1) => {
    const round = (v: number) => Math.round(v * scale * precision) / precision;
    const a = round(s.from), b = round(s.to);
    return a === b ? String(a) : `${a} → ${b}`;
  };
  return range(1, 10) + "% FTP" + (ftp && ftp > 0 ? ` · ${range(ftp / 100)} W` : "");
}
