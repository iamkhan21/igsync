<script lang="ts">
  import { Button } from "$lib/components/ui/button";
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import ArrowUp from "@lucide/svelte/icons/arrow-up";
  import StatusChip from "./workout/StatusChip.svelte";
  import PowerChart from "./workout/PowerChart.svelte";
  import StepsTable from "./workout/StepsTable.svelte";
  import { app } from "$lib/state.svelte";
  import { coachNotes, fmtDur, parseIso, todayIso, typeLabel } from "$lib/format";
  import { tick } from "svelte";
  import type { PlannedRow } from "$lib/types";

  let { row }: { row: PlannedRow } = $props();

  let back = $state<HTMLButtonElement | null>(null);
  let body = $state<HTMLDivElement | null>(null);

  const d = $derived(parseIso(row.date));
  const pending = $derived(row.status === "new" || row.status === "changed");
  const skipped = $derived(app.skipped.has(row.eventId));
  const sending = $derived(app.live.get(row.eventId) === "uploading");
  const notes = $derived(coachNotes(row.description));

  // Focus "Week" on open; scroll to top when stepping to another workout.
  $effect(() => {
    back?.focus();
  });
  $effect(() => {
    row.eventId;
    if (body) body.scrollTop = 0;
  });

  async function close() {
    const id = row.eventId;
    app.closeView();
    await tick();
    document.querySelector<HTMLElement>(`[data-title-id="${id}"]`)?.focus();
  }

  function onkeydown(ev: KeyboardEvent) {
    if (app.settingsOpen) return;
    if (ev.key === "Escape") close();
    else if (ev.key === "ArrowLeft") app.stepView(-1);
    else if (ev.key === "ArrowRight") app.stepView(1);
  }
</script>

<svelte:window {onkeydown} />

<div class="fixed inset-0 z-10 grid grid-rows-[auto_1fr] bg-background" role="dialog" aria-modal="true" aria-labelledby="v-title">
  <div class="flex flex-wrap items-center gap-2.5 border-b bg-card px-5 py-3">
    <Button bind:ref={back} variant="ghost" class="text-muted-foreground" title="Back to the week (Esc)" onclick={close}>
      <ChevronLeft /> Week
    </Button>
    <Button variant="outline" size="icon" class="text-muted-foreground" title="Previous workout (←)" aria-label="Previous workout"
      disabled={app.viewIndex === 0} onclick={() => app.stepView(-1)}>
      <ChevronLeft />
    </Button>
    <Button variant="outline" size="icon" class="text-muted-foreground" title="Next workout (→)" aria-label="Next workout"
      disabled={app.viewIndex === app.rows.length - 1} onclick={() => app.stepView(1)}>
      <ChevronRight />
    </Button>
    <span class="num ml-1 text-[12.5px] text-faint">{app.viewIndex + 1} of {app.rows.length}</span>
    <span class="flex-1"></span>
    <StatusChip {row} />
    <div class="flex flex-wrap gap-2.5 max-[720px]:w-full max-[720px]:justify-end">
      {#if pending}
        <Button variant="outline" size="lg" disabled={app.busy} onclick={() => app.toggleSkip(row)}
          title={skipped ? "Send it with the others again" : "Leave it out when you press Send"}>
          {skipped ? "Include again" : "Skip this time"}
        </Button>
        <Button size="lg" disabled={app.busy} onclick={() => app.upload([row.eventId])}>
          <ArrowUp /> {sending ? "Sending…" : row.status === "changed" ? "Send update" : "Send this workout"}
        </Button>
      {:else if row.status === "on_igpsport"}
        <Button variant="outline" size="lg" disabled={app.busy} title="Send it again even though nothing changed"
          onclick={() => app.upload([row.eventId], true)}>
          <ArrowUp /> {sending ? "Sending…" : "Re-send"}
        </Button>
      {:else}
        <Button size="lg" disabled>
          {({ unsupported: "Not a ride", completed: "Done", missed: "In the past", no_steps: "No steps to send", unconvertible: "Can't send" } as Record<string, string>)[row.status]}
        </Button>
      {/if}
    </div>
  </div>

  <div class="overflow-auto px-5 pt-6 pb-10" bind:this={body}>
    <div class="mx-auto flex max-w-280 flex-col gap-5">
      <div>
        <h1 id="v-title" class="mb-1.5 text-2xl leading-tight font-bold">{row.name}</h1>
        <div class="num flex flex-wrap gap-x-4.5 gap-y-1.5 text-[13.5px] text-muted-foreground">
          <span>
            <b class="font-semibold text-foreground">{row.date === todayIso() ? "Today" : d.toLocaleDateString(undefined, { weekday: "long" })}</b>,
            {d.toLocaleDateString(undefined, { day: "numeric", month: "long" })}
          </span>
          <span>{fmtDur(row.durationSecs)}</span>
          {#if row.load != null}<span>{Math.round(row.load)} load</span>{/if}
          <span>{typeLabel(row.activityType) || "Ride"}</span>
          {#if row.ftp}<span>FTP {Math.round(row.ftp)} W</span>{/if}
        </div>
      </div>

      {#if row.problem}
        <p class="rounded-xl border border-changed/60 bg-card px-4 py-3 text-[13.5px]">
          <b class="font-semibold text-warn">This workout can't be sent as planned.</b> {row.problem}, then refresh the week.
        </p>
      {/if}

      {#key row.eventId}
        <PowerChart segs={row.profile ?? []} steps={row.steps} ftp={row.ftp} />
      {/key}

      <div class="grid items-start gap-5 min-[860px]:grid-cols-[minmax(0,1.35fr)_minmax(0,1fr)]">
        <StepsTable {row} />
        <section class="rounded-xl border bg-card shadow-card">
          <h3 class="px-4 pt-3.5 pb-2.5 text-[13.5px] font-semibold">Notes from intervals.icu</h3>
          <div class="px-4 pb-4 text-[13.5px] leading-relaxed wrap-anywhere whitespace-pre-wrap">
            {#if notes}{notes}{:else}<span class="text-muted-foreground">No notes in intervals.icu.</span>{/if}
          </div>
        </section>
      </div>
    </div>
  </div>
</div>
