<script lang="ts">
  import { bars, ZONE_FILL } from "$lib/workout";
  import { profilePeak } from "$lib/profile";
  import type { Seg } from "$lib/types";

  let { segs }: { segs: Seg[] } = $props();

  const W = 100, H = 30;
  // Same scale for every card, so workouts compare at a glance.
  const peak = $derived(profilePeak(segs));
  const shapes = $derived(peak ? bars(segs, W, H, Math.max(130, peak), 1.4) : []);
</script>

{#if shapes.length}
  <svg class="mt-auto block h-8.5 w-full" viewBox="0 0 {W} {H}" preserveAspectRatio="none" aria-hidden="true">
    {#each shapes as b, i (i)}<polygon points={b.points} class={ZONE_FILL[b.zone]} />{/each}
  </svg>
{:else}
  <span class="mt-auto text-[11px] text-muted-foreground">No power targets</span>
{/if}
