<script lang="ts">
  import { hasRamp, stepRows, ZONE_BG } from "$lib/workout";
  import { fmtDur } from "$lib/format";
  import { cn } from "$lib/utils";
  import type { PlannedRow } from "$lib/types";

  let { row }: { row: PlannedRow } = $props();

  const steps = $derived(Array.isArray(row.steps) ? row.steps : []);
  const rows = $derived(stepRows(steps, row.ftp));
  const ramps = $derived(hasRamp(steps));
</script>

<section class="rounded-xl border bg-card shadow-card">
  <h3 class="flex items-baseline justify-between px-4 pt-3.5 pb-2.5 text-[13.5px] font-semibold">
    Steps
    {#if steps.length}<small class="text-xs font-normal text-muted-foreground">{fmtDur(row.durationSecs)}</small>{/if}
  </h3>
  {#if steps.length}
    <table class="w-full border-collapse text-[13px]">
      <tbody>
        {#each rows as r, i (i)}
          {#if r.kind === "rep"}
            <tr>
              <td colspan="5" class="border-t bg-muted px-3 py-1.5 text-[12.5px] font-semibold text-muted-foreground">{r.label}</td>
            </tr>
          {:else}
            <tr class="hover:bg-muted [&>td]:border-t [&>td]:px-3 [&>td]:py-2 [&>td]:align-middle">
              <td class="w-1.5 p-0!">
                <i class={cn("block h-6.5 w-1 rounded-xs", ZONE_BG[r.zone], r.inside ? "ml-5.5" : "ml-3")}></i>
              </td>
              <td class={r.inside ? "pl-5.5!" : ""}>
                <div class="font-medium">
                  {r.title}
                  {#if r.ramp}<span class="ml-1.5 rounded px-1.5 py-px align-[1px] text-[11px] font-semibold bg-primary-soft text-primary">ramp</span>{/if}
                  {#if r.lap}<span class="ml-1.5 rounded border px-1.5 py-px align-[1px] text-[11px] font-semibold bg-muted text-muted-foreground">until lap</span>{/if}
                  {#if r.note}<small class="mt-px block text-xs font-normal text-muted-foreground">{r.note}</small>{/if}
                </div>
              </td>
              <td class="num w-[1%] whitespace-nowrap text-muted-foreground">{r.time}</td>
              <td class="num text-right whitespace-nowrap">
                {r.main || "—"}
                {#if r.sub}<small class="block text-xs text-muted-foreground">{r.sub}</small>{/if}
              </td>
              <td class="num w-[1%] text-right whitespace-nowrap text-muted-foreground">{r.cadence}</td>
            </tr>
          {/if}
        {/each}
      </tbody>
    </table>
  {:else}
    <p class="px-4 pb-4 text-faint">This workout has no structured steps.</p>
  {/if}
  {#if ramps}
    <p class="m-0 px-4 pt-2 pb-3.5 text-xs text-muted-foreground">
      iGPSPORT can't ramp a target, so ramps are sent as short steps that follow the ramp.
    </p>
  {/if}
</section>
