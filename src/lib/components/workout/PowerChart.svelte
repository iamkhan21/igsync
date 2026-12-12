<script lang="ts">
  import { bars, peakUpper, ZONE_FILL } from "$lib/workout";
  import type { Seg, Step } from "$lib/types";

  let { segs, steps, ftp }: { segs: Seg[]; steps?: Step[] | null; ftp?: number | null } = $props();

  const W = 1000, H = 220;
  const total = $derived(segs.reduce((a, s) => a + s.secs, 0));
  // Scale to this workout: the top of its highest range (115–120% → 120%), never below
  // the tallest bar; floor of 40% for HR-only/free rides.
  const top = $derived(Math.round(Math.max(40, peakUpper(steps, ftp), ...segs.map((s) => Math.max(s.from, s.to)))));
  const shapes = $derived(bars(segs, W, H, top, 4));
  // Zone lines that fit (not crowding the top line), plus the top of the scale itself.
  const grid = $derived([...[55, 75, 90, 105, 120].filter((v) => v <= top - 6), top]);

  const ticks = $derived.by(() => {
    if (!total) return [];
    const step = total <= 3600 ? 600 : total <= 7200 ? 900 : 1800;
    const label = (t: number) =>
      t === 0 ? "0"
      : t < 3600 ? `${t / 60}m`
      : `${Math.floor(t / 3600)}h${t % 3600 ? String((t % 3600) / 60).padStart(2, "0") : ""}`;
    const out: { left: number; label: string }[] = [];
    for (let t = 0; t <= total; t += step) out.push({ left: (t / total) * 100, label: label(t) });
    return out;
  });
</script>

<!-- Positions use style: directives (set through the CSSOM), which the CSP allows; inline style attributes it does not. -->
<div class="rounded-xl border bg-card pt-4 pr-4 pb-2.5 pl-12 shadow-card">
  {#if shapes.length}
    <div class="relative h-55">
      {#each grid as v (v)}
        <div class="absolute inset-x-0 border-t border-dashed" style:top="{(1 - v / top) * 100}%">
          <span class="absolute -top-2 -left-10 w-8.5 text-right text-[11px] text-faint">{v}%</span>
        </div>
      {/each}
      <svg class="absolute inset-0 h-full w-full" viewBox="0 0 {W} {H}" preserveAspectRatio="none">
        {#each shapes as b, i (i)}
          <polygon points={b.points} class={ZONE_FILL[b.zone]}><title>{b.title}</title></polygon>
        {/each}
      </svg>
    </div>
    <div class="num relative mt-1.5 h-4.5">
      {#each ticks as t, i (t.left)}
        <span class="absolute text-[11px] text-faint {i ? '-translate-x-1/2' : ''}" style:left="{t.left}%">{t.label}</span>
      {/each}
    </div>
  {:else}
    <div class="flex h-13 items-end text-xs text-faint">No power targets to draw</div>
  {/if}
</div>
