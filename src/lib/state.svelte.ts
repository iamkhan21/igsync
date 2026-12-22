// App state and actions. Components read from `app` and call its methods; nothing else talks to the backend.
import { SvelteMap, SvelteSet } from "svelte/reactivity";
import { api } from "./api";
import { defaults, type Preferences, type Candidate } from "./types";
import { days, week, type Day } from "./format";
import { cachedWeek, queryClient, weekKey, weekQuery } from "./queries";
import type { LiveState, PlannedRow, Range, SaveSettingsArgs, SettingsView } from "./types";

export type Health = "ok" | "error" | "unknown";

export interface LogLine {
  time: string;
  text: string;
}

/** A bike workout still ahead of you this week. */
const AHEAD = (r: PlannedRow) => r.status !== "unsupported" && r.status !== "completed" && r.status !== "missed";
const PENDING = (r: PlannedRow) => r.status === "new" || r.status === "changed";

class AppState {
  settings = $state<SettingsView>({ igpUser: "", hasPassword: false, hasApiKey: false, preferences: { ...defaults } });
  /** The shown week's workouts, straight from the query cache (never mutated in place). */
  rows = $state.raw<PlannedRow[]>([]);
  /** Workouts you chose not to send this time (from the detail view). Reset on reload. */
  skipped = new SvelteSet<number>();
  /** Upload progress per event, from the backend's "progress" events. */
  live = new SvelteMap<number, LiveState>();
  loading = $state(false);
  sending = $state(false);
  /** Loading or sending: actions that change data wait. */
  installing = $state(false);
  cleaning = $state(false);
  busy = $derived(this.loading || this.sending || this.installing || this.cleaning);
  /** Bumped by every load, so an answer for a week you've switched away from is dropped. */
  private loadSeq = 0;
  loadError = $state<string | null>(null);
  log = $state<LogLine[]>([]);
  /** 0 = this week, 1 = next week. */
  weekOffset = $state<0 | 1>(0);
  week = $state<Day[]>(days(week().oldest));
  rangeLabel = $state(week().label);
  /** Whether each service answered on the last check. */
  health = $state<{ icu: Health; igp: Health }>({ icu: "unknown", igp: "unknown" });
  /** When intervals.icu and iGPSPORT were last read, and a clock for "2 min ago". */
  checkedAt = $state<number | null>(null);
  now = $state(Date.now());
  /** Workout open in the full-screen view. */
  viewId = $state<number | null>(null);
  settingsOpen = $state(false);

  /** The week the current rows were loaded for. */
  private range: Range | null = null;

  configured = $derived(!!(this.settings.igpUser && this.settings.hasPassword && this.settings.hasApiKey));
  status = $derived(this.log.at(-1)?.text ?? "Ready");

  /** What the Send button sends: new and changed workouts you haven't skipped. */
  toSend = $derived(this.rows.filter((r) => PENDING(r) && !this.skipped.has(r.eventId)));
  newCount = $derived(this.toSend.filter((r) => r.status === "new").length);
  changedCount = $derived(this.toSend.filter((r) => r.status === "changed").length);
  onBikeCount = $derived(this.rows.filter((r) => r.status === "on_igpsport").length);
  skippedCount = $derived(this.rows.filter((r) => PENDING(r) && this.skipped.has(r.eventId)).length);
  unstructuredCount = $derived(this.rows.filter((r) => r.status === "no_steps").length);
  unconvertibleCount = $derived(this.rows.filter((r) => r.status === "unconvertible").length);
  /** Totals for the headline: what you're sending, or the whole week once it's all on the bike. */
  totals = $derived.by(() => {
    const list = this.toSend.length ? this.toSend : this.ahead;
    return {
      secs: list.reduce((a, r) => a + r.durationSecs, 0),
      load: list.reduce((a, r) => a + (r.load ?? 0), 0),
    };
  });
  ahead = $derived(this.rows.filter(AHEAD));
  byDay = $derived.by(() => {
    const m = new Map<string, PlannedRow[]>();
    for (const r of this.rows) {
      const list = m.get(r.date);
      if (list) list.push(r);
      else m.set(r.date, [r]);
    }
    return m;
  });

  stateOf(r: PlannedRow) {
    return this.live.get(r.eventId) ?? (PENDING(r) && this.skipped.has(r.eventId) ? "skipped" : r.status);
  }

  addLog(text: string) {
    const time = new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });
    this.log.push({ time, text });
  }

  async init() {
    api.onLog((line) => this.addLog(line));
    api.onProgress(({ eventId, state }) => this.live.set(eventId, state));
    setInterval(() => (this.now = Date.now()), 30_000);
    try {
      await this.loadSettings();
      if (!this.configured) {
        this.settingsOpen = true;
        return;
      }
      await this.load();
      if (this.settings.preferences.automatic && !this.busy && !this.loadError) {
        this.cleaning = true;
        try {
          const count = await api.startupCleanup();
          if (count) this.addLog(`Cleanup removed ${count} from iGPSPORT.`);
        } catch (error) {
          this.addLog(`Cleanup stopped. ${error}`);
        } finally {
          this.cleaning = false;
        }
      }
    } catch (e) {
      this.addLog(`Error: ${e}`);
    }
  }

  async loadSettings() {
    this.settings = await api.getSettings();
  }

  /**
   * Show the selected week. A week read in the last 5 minutes comes from the cache with no
   * backend call; an older one shows at once and refreshes behind it. `force` always asks
   * intervals.icu and iGPSPORT again (the footer's refresh button).
   */
  async load(force = false) {
    if (!this.configured || this.sending || this.installing || this.cleaning) return;
    const seq = ++this.loadSeq;
    const w = week(this.weekOffset);
    const range = { oldest: w.oldest, newest: w.newest };
    this.range = range;
    this.rangeLabel = w.label;
    this.week = days(w.oldest);
    this.loadError = null;

    const hit = cachedWeek(range);
    this.rows = hit?.rows ?? [];
    this.checkedAt = hit?.at ?? null;
    if (hit?.fresh && !force) {
      this.loading = false;
      return;
    }

    this.loading = true;
    try {
      const rows = force
        ? await queryClient.fetchQuery({ ...weekQuery(range), staleTime: 0 })
        : await queryClient.fetchQuery(weekQuery(range));
      if (seq !== this.loadSeq) return;
      this.rows = rows;
      this.live.clear();
      if (force) this.includeSkipped();
      this.checkedAt = queryClient.getQueryState(weekKey(range))?.dataUpdatedAt ?? Date.now();
      this.now = Date.now();
      this.health = { icu: "ok", igp: "ok" };
      const pending = this.rows.filter(PENDING).length;
      this.addLog(
        this.rows.length ? `${this.rows.length} planned, ${pending} to send.` : "No planned workouts in this range.",
      );
    } catch (e) {
      if (seq !== this.loadSeq) return;
      this.rows = [];
      this.loadError = String(e);
      // Errors from the backend name the service that failed.
      const msg = String(e);
      const icu = /intervals/i.test(msg), igp = /igpsport|log ?in/i.test(msg);
      this.health = { icu: icu || !igp ? "error" : "ok", igp: igp || !icu ? "error" : "ok" };
      this.addLog(`Error: ${e}`);
    } finally {
      if (seq === this.loadSeq) this.loading = false;
    }
  }

  /** Switching weeks is always allowed, even mid-load: the newest request wins. */
  showWeek(offset: 0 | 1) {
    if (offset === this.weekOffset || this.sending || this.cleaning || this.installing) return;
    this.weekOffset = offset;
    this.load();
  }

  /** Read a week ahead of a click (hovering its switch), so the switch is instant. */
  prefetchWeek(offset: 0 | 1) {
    if (!this.configured || offset === this.weekOffset) return;
    const w = week(offset);
    queryClient.prefetchQuery(weekQuery({ oldest: w.oldest, newest: w.newest }));
  }

  toggleSkip(r: PlannedRow) {
    if (this.skipped.has(r.eventId)) this.skipped.delete(r.eventId);
    else this.skipped.add(r.eventId);
  }

  includeSkipped() {
    for (const row of this.rows) this.skipped.delete(row.eventId);
  }

  /** Send everything due, or just `only`. `force` re-sends workouts that are already current. */
  async upload(only?: number[], force = false) {
    const ids = only ?? this.toSend.map((r) => r.eventId);
    if (!ids.length || !this.range || this.busy) return;
    this.sending = true;
    try {
      const range = this.range;
      const s = await api.upload({ ...range, eventIds: ids, force });
      // Mark what went through in the cache too, so coming back to this week stays right.
      const done = (r: PlannedRow) => this.live.get(r.eventId) === "done";
      const rows = queryClient.setQueryData<PlannedRow[]>(weekKey(range), (old) =>
        (old ?? this.rows).map((r) => (done(r) ? { ...r, status: "on_igpsport" as const } : r)),
      );
      if (rows && range === this.range) this.rows = rows;
      this.addLog(
        `Done — ${s.uploaded} sent, ${s.updated} updated${s.failed ? `, ${s.failed} failed` : ""}. Sync your head unit from the iGPSPORT app.`,
      );
    } catch (e) {
      this.addLog(`Error: ${e}`);
    } finally {
      this.sending = false;
    }
  }

  private resetAccount() {
    this.loadSeq++;
    this.loading = false;
    this.rows = [];
    this.log = [];
    this.live.clear();
    this.viewId = this.checkedAt = this.loadError = null;
    this.health = { icu: "unknown", igp: "unknown" };
    this.skipped.clear();
    queryClient.clear();
    this.settings = { igpUser: "", hasPassword: false, hasApiKey: false, preferences: { ...defaults } };
  }

  async savePreferences(preferences: Preferences) {
    const renamed = preferences.naming !== this.settings.preferences.naming;
    await api.savePreferences(preferences);
    this.settings.preferences = { ...preferences };
    if (renamed) {
      queryClient.clear();
      await this.load(true);
    }
  }

  async cleanup<T>(operation: () => Promise<T>) {
    if (this.busy) throw new Error("Please wait for the current operation.");
    this.cleaning = true;
    try {
      return await operation();
    } finally {
      this.cleaning = false;
    }
  }

  reviewCleanup() {
    return this.cleanup(() => api.reviewCleanup());
  }

  removeWorkouts(rows: Candidate[]) {
    return this.cleanup(() => api.removeWorkouts(rows));
  }

  async saveSettings(args: SaveSettingsArgs) {
    try {
      await api.saveSettings(args);
    } finally {
      this.resetAccount();
      await this.loadSettings();
    }
    this.addLog("Settings saved.");
    this.load(true);
  }

  async forgetCredentials() {
    try {
      try {
        await api.forgetCredentials();
      } finally {
        this.resetAccount();
        await this.loadSettings();
      }
      this.addLog("Credentials removed.");
      this.settingsOpen = false;
    } catch (e) {
      this.addLog(`Error: ${e}`);
    }
  }

  // ---- full-screen view
  viewIndex = $derived(this.rows.findIndex((r) => r.eventId === this.viewId));
  viewRow = $derived(this.viewIndex >= 0 ? this.rows[this.viewIndex] : null);

  openView(id: number) {
    this.viewId = id;
  }
  closeView() {
    this.viewId = null;
  }
  stepView(delta: number) {
    const i = this.viewIndex + delta;
    if (this.viewIndex >= 0 && i >= 0 && i < this.rows.length) this.viewId = this.rows[i].eventId;
  }
}

export const app = new AppState();
