<script lang="ts">
  import { Button } from "$lib/components/ui/button";
  import ArrowUp from "@lucide/svelte/icons/arrow-up";
  import CircleArrowUp from "@lucide/svelte/icons/circle-arrow-up";
  import CircleCheck from "@lucide/svelte/icons/circle-check";
  import Calendar from "@lucide/svelte/icons/calendar";
  import CircleMinus from "@lucide/svelte/icons/circle-minus";
  import LoaderCircle from "@lucide/svelte/icons/loader-circle";
  import { app } from "$lib/state.svelte";
  import { fmtDur } from "$lib/format";
  import { cn } from "$lib/utils";

  const n = $derived(app.toSend.length);
  const which = $derived(app.weekOffset ? "next week" : "this week");
  // Sunday evening: everything planned is behind you.
  const nothingLeft = $derived(!n && !app.ahead.length && app.rows.length > 0);
  // A first load or a week switch has nothing to show yet; a refresh keeps the current answer.
  const checking = $derived(app.loading && !app.rows.length);
  const plural = (k: number, word: string) => `${k} ${word}${k === 1 ? "" : "s"}`;
</script>

{#snippet dot(cls: string)}<span class={cn("size-2 flex-none rounded-full", cls)}></span>{/snippet}

<!-- The answer to "is my bike ready?", in its own panel. -->
<section class="mx-auto w-full max-w-330 px-6 pt-3 pb-5">
  <div class="flex min-h-23 flex-wrap items-center gap-x-6 gap-y-3 rounded-xl border bg-card px-5 py-4 shadow-card">
    <div class="min-w-60 flex-1">
      <h1 class={cn("flex items-center gap-2.5 text-[24px] leading-tight font-bold tracking-tight", checking && "font-semibold text-muted-foreground")}>
        {#if checking}
          <LoaderCircle class="size-5.5 flex-none animate-spin" />Checking {which}…
        {:else if n}
          <CircleArrowUp class="size-6 flex-none text-primary-text" strokeWidth={2.2} />{plural(n, "workout")} to send to your bike
        {:else if app.skippedCount || app.unstructuredCount || app.unconvertibleCount}
          <CircleMinus class="size-6 flex-none text-warn" />Nothing selected to send
        {:else if app.onBikeCount}
          <CircleCheck class="size-6 flex-none text-ok" strokeWidth={2.2} />iGPSPORT is up to date
        {:else}
          <Calendar class="size-5.5 flex-none text-muted-foreground" />{nothingLeft ? "Nothing left" : "Nothing planned"} {which}
        {/if}
      </h1>
      <div class="mt-1.5 flex flex-wrap gap-x-4 gap-y-1.5 text-[13px] text-muted-foreground">
        {#if checking}
          <span>Reading intervals.icu and iGPSPORT</span>
        {:else if n || app.skippedCount || app.unstructuredCount || app.unconvertibleCount}
          {#if app.newCount}<span class="inline-flex items-center gap-1.5">{@render dot("border-2 border-primary-text")}{app.newCount} new</span>{/if}
          {#if app.changedCount}<span class="inline-flex items-center gap-1.5">{@render dot("bg-changed")}{app.changedCount} changed since you sent {app.changedCount === 1 ? "it" : "them"}</span>{/if}
          {#if app.onBikeCount}<span class="inline-flex items-center gap-1.5">{@render dot("bg-ok")}{app.onBikeCount} on iGPSPORT</span>{/if}
          {#if app.skippedCount}<span class="inline-flex items-center gap-1.5">{@render dot("bg-faint")}{app.skippedCount} skipped</span>{/if}
          {#if app.unstructuredCount}<span>{plural(app.unstructuredCount, "ride")} without steps</span>{/if}
          {#if app.unconvertibleCount}<span class="text-warn">{plural(app.unconvertibleCount, "ride")} can't be sent</span>{/if}
        {:else if app.ahead.length}
          <span>{plural(app.onBikeCount, "workout")} on iGPSPORT · open the iGPSPORT app to sync your head unit</span>
        {:else if nothingLeft && app.weekOffset === 0}
          <span>Next week's workouts are one click away: <button class="font-semibold text-primary-text hover:underline" onclick={() => app.showWeek(1)}>Next week</button></span>
        {:else if nothingLeft}
          <span>Everything planned for next week is behind you.</span>
        {:else}
          <span>No workouts on your intervals.icu calendar for {which}.</span>
        {/if}
      </div>
    </div>
    {#if !checking && app.totals.secs}
      <div class="num text-right text-[13px] leading-normal text-muted-foreground">
        <div><b class="text-lg font-semibold text-foreground">{fmtDur(app.totals.secs)}</b> to ride</div>
        {#if app.totals.load}<div>{Math.round(app.totals.load)} load</div>{/if}
      </div>
    {/if}
    {#if !checking && app.skippedCount}
      <Button variant="outline" disabled={app.busy} onclick={() => app.includeSkipped()}>Include skipped ({app.skippedCount})</Button>
    {/if}
    {#if !checking && n}
      <Button class="h-11 rounded-[10px] px-5 text-sm" disabled={app.busy} onclick={() => app.upload()}>
        <ArrowUp class="size-4" strokeWidth={2.2} />
        {app.sending ? "Sending…" : `Send ${n} to iGPSPORT`}
      </Button>
    {/if}
  </div>
</section>
