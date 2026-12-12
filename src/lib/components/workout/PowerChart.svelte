<script lang="ts">
  import { bars, peakUpper, ZONE_FILL, ZONE_BG } from "$lib/workout";
  import { elapsed, intervalAt, profileLabel, profilePeak, timeTicks } from "$lib/profile";
  import { fmtStepDur } from "$lib/format";
  import type { Seg, Step } from "$lib/types";

  let { segs, steps, ftp }: { segs: Seg[]; steps?: Step[] | null; ftp?: number | null } = $props();

  const W = 1000, H = 220;
  const peak = $derived(profilePeak(segs));
  const top = $derived(Math.ceil(Math.max(40, peakUpper(steps, ftp), peak)));
  const shapes = $derived(peak ? bars(segs, W, H, top, 4) : []);
  const total = $derived(shapes.at(-1)?.end ?? 0);
  const grid = $derived.by(() => {
    const lines = [top];
    for (const v of [150, 120, 105, 90, 75, 55]) {
      if ((lines[0] - v) * H / top >= 17 && v * H / top >= 15) lines.unshift(v);
    }
    return lines;
  });

  let width = $state(0);
  const ticks = $derived(timeTicks(total, width));
  let index = $state(0);
  let inspecting = $state(false);
  const selected = $derived(Math.min(index, shapes.length - 1));
  const segment = $derived(segs[selected]);
  const end = $derived(shapes[selected]?.end ?? 0);
  const readout = $derived(segment ? `${elapsed(end - segment.secs)} – ${elapsed(end)} · ${fmtStepDur(segment.secs)} · ${profileLabel(segment, ftp)}` : "");

  function inspect(event: PointerEvent & { currentTarget: HTMLDivElement }) {
    const rect = event.currentTarget.getBoundingClientRect();
    index = intervalAt(shapes, (event.clientX - rect.left) / rect.width * total);
    inspecting = true;
  }

  function navigate(event: KeyboardEvent) {
    const next: Record<string, number> = {
      ArrowLeft: selected - 1, ArrowDown: selected - 1, ArrowRight: selected + 1,
      ArrowUp: selected + 1, Home: 0, End: shapes.length - 1,
    };
    if (!Object.hasOwn(next, event.key)) return;
    event.preventDefault();
    event.stopPropagation();
    index = Math.max(0, Math.min(shapes.length - 1, next[event.key]));
    inspecting = true;
  }
</script>

<div class="rounded-xl border bg-card px-4 pt-3 pb-2.5 shadow-card">
  {#if shapes.length}
    <div class="mb-4 flex min-h-5 flex-wrap items-center justify-between gap-x-3 text-xs">
      <h3 class="text-[13.5px] font-semibold">Power profile</h3>
      {#if inspecting}
        <span class="num flex items-center gap-2">
          <span class="size-2 rounded-full {ZONE_BG[shapes[selected].zone]}"></span>{readout}
        </span>
      {:else}
        <span class="text-muted-foreground">Hover or focus and use ← → to inspect intervals</span>
      {/if}
    </div>
    <div class="ml-8">
      <div class="relative h-55 cursor-crosshair focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
        bind:clientWidth={width} role="slider" tabindex="0" aria-label="Power profile interval"
        aria-valuemin="1" aria-valuemax={shapes.length} aria-valuenow={selected + 1} aria-valuetext={readout}
        onpointermove={inspect} onpointerdown={inspect}
        onpointerleave={(e) => inspecting = e.currentTarget === document.activeElement}
        onfocus={() => inspecting = true} onblur={() => inspecting = false} onkeydown={navigate}>
        {#each grid as v (v)}
          <div class="absolute inset-x-0 border-t border-dashed" style:top="{(1 - v / top) * 100}%">
            <span class="absolute -top-2 -left-11 w-10 text-right text-[11px] text-muted-foreground">{v}%</span>
          </div>
        {/each}
        <svg class="absolute inset-0 h-full w-full" viewBox="0 0 {W} {H}" preserveAspectRatio="none" aria-hidden="true">
          {#each shapes as b, i (i)}
            <polygon points={b.points} class={ZONE_FILL[b.zone]} />
          {/each}
          {#if inspecting}
            <polygon points={shapes[selected].points} class="fill-transparent stroke-foreground" stroke-width="2" vector-effect="non-scaling-stroke" />
          {/if}
        </svg>
      </div>
      <div class="num relative mt-1.5 h-4.5">
        {#each ticks as t (t.left)}
          <span class="absolute text-[11px] text-muted-foreground {t.left === 100 ? '-translate-x-full' : t.left ? '-translate-x-1/2' : ''}" style:left="{t.left}%">{t.label}</span>
        {/each}
      </div>
    </div>
  {:else}
    <div class="pb-1 text-xs text-muted-foreground">No power targets to draw</div>
  {/if}
</div>
