<script lang="ts">
  import * as Popover from "$lib/components/ui/popover";
  import Info from "@lucide/svelte/icons/info";
  import StatusLabel from "./StatusLabel.svelte";
  import ProfileMini from "./ProfileMini.svelte";
  import { app } from "$lib/state.svelte";
  import { coachNotes, fmtDur, typeLabel } from "$lib/format";
  import { cn } from "$lib/utils";
  import type { PlannedRow } from "$lib/types";

  let { row }: { row: PlannedRow } = $props();

  const st = $derived(app.stateOf(row));
  const notes = $derived(coachNotes(row.description));
  const changed = $derived(row.status === "changed");
  const ride = $derived(row.status !== "unsupported");
  const past = $derived(row.status === "completed" || row.status === "missed");
  const meta = $derived(
    [fmtDur(row.durationSecs), row.load != null && ride ? `${Math.round(row.load)}` : "", typeLabel(row.activityType)].filter(Boolean).join(" · "),
  );
  let notesOpen = $state(false);
</script>

<!-- Fixed height so the week lines up; the profile sits at the bottom. The title button is the keyboard path. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div
  class={cn(
    "flex h-37.5 min-w-0 cursor-pointer flex-col gap-1.25 rounded-lg border bg-card p-2.5 shadow-card transition-colors hover:border-faint",
    st === "new" && app.week.some((day) => day.today && day.iso === row.date) && "border-primary/40",
    st === "changed" && "border-changed/60",
    (st === "on_igpsport" || st === "done") && "bg-muted shadow-none",
    (st === "skipped" || !ride) && "border-dashed bg-transparent shadow-none",
    st === "completed" && "bg-muted shadow-none",
    st === "missed" && "border-dashed bg-transparent opacity-70 shadow-none",
  )}
  onclick={() => app.openView(row.eventId)}
>
  <div class="flex min-h-5.5 items-center">
    <StatusLabel {row} />
    {#if notes || changed || row.problem}
      <Popover.Root bind:open={notesOpen}>
        <Popover.Trigger
          class={cn(
            "ml-auto grid size-5.5 place-items-center rounded-md hover:bg-muted data-[state=open]:bg-primary-soft data-[state=open]:text-primary-text",
            changed || row.problem ? "text-warn" : "text-muted-foreground",
          )}
          aria-label={changed ? `What changed in ${row.name}` : row.problem ? `Why ${row.name} can't be sent` : `Notes for ${row.name}`}
          onclick={(e: MouseEvent) => e.stopPropagation()}
        >
          <Info class="size-3.75" />
        </Popover.Trigger>
        <Popover.Content align="start" class="w-68 gap-2 p-3.5" onclick={(e: MouseEvent) => e.stopPropagation()}>
          {#if changed}
            <p class="text-[12.5px] leading-normal">
              {#if row.renamed}
                <b class="font-semibold text-warn">New name format.</b> The workout itself is the same. Sending renames it on iGPSPORT.
              {:else}
                <b class="font-semibold text-warn">Changed</b> in intervals.icu after it was sent. Sending updates it on iGPSPORT.
              {/if}
            </p>
          {/if}
          {#if row.problem}
            <p class="text-[12.5px] leading-normal"><b class="font-semibold text-warn">Can't send.</b> {row.problem}.</p>
          {/if}
          {#if notes}
            <div class="text-[11.5px] font-semibold text-muted-foreground">Notes from intervals.icu</div>
            <p class="max-h-60 overflow-auto text-[12.5px] leading-normal whitespace-pre-line">{notes}</p>
          {/if}
          <button
            class="self-start text-xs font-semibold text-primary-text hover:underline"
            onclick={() => { notesOpen = false; app.openView(row.eventId); }}
          >Open workout</button>
        </Popover.Content>
      </Popover.Root>
    {/if}
  </div>

  <button
    class={cn(
      "line-clamp-2 h-[2.6em] text-left text-[13px] leading-[1.3] font-semibold hover:text-primary-text focus-visible:rounded-sm focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary",
      (!ride || st === "skipped" || st === "missed") && "font-medium text-muted-foreground",
    )}
    title={row.name}
    data-title-id={row.eventId}
  >
    {row.name}
  </button>
  <span class="num truncate text-[11.5px] text-muted-foreground">{meta}</span>
  {#if ride}
    <div class={cn("mt-auto", (st === "skipped" || st === "missed") && "opacity-40 grayscale", st === "completed" && "opacity-60")}><ProfileMini segs={row.profile} /></div>
  {:else if !past}
    <span class="mt-auto text-[11px] leading-snug text-muted-foreground">iGPSPORT workouts are bike-only</span>
  {/if}
</div>
