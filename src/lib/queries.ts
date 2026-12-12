// Cache for backend reads. A week preview logs in to iGPSPORT and reads intervals.icu, so
// switching weeks or reopening the app shouldn't repeat that every time.
import { QueryClient } from "@tanstack/svelte-query";
import { api } from "./api";
import type { PlannedRow, Range } from "./types";

/** How long a week's answer counts as current. Older ones still show while they refresh. */
export const STALE_MS = 5 * 60_000;

export const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      staleTime: STALE_MS,
      gcTime: 30 * 60_000,
      // A failure is a wrong password or a service being down: retrying won't help, and
      // each try is another iGPSPORT login.
      retry: false,
    },
  },
});

export const weekKey = (r: Range) => ["preview", r.oldest, r.newest] as const;

export const weekQuery = (r: Range) => ({
  queryKey: weekKey(r),
  queryFn: async () => (await api.preview(r)).sort((a, b) => a.date.localeCompare(b.date)),
});

/** The cached rows for a week and when they were read, if any. */
export function cachedWeek(r: Range): { rows: PlannedRow[]; at: number; fresh: boolean } | null {
  const s = queryClient.getQueryState<PlannedRow[]>(weekKey(r));
  if (!s?.data) return null;
  return { rows: s.data, at: s.dataUpdatedAt, fresh: Date.now() - s.dataUpdatedAt < STALE_MS && !s.isInvalidated };
}
